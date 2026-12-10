use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{GoogleError, MailError, MailErrorKind};

/// Why a campaign email could not be sent, which decides what happens next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SendFailureType {
    /// The provider rejected this recipient; only this email is affected.
    Recipient,
    /// A temporary problem (throttling, timeouts, provider outages); retry later.
    Transient,
    /// The connection's credentials or configuration are broken.
    Connection,
}

impl SendFailureType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recipient => "recipient",
            Self::Transient => "transient",
            Self::Connection => "connection",
        }
    }
}

/// SMTP reply codes that reject the recipient's mailbox when they answer `RCPT TO`.
const SMTP_RECIPIENT_CODES: [u16; 4] = [550, 551, 553, 554];

/// How the SMTP client reports the codes `RCPT TO` expects; no other command expects them.
pub const SMTP_RCPT_EXPECTED: &str = "\"250/251/252\"";

/// SMTP reply codes that reject the connection's credentials.
const SMTP_CONNECTION_CODES: [u16; 3] = [530, 534, 535];

/// Provider reasons that mark a 403 as throttling rather than a permission error.
const RATE_LIMIT_REASONS: [&str; 3] = ["rateLimitExceeded", "userRateLimitExceeded", "dailyLimitExceeded"];

/// Provider error codes that reject the recipient on a 400.
const INVALID_RECIPIENT_CODES: [&str; 2] = ["ErrorInvalidRecipients", "ErrorInvalidRecipient"];

/// OAuth token endpoint errors that mean the grant can no longer be used.
const OAUTH_GRANT_ERRORS: [&str; 3] = ["invalid_grant", "invalid_client", "unauthorized_client"];

static POLICY_REJECTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b5\.7\.\d{1,3}\b|relay").expect("valid policy rejection pattern"));

static GOOGLE_RECIPIENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(to|cc|bcc) header\b|recipient").expect("valid recipient pattern"));

/// Decides whether a send failure is the recipient's, temporary, or the connection's.
///
/// The error and each of its `previous` causes are inspected in turn, outermost first, and the first
/// one that is recognised decides the result. Anything unrecognised is treated as transient: retrying
/// a few times is cheaper than bouncing a good address or deactivating a working connection, and the
/// caller caps the number of retries.
#[derive(Clone, Copy, Debug, Default)]
pub struct SendFailureClassifier;

impl SendFailureClassifier {
    pub fn classify(&self, error: &MailError) -> SendFailureType {
        let mut current = Some(error);

        while let Some(error) = current {
            if let Some(failure) = self.classify_one(error) {
                return failure;
            }

            current = error.previous.as_deref();
        }

        SendFailureType::Transient
    }

    fn classify_one(&self, error: &MailError) -> Option<SendFailureType> {
        match &error.kind {
            MailErrorKind::Authentication => Some(SendFailureType::Connection),
            MailErrorKind::Http { status, error_code } => self.classify_http(
                *status,
                error_code.as_deref(),
                &[],
                error_code
                    .as_deref()
                    .is_some_and(|code| INVALID_RECIPIENT_CODES.contains(&code)),
            ),
            MailErrorKind::Google { status, errors } => self.classify_http(
                *status,
                None,
                &Self::google_reasons(errors),
                Self::google_rejects_recipient(errors),
            ),
            MailErrorKind::Smtp { code } => Some(self.classify_smtp(*code, &error.message)),
            MailErrorKind::Connection => Some(SendFailureType::Transient),
            MailErrorKind::Runtime => None,
        }
    }

    /// Classify an SMTP failure by its reply code.
    fn classify_smtp(&self, code: u16, message: &str) -> SendFailureType {
        // Every failed login is reported this way, whatever reply code the server used.
        if message.contains("Failed to authenticate") || SMTP_CONNECTION_CODES.contains(&code) {
            return SendFailureType::Connection;
        }

        // A 5xx only says the address is bad when it answers RCPT TO. The same codes after MAIL FROM
        // or DATA reject the sender or the content, and a 5.7.x or relay refusal at RCPT TO is a
        // policy on the sender; those would bounce every contact in turn, so they are retried and
        // capped.
        if SMTP_RECIPIENT_CODES.contains(&code)
            && message.contains(SMTP_RCPT_EXPECTED)
            && !self.is_smtp_policy_rejection(message)
        {
            return SendFailureType::Recipient;
        }

        // 4xx, timeouts and dropped connections (code 0), and any other 5xx.
        SendFailureType::Transient
    }

    /// Whether an SMTP reply is a policy refusal rather than an unknown mailbox.
    ///
    /// Shared with bounce report parsing, which must not condemn an address for a refusal aimed at
    /// the sender.
    pub fn is_smtp_policy_rejection(&self, message: &str) -> bool {
        POLICY_REJECTION.is_match(message)
    }

    /// Classify a Gmail or Graph HTTP failure.
    fn classify_http(
        &self,
        status: u16,
        error_code: Option<&str>,
        reasons: &[&str],
        rejects_recipient: bool,
    ) -> Option<SendFailureType> {
        match status {
            400 => {
                if error_code.is_some_and(|code| OAUTH_GRANT_ERRORS.contains(&code)) {
                    Some(SendFailureType::Connection)
                } else if rejects_recipient {
                    Some(SendFailureType::Recipient)
                } else {
                    Some(SendFailureType::Transient)
                }
            }
            401 => Some(SendFailureType::Connection),
            403 => {
                if reasons.iter().any(|reason| RATE_LIMIT_REASONS.contains(reason)) {
                    Some(SendFailureType::Transient)
                } else {
                    Some(SendFailureType::Connection)
                }
            }
            // 429, 5xx, and code 0 from a request that never got a response.
            0 => None,
            _ => Some(SendFailureType::Transient),
        }
    }

    fn google_reasons(errors: &[GoogleError]) -> Vec<&str> {
        errors.iter().filter_map(|error| error.reason.as_deref()).collect()
    }

    /// Whether a Google API error rejects the recipient address.
    ///
    /// Gmail answers an unusable address with `invalidArgument` and "Invalid To header"; the same
    /// reason for any other argument (the sender, the thread) is not about the recipient.
    fn google_rejects_recipient(errors: &[GoogleError]) -> bool {
        errors.iter().any(|error| {
            error.reason.as_deref() == Some("invalidArgument")
                && GOOGLE_RECIPIENT.is_match(error.message.as_deref().unwrap_or_default())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn google(status: u16, reason: &str, message: &str) -> MailError {
        MailError::google(
            format!("{{\"error\": {{\"code\": {status}}}}}"),
            status,
            vec![GoogleError {
                reason: Some(reason.to_owned()),
                message: Some(message.to_owned()),
            }],
        )
    }

    /// Wrapped the way the Gmail API client wraps a failure.
    fn gmail_wrapped(error: MailError) -> MailError {
        MailError::runtime(format!("Gmail send failed: {}", error.message)).with_previous(error)
    }

    fn smtp(code: u16, message: &str) -> MailError {
        MailError::smtp(message, code)
    }

    #[test]
    fn classifies_send_failures() {
        use SendFailureType::{Connection, Recipient, Transient};

        let cases: Vec<(&str, MailError, SendFailureType)> = vec![
            (
                "smtp 550 user unknown",
                smtp(
                    550,
                    "Expected response code \"250/251/252\" but got code \"550\", with message \"550 5.1.1 User unknown\".",
                ),
                Recipient,
            ),
            (
                "smtp 553 mailbox name not allowed",
                smtp(553, "Expected response code \"250/251/252\" but got code \"553\"."),
                Recipient,
            ),
            (
                "smtp 554 after rcpt",
                smtp(554, "Expected response code \"250/251/252\" but got code \"554\"."),
                Recipient,
            ),
            (
                "smtp 554 after data",
                smtp(554, "Expected response code \"250\" but got code \"554\"."),
                Transient,
            ),
            (
                "smtp 550 sender rejected at mail from",
                smtp(
                    550,
                    "Expected response code \"250\" but got code \"550\", with message \"550 5.1.0 Sender address rejected\".",
                ),
                Transient,
            ),
            (
                "smtp 550 spam rejection after data",
                smtp(
                    550,
                    "Expected response code \"250\" but got code \"550\", with message \"550 5.7.1 Message rejected as spam\".",
                ),
                Transient,
            ),
            (
                "smtp 553 sender not owned at mail from",
                smtp(
                    553,
                    "Expected response code \"250\" but got code \"553\", with message \"553 5.7.1 Sender address rejected: not owned by user\".",
                ),
                Transient,
            ),
            (
                "smtp 554 relay denied at rcpt",
                smtp(
                    554,
                    "Expected response code \"250/251/252\" but got code \"554\", with message \"554 5.7.1 <ada@example.com>: Relay access denied\".",
                ),
                Transient,
            ),
            (
                "smtp 550 policy block at rcpt",
                smtp(
                    550,
                    "Expected response code \"250/251/252\" but got code \"550\", with message \"550 5.7.1 Service unavailable, client host blocked\".",
                ),
                Transient,
            ),
            (
                "smtp 451 local error",
                smtp(451, "Expected response code \"250\" but got code \"451\"."),
                Transient,
            ),
            (
                "smtp 421 service unavailable",
                smtp(421, "Expected response code \"250\" but got code \"421\"."),
                Transient,
            ),
            (
                "smtp timeout",
                smtp(0, "Connection to \"smtp.example.com:587\" timed out."),
                Transient,
            ),
            (
                "smtp could not connect",
                smtp(
                    0,
                    "Connection could not be established with host \"smtp.example.com:587\".",
                ),
                Transient,
            ),
            (
                "smtp 535 bad credentials",
                smtp(535, "Failed to authenticate on SMTP server with username \"user\"."),
                Connection,
            ),
            (
                "smtp auth failure with a temporary code",
                smtp(454, "Failed to authenticate on SMTP server with username \"user\"."),
                Connection,
            ),
            (
                "smtp 530 authentication required",
                smtp(530, "Expected response code \"250\" but got code \"530\"."),
                Connection,
            ),
            (
                "gmail 429",
                gmail_wrapped(google(429, "rateLimitExceeded", "Provider error")),
                Transient,
            ),
            (
                "gmail 403 user rate limit",
                gmail_wrapped(google(403, "userRateLimitExceeded", "Provider error")),
                Transient,
            ),
            (
                "gmail 403 insufficient permissions",
                gmail_wrapped(google(403, "insufficientPermissions", "Provider error")),
                Connection,
            ),
            (
                "gmail 401",
                gmail_wrapped(google(401, "authError", "Provider error")),
                Connection,
            ),
            (
                "gmail 400 invalid recipient",
                gmail_wrapped(google(400, "invalidArgument", "Invalid To header")),
                Recipient,
            ),
            (
                "gmail 400 invalid sender",
                gmail_wrapped(google(400, "invalidArgument", "Invalid From header")),
                Transient,
            ),
            (
                "gmail 500",
                gmail_wrapped(google(500, "backendError", "Provider error")),
                Transient,
            ),
            (
                "graph 401",
                MailError::http("Outlook message send failed.", 401, Some("InvalidAuthenticationToken")),
                Connection,
            ),
            (
                "graph 403",
                MailError::http("Outlook message send failed.", 403, Some("ErrorAccessDenied")),
                Connection,
            ),
            (
                "graph 429",
                MailError::http("Outlook message send failed.", 429, Some("ApplicationThrottled")),
                Transient,
            ),
            (
                "graph 503",
                MailError::http("Outlook message send failed.", 503, None),
                Transient,
            ),
            (
                "graph 400 invalid recipients",
                MailError::http("Outlook message send failed.", 400, Some("ErrorInvalidRecipients")),
                Recipient,
            ),
            (
                "oauth refresh invalid grant",
                MailError::http("Google token refresh failed.", 400, Some("invalid_grant")),
                Connection,
            ),
            (
                "oauth token missing",
                MailError::authentication("Mailer connection is missing an access token."),
                Connection,
            ),
            (
                "http connection error",
                MailError::connection("cURL error 28: Operation timed out"),
                Transient,
            ),
            (
                "unknown exception",
                MailError::runtime("Something unexpected"),
                Transient,
            ),
        ];

        for (name, error, expected) in cases {
            assert_eq!(SendFailureClassifier.classify(&error), expected, "{name}");
        }
    }

    #[test]
    fn policy_rejections_are_recognised() {
        assert!(SendFailureClassifier.is_smtp_policy_rejection("550 5.7.1 blocked"));
        assert!(SendFailureClassifier.is_smtp_policy_rejection("554 Relay access denied"));
        assert!(!SendFailureClassifier.is_smtp_policy_rejection("550 5.1.1 User unknown"));
    }
}
