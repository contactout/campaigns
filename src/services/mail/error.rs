use std::fmt;

use laravel::http::client::{self, Response};
use serde_json::Value;

/// One entry of a Google API error response's `errors` list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoogleError {
    pub reason: Option<String>,
    pub message: Option<String>,
}

/// What kind of failure a [`MailError`] describes. The send failure classifier reads this the way
/// the PHP one read the exception's class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailErrorKind {
    /// The connection has no usable credentials (`MailerAuthenticationException`).
    Authentication,
    /// Microsoft Graph or an OAuth token endpoint rejected a request (`MailerHttpException`).
    Http { status: u16, error_code: Option<String> },
    /// The Gmail API rejected a request (`Google\Service\Exception`).
    Google { status: u16, errors: Vec<GoogleError> },
    /// An SMTP server answered with a failure, or the transport failed (`TransportException`).
    /// `code` is the reply code, or 0 when the failure was not a reply.
    Smtp { code: u16 },
    /// A request never got a response (`ConnectionException`).
    Connection,
    /// Anything else (`RuntimeException`).
    Runtime,
}

/// A mail or OAuth failure. Like the PHP exceptions it replaces it can carry the failure that caused
/// it, which the classifier follows from the outermost one inwards.
#[derive(Clone, Debug)]
pub struct MailError {
    pub kind: MailErrorKind,
    pub message: String,
    pub previous: Option<Box<MailError>>,
}

impl MailError {
    pub fn new(kind: MailErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            previous: None,
        }
    }

    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(MailErrorKind::Runtime, message)
    }

    pub fn authentication(message: impl Into<String>) -> Self {
        Self::new(MailErrorKind::Authentication, message)
    }

    pub fn http(message: impl Into<String>, status: u16, error_code: Option<&str>) -> Self {
        Self::new(
            MailErrorKind::Http {
                status,
                error_code: error_code.map(str::to_owned),
            },
            message,
        )
    }

    pub fn smtp(message: impl Into<String>, code: u16) -> Self {
        Self::new(MailErrorKind::Smtp { code }, message)
    }

    pub fn connection(message: impl Into<String>) -> Self {
        Self::new(MailErrorKind::Connection, message)
    }

    pub fn google(message: impl Into<String>, status: u16, errors: Vec<GoogleError>) -> Self {
        Self::new(MailErrorKind::Google { status, errors }, message)
    }

    pub fn with_previous(mut self, previous: MailError) -> Self {
        self.previous = Some(Box::new(previous));

        self
    }

    /// Build the error from a failed Graph or OAuth response, reading Graph's `error.code` or the
    /// token endpoint's `error` string.
    pub fn from_response(message: impl Into<String>, response: &Response) -> Self {
        let payload = response.json::<Value>().ok();
        let error = payload.as_ref().and_then(|payload| payload.get("error"));

        let error_code = match error {
            Some(Value::Object(error)) => error.get("code").and_then(Value::as_str).map(str::to_owned),
            Some(Value::String(error)) => Some(error.clone()),
            _ => None,
        };

        Self::new(
            MailErrorKind::Http {
                status: response.status().as_u16(),
                error_code,
            },
            message,
        )
    }

    /// The class the PHP application stored in `exception_type` for this failure.
    pub fn class_name(&self) -> &'static str {
        match self.kind {
            MailErrorKind::Authentication => "App\\Exceptions\\Mail\\MailerAuthenticationException",
            MailErrorKind::Http { .. } => "App\\Exceptions\\Mail\\MailerHttpException",
            MailErrorKind::Google { .. } => "Google\\Service\\Exception",
            MailErrorKind::Smtp { .. } => "Symfony\\Component\\Mailer\\Exception\\TransportException",
            MailErrorKind::Connection => "Illuminate\\Http\\Client\\ConnectionException",
            MailErrorKind::Runtime => "RuntimeException",
        }
    }
}

impl fmt::Display for MailError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MailError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|previous| previous as &(dyn std::error::Error + 'static))
    }
}

impl From<client::Error> for MailError {
    fn from(error: client::Error) -> Self {
        match error {
            client::Error::Connection(_) => Self::connection(error.to_string()),
            other => Self::runtime(other.to_string()),
        }
    }
}

impl From<laravel::Error> for MailError {
    fn from(error: laravel::Error) -> Self {
        Self::runtime(error.to_string())
    }
}
