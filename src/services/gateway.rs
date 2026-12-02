//! The seam between the mailer connection pages and the mail layer.
//!
//! The HTTP layer needs five things from the SMTP, Gmail, Outlook and OAuth clients, so it asks for
//! them through [`MailerGateway`]. The application registers [`Live`], which calls the real
//! clients; tests swap in a fake.
use std::sync::Arc;

use async_trait::async_trait;

use crate::models::{MailerConnection, MailerType};
use crate::services::mail::{MailError, verify_connection};
use crate::services::oauth::{google, microsoft};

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

/// The gateway the application runs with: the real OAuth clients and connection probes.
pub struct Live;

#[async_trait]
impl MailerGateway for Live {
    fn oauth_configured(&self, provider: OAuthProvider) -> bool {
        match provider {
            OAuthProvider::Gmail => google::configured(),
            OAuthProvider::Outlook => microsoft::configured(),
        }
    }

    fn authorization_url(&self, provider: OAuthProvider, state: &str) -> String {
        match provider {
            OAuthProvider::Gmail => google::authorize_url(state),
            OAuthProvider::Outlook => microsoft::authorize_url(state),
        }
    }

    async fn exchange_code(&self, provider: OAuthProvider, code: &str) -> Result<OAuthTokens, ProviderFailure> {
        let exchange = match provider {
            OAuthProvider::Gmail => google::exchange_code(code).await,
            OAuthProvider::Outlook => microsoft::exchange_code(code).await,
        }
        .map_err(ProviderFailure::from)?;

        Ok(OAuthTokens {
            access_token: exchange.access_token,
            refresh_token: exchange.refresh_token,
            expires_at: exchange.expires_at,
            scope: exchange.scope,
            email: exchange.email,
            name: exchange.name,
            provider_user_id: exchange.provider_user_id,
        })
    }

    async fn verify(&self, connection: &MailerConnection) -> Result<(), ProviderFailure> {
        verify_connection(connection).await.map_err(ProviderFailure::from)
    }

    /// Resuming deferred campaign emails belongs to the campaigns area, which holds the sending
    /// window and the deferral marker; until it lands nothing is resumed.
    async fn resume_deferred_emails(&self, _connection: &MailerConnection) -> laravel::Result<u64> {
        Ok(0)
    }
}

impl From<MailError> for ProviderFailure {
    fn from(error: MailError) -> Self {
        Self {
            exception_type: error.class_name().to_owned(),
            message: error.message,
        }
    }
}

pub fn live() -> Arc<dyn MailerGateway> {
    Arc::new(Live)
}
