use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use laravel::container::singleton;
use lettre::transport::smtp::Error as TransportError;
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::commands::{Data, Mail, Rcpt};
use lettre::transport::smtp::extension::ClientId;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::net::TcpStream;

use super::failure::SMTP_RCPT_EXPECTED;
use super::mailer::{CampaignMailer, OutgoingMail};
use super::{CampaignMessage, MailError, SendResult, build_message};
use crate::models::MailerConnection;

/// How long a whole SMTP conversation may take.
const SEND_TIMEOUT: Duration = Duration::from_secs(60);

/// How long the verifier waits to open a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long the verifier waits for the server's greeting.
const GREETING_TIMEOUT: Duration = Duration::from_secs(60);

/// Delivers a built message to an SMTP server.
///
/// A failure keeps the SMTP reply code and says which command the server refused, because the
/// failure classifier only treats a 5xx as the recipient's fault when it answers `RCPT TO`.
#[async_trait]
pub trait SmtpSender: Send + Sync {
    async fn send(&self, connection: &MailerConnection, message: &CampaignMessage) -> Result<(), MailError>;
}

/// Checks that an SMTP server answers.
#[async_trait]
pub trait SmtpVerifier: Send + Sync {
    async fn verify(&self, connection: &MailerConnection) -> Result<(), MailError>;
}

/// Sends campaign emails through the connection's own SMTP server.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmtpCampaignMailer;

#[async_trait]
impl CampaignMailer for SmtpCampaignMailer {
    async fn send(&self, connection: &MailerConnection, mail: &OutgoingMail<'_>) -> Result<SendResult, MailError> {
        let message = build_message(
            connection,
            mail.to,
            mail.subject,
            mail.html,
            mail.headers,
            mail.thread,
            mail.to_name,
        )?;

        laravel::resolve::<dyn SmtpSender>()
            .await?
            .send(connection, &message)
            .await?;

        Ok(SendResult {
            message_id: Some(format!("<{}>", message.message_id.trim_matches(['<', '>']))),
            ..SendResult::default()
        })
    }
}

/// Where and how to reach a connection's SMTP server.
struct Target {
    host: String,
    port: u16,
    /// Whether TLS starts as soon as the socket opens, rather than through `STARTTLS`.
    implicit_tls: bool,
    username: String,
    password: String,
}

impl Target {
    fn new(connection: &MailerConnection) -> Self {
        let ssl = connection.setting("encryption").as_deref().unwrap_or("tls") == "ssl";
        let configured = connection
            .setting("port")
            .and_then(|port| port.trim().parse::<u16>().ok())
            .filter(|port| *port > 0);

        Self {
            host: connection.setting("host").unwrap_or_default(),
            port: configured.unwrap_or(if ssl { 465 } else { 25 }),
            implicit_tls: ssl || configured == Some(465),
            username: connection.setting("username").unwrap_or_default(),
            password: connection.setting("password").unwrap_or_default(),
        }
    }

    fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// The SMTP sender that opens a real connection.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeSmtpSender;

#[async_trait]
impl SmtpSender for NativeSmtpSender {
    async fn send(&self, connection: &MailerConnection, message: &CampaignMessage) -> Result<(), MailError> {
        let target = Target::new(connection);

        match tokio::time::timeout(SEND_TIMEOUT, deliver(&target, message)).await {
            Ok(result) => result,
            Err(_) => Err(MailError::smtp(
                format!("Connection to \"{}\" timed out.", target.address()),
                0,
            )),
        }
    }
}

async fn deliver(target: &Target, message: &CampaignMessage) -> Result<(), MailError> {
    let hello = ClientId::default();

    let tls = if target.implicit_tls {
        Some(tls_parameters(target)?)
    } else {
        None
    };

    let mut connection = AsyncSmtpConnection::connect_tokio1(
        (target.host.as_str(), target.port),
        Some(SEND_TIMEOUT),
        &hello,
        tls,
        None,
    )
    .await
    .map_err(|error| {
        MailError::smtp(
            format!(
                "Connection could not be established with host \"{}\": {error}",
                target.address()
            ),
            0,
        )
    })?;

    match converse(&mut connection, target, &hello, message).await {
        Ok(()) => {
            let _ = connection.quit().await;

            Ok(())
        }
        Err(error) => {
            connection.abort().await;

            Err(error)
        }
    }
}

fn tls_parameters(target: &Target) -> Result<TlsParameters, MailError> {
    TlsParameters::new(target.host.clone())
        .map_err(|error| MailError::smtp(format!("Unable to set up TLS for \"{}\": {error}", target.host), 0))
}

/// Run one mail transaction, naming the command that failed.
async fn converse(
    connection: &mut AsyncSmtpConnection,
    target: &Target,
    hello: &ClientId,
    message: &CampaignMessage,
) -> Result<(), MailError> {
    if !target.implicit_tls && connection.can_starttls() {
        connection
            .starttls(tls_parameters(target)?, hello)
            .await
            .map_err(|error| failure(error, None))?;
    }

    let mechanisms = [Mechanism::Plain, Mechanism::Login];

    if !target.username.is_empty()
        && mechanisms
            .iter()
            .any(|mechanism| connection.server_info().supports_auth_mechanism(*mechanism))
    {
        let credentials = Credentials::new(target.username.clone(), target.password.clone());

        connection
            .auth(&mechanisms, &credentials)
            .await
            .map_err(|error| authentication_failure(target, error))?;
    }

    let envelope = message.message.envelope();

    connection
        .command(Mail::new(envelope.from().cloned(), vec![]))
        .await
        .map_err(|error| failure(error, Some("250")))?;

    for recipient in envelope.to() {
        connection
            .command(Rcpt::new(recipient.clone(), vec![]))
            .await
            .map_err(|error| failure(error, Some(SMTP_RCPT_EXPECTED.trim_matches('"'))))?;
    }

    let reply = connection
        .command(Data)
        .await
        .map_err(|error| failure(error, Some("354")))?;

    if !reply.has_code(354) {
        return Err(unexpected("354", &reply));
    }

    let reply = connection
        .message(&message.formatted())
        .await
        .map_err(|error| failure(error, Some("250")))?;

    if !reply.has_code(250) {
        return Err(unexpected("250", &reply));
    }

    Ok(())
}

/// The error for a reply that was positive but not the one the command expects.
fn unexpected(expected: &str, reply: &lettre::transport::smtp::response::Response) -> MailError {
    let code = u16::from(reply.code());

    MailError::smtp(
        format!(
            "Expected response code \"{expected}\" but got code \"{code}\", with message \"{code} {}\".",
            reply.message().collect::<Vec<_>>().join("\n")
        ),
        code,
    )
}

/// Turn a refusal into the error the failure classifier reads: the reply code, and the command's
/// expected reply in the text, which is how a refused `RCPT TO` is told apart from the rest.
fn failure(error: TransportError, expected: Option<&str>) -> MailError {
    let (Some(code), Some(expected)) = (error.status(), expected) else {
        return MailError::smtp(error.to_string(), error.status().map(u16::from).unwrap_or(0));
    };

    let code = u16::from(code);
    let text = std::error::Error::source(&error)
        .map(ToString::to_string)
        .unwrap_or_default();

    MailError::smtp(
        format!("Expected response code \"{expected}\" but got code \"{code}\", with message \"{code} {text}\"."),
        code,
    )
}

fn authentication_failure(target: &Target, error: TransportError) -> MailError {
    let code = error.status().map(u16::from).unwrap_or(0);

    MailError::smtp(
        format!(
            "Failed to authenticate on SMTP server with username \"{}\" using the following authenticators: \"PLAIN\", \"LOGIN\". {error}",
            target.username
        ),
        code,
    )
}

/// The SMTP verifier that opens a real connection.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeSmtpVerifier;

#[async_trait]
impl SmtpVerifier for NativeSmtpVerifier {
    async fn verify(&self, connection: &MailerConnection) -> Result<(), MailError> {
        let ssl = connection.setting("encryption").as_deref().unwrap_or("tls") == "ssl";
        let host = connection.setting("host").unwrap_or_default();
        let port = connection.setting("port").unwrap_or_default();
        let address = format!("{}://{host}:{port}", if ssl { "ssl" } else { "tcp" });

        let refused = |reason: String| MailError::runtime(format!("Could not connect to {address}: {reason}"));

        let port = port
            .trim()
            .parse::<u16>()
            .map_err(|_| refused("invalid port".to_owned()))?;

        let socket = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect((host.as_str(), port)))
            .await
            .map_err(|_| refused("Connection timed out".to_owned()))?
            .map_err(|error| refused(describe(&error)))?;

        let greeted = if ssl {
            let name =
                rustls::pki_types::ServerName::try_from(host.clone()).map_err(|error| refused(error.to_string()))?;

            let stream = tokio::time::timeout(CONNECT_TIMEOUT, tls_connector()?.connect(name, socket))
                .await
                .map_err(|_| refused("Connection timed out".to_owned()))?
                .map_err(|error| refused(describe(&error)))?;

            greeting(stream).await
        } else {
            greeting(socket).await
        };

        if !greeted {
            return Err(MailError::runtime(format!(
                "The SMTP server at {address} did not return a valid greeting."
            )));
        }

        Ok(())
    }
}

/// Whether the server's first reply starts with a success digit.
async fn greeting<S: AsyncRead + Unpin>(mut stream: S) -> bool {
    let mut buffer = [0_u8; 512];

    match tokio::time::timeout(GREETING_TIMEOUT, stream.read(&mut buffer)).await {
        Ok(Ok(read)) => read > 0 && buffer[0] == b'2',
        _ => false,
    }
}

fn tls_connector() -> Result<tokio_rustls::TlsConnector, MailError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|error| MailError::runtime(error.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();

    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)))
}

/// An I/O error without the OS error number PHP never shows.
fn describe(error: &std::io::Error) -> String {
    let text = error.to_string();

    match text.find(" (os error") {
        Some(position) => text[..position].to_owned(),
        None => text,
    }
}

#[singleton(as = dyn SmtpSender)]
async fn smtp_sender() -> laravel::Result<NativeSmtpSender> {
    Ok(NativeSmtpSender)
}

#[singleton(as = dyn SmtpVerifier)]
async fn smtp_verifier() -> laravel::Result<NativeSmtpVerifier> {
    Ok(NativeSmtpVerifier)
}
