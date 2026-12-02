//! The seam between the mailer connection pages and the mail layer.
//!
//! The SMTP, IMAP, Gmail, Outlook and OAuth clients are written on `rewrite/lr-mail`. The HTTP layer
//! only needs four things from them, so it asks for those through [`MailerGateway`] and the
//! application registers whichever implementation exists. Until the mail layer merges, the
//! container holds [`Unavailable`], which reports every provider as not configured and every probe
//! as failed. When it merges, replace this file's contents with the real module and implement the
//! trait there (or call the real services from the handlers directly).
use std::sync::Arc;

use async_trait::async_trait;

use crate::models::{MailerConnection, MailerType};

/// A provider reached through OAuth, as it appears in `/mailer-connections/oauth/{provider}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OAuthProvider {
    Gmail,
    Outlook,
}

impl OAuthProvider {
    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "gmail" => Some(Self::Gmail),
            "outlook" => Some(Self::Outlook),
            _ => None,
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Gmail => "gmail",
            Self::Outlook => "outlook",
        }
    }

    pub fn mailer_type(self) -> MailerType {
        match self {
            Self::Gmail => MailerType::Gmail,
            Self::Outlook => MailerType::Outlook,
        }
    }
}

/// What a provider returns for an authorization code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: String,
    pub scope: Option<String>,
    pub email: String,
    pub name: Option<String>,
    pub provider_user_id: String,
}

/// A failed probe or token exchange: the class the PHP application stored in `exception_type` and
/// the message it stored in `exception_data`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderFailure {
    pub exception_type: String,
    pub message: String,
}

impl ProviderFailure {
    pub fn runtime(message: impl Into<String>) -> Self {
        Self {
            exception_type: "RuntimeException".to_owned(),
            message: message.into(),
        }
    }
}

#[async_trait]
pub trait MailerGateway: Send + Sync {
    /// Whether the provider has OAuth credentials, which the connections page and the redirect
    /// route both check.
    fn oauth_configured(&self, provider: OAuthProvider) -> bool;

    /// Where to send the user to authorize the application, carrying `state`.
    fn authorization_url(&self, provider: OAuthProvider, state: &str) -> String;

    /// Trade the authorization code the provider's callback received for tokens and the account.
    async fn exchange_code(&self, provider: OAuthProvider, code: &str) -> Result<OAuthTokens, ProviderFailure>;

    /// Probe the connection: an SMTP handshake, or a profile fetch for Gmail and Outlook.
    async fn verify(&self, connection: &MailerConnection) -> Result<(), ProviderFailure>;

    /// Bring forward the campaign emails held back while the connection was inactive, returning how
    /// many were resumed.
    async fn resume_deferred_emails(&self, connection: &MailerConnection) -> laravel::Result<u64>;
}

/// The gateway registered until the mail layer lands.
pub struct Unavailable;

#[async_trait]
impl MailerGateway for Unavailable {
    fn oauth_configured(&self, _provider: OAuthProvider) -> bool {
        false
    }

    fn authorization_url(&self, _provider: OAuthProvider, _state: &str) -> String {
        String::new()
    }

    async fn exchange_code(&self, _provider: OAuthProvider, _code: &str) -> Result<OAuthTokens, ProviderFailure> {
        Err(ProviderFailure::runtime("OAuth is not available."))
    }

    async fn verify(&self, _connection: &MailerConnection) -> Result<(), ProviderFailure> {
        Err(ProviderFailure::runtime("Connection checks are not available."))
    }

    async fn resume_deferred_emails(&self, _connection: &MailerConnection) -> laravel::Result<u64> {
        Ok(0)
    }
}

pub fn unavailable() -> Arc<dyn MailerGateway> {
    Arc::new(Unavailable)
}
