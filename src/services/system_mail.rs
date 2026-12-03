//! The `smtp` mailer that sends the application's own email: verification links, password resets
//! and team invitations. The framework ships Resend, SES and log transports but no SMTP, while
//! self-hosted installs upgraded from the PHP application set `MAIL_MAILER=smtp` with
//! `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`, `MAIL_PASSWORD` and `MAIL_SCHEME`, so this reads the
//! same variables. Campaign email goes through each connection's own SMTP server instead...
use std::time::Duration;

use laravel::config::Section;
use laravel::mail::{Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

pub const DRIVER: &str = "smtp";

#[derive(Debug, Clone, Section)]
pub struct SystemSmtp {
    #[env("MAIL_HOST")]
    pub host: Option<String>,
    #[env("MAIL_PORT")]
    pub port: Option<u16>,
    #[env("MAIL_USERNAME")]
    pub username: Option<String>,
    #[env("MAIL_PASSWORD")]
    pub password: Option<String>,
    #[env("MAIL_SCHEME")]
    pub scheme: Option<String>,
    #[env("MAIL_EHLO_DOMAIN")]
    pub ehlo_domain: Option<String>,
}

impl SystemSmtp {
    /// PHP's `.env` writes unset values as the string `null`...
    fn value(value: &Option<String>) -> Option<String> {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("null"))
            .map(str::to_owned)
    }

    fn host(&self) -> String {
        Self::value(&self.host).unwrap_or_else(|| "127.0.0.1".to_owned())
    }

    fn port(&self) -> u16 {
        self.port.unwrap_or(2525)
    }

    /// `smtps`, or port 465, connects over TLS from the start. Otherwise the connection upgrades
    /// with STARTTLS when the server offers it, as Symfony Mailer did for the PHP application.
    fn is_implicit_tls(&self) -> bool {
        Self::value(&self.scheme).is_some_and(|scheme| scheme.eq_ignore_ascii_case("smtps")) || self.port() == 465
    }
}

pub struct SmtpTransport {
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn from_settings(settings: &SystemSmtp, app_host: Option<String>) -> laravel::Result<Self> {
        let host = settings.host();
        let parameters = TlsParameters::new(host.clone()).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let tls = if settings.is_implicit_tls() {
            Tls::Wrapper(parameters)
        } else {
            Tls::Opportunistic(parameters)
        };

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host)
            .port(settings.port())
            .tls(tls)
            .timeout(Some(Duration::from_secs(30)));

        if let Some(domain) = SystemSmtp::value(&settings.ehlo_domain).or(app_host) {
            builder = builder.hello_name(ClientId::Domain(domain));
        }

        if let Some(username) = SystemSmtp::value(&settings.username) {
            let password = SystemSmtp::value(&settings.password).unwrap_or_default();
            builder = builder.credentials(Credentials::new(username, password));
        }

        Ok(Self {
            transport: builder.build(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let from = email
            .from()
            .email()
            .parse()
            .map_err(|_| laravel::Error::msg(format!("`{}` isn't a valid sender address", email.from().email())))?;
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(|address| {
                address
                    .email()
                    .parse()
                    .map_err(|_| laravel::Error::msg(format!("`{}` isn't a valid recipient", address.email())))
            })
            .collect::<laravel::Result<Vec<_>>>()?;

        let envelope = Envelope::new(Some(from), recipients).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let mime = email.to_mime().await?;

        self.transport
            .send_raw(&envelope, &mime)
            .await
            .map_err(|error| laravel::Error::msg(format!("SMTP delivery failed: {error}")))?;

        Ok(SentMessage::new(email.id()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(scheme: Option<&str>, port: Option<u16>) -> SystemSmtp {
        SystemSmtp {
            host: Some("smtp.example.com".into()),
            port,
            username: Some("null".into()),
            password: None,
            scheme: scheme.map(str::to_owned),
            ehlo_domain: None,
        }
    }

    #[test]
    fn smtps_and_port_465_use_implicit_tls() {
        assert!(settings(Some("smtps"), Some(587)).is_implicit_tls());
        assert!(settings(None, Some(465)).is_implicit_tls());
        assert!(!settings(Some("null"), Some(587)).is_implicit_tls());
        assert!(!settings(Some("smtp"), None).is_implicit_tls());
    }

    #[test]
    fn php_null_strings_count_as_unset() {
        assert_eq!(SystemSmtp::value(&Some("null".into())), None);
        assert_eq!(SystemSmtp::value(&Some(" ".into())), None);
        assert_eq!(SystemSmtp::value(&Some("me".into())), Some("me".into()));
        assert_eq!(settings(None, None).port(), 2525);
    }
}
