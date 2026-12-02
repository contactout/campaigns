use std::fmt::Debug;
use std::time::Duration;

use async_imap::Client;
use async_trait::async_trait;
use futures::TryStreamExt;
use laravel::time::Timestamp;
use mail_parser::{HeaderName, MessageParser, PartType};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;

use super::reader::MailboxReader;
use super::{InboundMessage, MailError, MailboxBatch, tls};
use crate::models::MailerConnection;

/// How long a whole mailbox read may take.
const READ_TIMEOUT: Duration = Duration::from_secs(120);

/// How long to wait for the server to accept a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// How a connection to the IMAP server is secured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Security {
    /// TLS from the first byte; the `ssl` and `tls` settings.
    Implicit,
    /// A plain connection upgraded with `STARTTLS`.
    StartTls,
    None,
}

/// Reads an SMTP connection's replies and bounces from its IMAP inbox.
///
/// The inbox is opened read-only in effect: messages are fetched with `BODY.PEEK` so reading
/// never marks them seen.
#[derive(Clone, Copy, Debug, Default)]
pub struct ImapMailboxReader;

struct Account {
    host: String,
    port: u16,
    security: Security,
    username: String,
    password: String,
}

impl Account {
    fn new(connection: &MailerConnection, host: String) -> Self {
        let security = match connection
            .setting("imap_encryption")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "ssl" | "tls" => Security::Implicit,
            "starttls" => Security::StartTls,
            _ => Security::None,
        };

        Self {
            host,
            port: connection
                .setting("imap_port")
                .and_then(|port| port.trim().parse().ok())
                .unwrap_or(993),
            security,
            username: connection.setting("imap_username").unwrap_or_default(),
            password: connection.setting("imap_password").unwrap_or_default(),
        }
    }
}

#[async_trait]
impl MailboxReader for ImapMailboxReader {
    async fn fetch(
        &self,
        connection: &MailerConnection,
        since: Option<Timestamp>,
        _limit: usize,
        _before: Option<Timestamp>,
        _skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        let host = connection.setting("imap_host").unwrap_or_default().trim().to_owned();

        if host.is_empty() {
            return Ok(MailboxBatch::empty());
        }

        let account = Account::new(connection, host);

        match tokio::time::timeout(READ_TIMEOUT, read_inbox(&account, since)).await {
            Ok(result) => result.map(|messages| MailboxBatch::new(messages, false)),
            Err(_) => Err(MailError::runtime(format!(
                "Reading the IMAP inbox at {}:{} timed out.",
                account.host, account.port
            ))),
        }
    }
}

async fn read_inbox(account: &Account, since: Option<Timestamp>) -> Result<Vec<InboundMessage>, MailError> {
    let address = (account.host.as_str(), account.port);

    let socket = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
        .await
        .map_err(|_| imap_error(account, "Connection timed out"))?
        .map_err(|error| imap_error(account, error))?;

    match account.security {
        Security::None => read(Client::new(socket), true, account, since).await,
        Security::Implicit => {
            let stream = upgrade(account, socket).await?;

            read(Client::new(stream), true, account, since).await
        }
        Security::StartTls => {
            let mut client = Client::new(socket);

            client
                .read_response()
                .await
                .map_err(|error| imap_error(account, error))?
                .ok_or_else(|| imap_error(account, "The server closed the connection"))?;

            client
                .run_command_and_check_ok("STARTTLS", None)
                .await
                .map_err(|error| imap_error(account, error))?;

            let stream = upgrade(account, client.into_inner()).await?;

            // The server sends no greeting after the upgrade.
            read(Client::new(stream), false, account, since).await
        }
    }
}

async fn upgrade(
    account: &Account,
    socket: TcpStream,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, MailError> {
    let name =
        rustls::pki_types::ServerName::try_from(account.host.clone()).map_err(|error| imap_error(account, error))?;

    tls::connector()?
        .connect(name, socket)
        .await
        .map_err(|error| imap_error(account, error))
}

async fn read<T>(
    mut client: Client<T>,
    greeting: bool,
    account: &Account,
    since: Option<Timestamp>,
) -> Result<Vec<InboundMessage>, MailError>
where
    T: AsyncRead + AsyncWrite + Unpin + Debug + Send,
{
    if greeting {
        client
            .read_response()
            .await
            .map_err(|error| imap_error(account, error))?
            .ok_or_else(|| imap_error(account, "The server closed the connection"))?;
    }

    let mut session = client
        .login(&account.username, &account.password)
        .await
        .map_err(|(error, _)| imap_error(account, error))?;

    session
        .select("INBOX")
        .await
        .map_err(|error| imap_error(account, error))?;

    let criteria = match since {
        Some(since) => format!("SINCE {}", since.strftime("%d-%b-%Y")),
        None => "UNSEEN".to_owned(),
    };

    let mut uids: Vec<u32> = session
        .uid_search(&criteria)
        .await
        .map_err(|error| imap_error(account, error))?
        .into_iter()
        .collect();

    uids.sort_unstable();

    let mut inbound = Vec::with_capacity(uids.len());

    if !uids.is_empty() {
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");

        let fetched: Vec<_> = session
            .uid_fetch(&set, "BODY.PEEK[]")
            .await
            .map_err(|error| imap_error(account, error))?
            .try_collect()
            .await
            .map_err(|error| imap_error(account, error))?;

        let mut fetched: Vec<_> = fetched
            .iter()
            .filter_map(|fetch| Some((fetch.uid?, fetch.body()?)))
            .collect();

        fetched.sort_by_key(|(uid, _)| *uid);

        inbound.extend(fetched.into_iter().filter_map(|(_, raw)| parse(raw)));
    }

    let _ = session.logout().await;

    Ok(inbound)
}

fn imap_error(account: &Account, error: impl std::fmt::Display) -> MailError {
    MailError::runtime(format!(
        "IMAP request to {}:{} failed: {error}",
        account.host, account.port
    ))
}

/// Read a raw RFC 822 message into the shape reply and bounce processing uses.
pub(super) fn parse(raw: &[u8]) -> Option<InboundMessage> {
    let message = MessageParser::default().parse(raw)?;

    let header = |name: HeaderName<'static>| {
        message
            .header_raw(name)
            .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };

    let in_reply_to = header(HeaderName::InReplyTo);

    // A message that only has an HTML body has no text body, as far as reply matching goes.
    let text = message
        .text_body
        .iter()
        .find_map(|id| match &message.parts.get(*id as usize)?.body {
            PartType::Text(text) => Some(text.to_string()),
            _ => None,
        });

    Some(InboundMessage {
        message_id: header(HeaderName::MessageId),
        in_reply_to: Some(in_reply_to).filter(|value| !value.is_empty()),
        references: header(HeaderName::References)
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
        from_email: message
            .from()
            .and_then(|from| from.first())
            .and_then(|from| from.address())
            .map(str::to_owned),
        subject: message.subject().unwrap_or_default().to_owned(),
        text,
        received_at: None,
        mailbox_id: None,
    })
}
