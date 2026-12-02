use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

use super::{google, microsoft};
use crate::models::{ConnectionSettings, MailerConnection, MailerType};
use crate::services::mail::MailError;

/// How long before an access token expires that it is refreshed instead of used.
const REFRESH_WINDOW_SECONDS: i64 = 60;

/// Hands out a usable access token for an OAuth mailer connection, refreshing it when it is about
/// to expire and saving the refreshed tokens on the connection.
#[derive(Clone, Copy, Debug, Default)]
pub struct OAuthTokenManager;

impl OAuthTokenManager {
    pub async fn access_token(&self, connection: &MailerConnection) -> Result<String, MailError> {
        let settings = connection.settings();
        let access_token = text(&settings, "access_token");

        if access_token.is_empty() {
            return Err(MailError::authentication(
                "Mailer connection is missing an access token.",
            ));
        }

        if !needs_refresh(settings.get("expires_at")) {
            return Ok(access_token);
        }

        let refresh_token = text(&settings, "refresh_token");

        if refresh_token.is_empty() {
            return Err(MailError::authentication(
                "Mailer connection is missing a refresh token.",
            ));
        }

        let refreshed = match connection.mailer_type {
            MailerType::Gmail => google::refresh(&refresh_token).await?,
            MailerType::Outlook => microsoft::refresh(&refresh_token).await?,
            MailerType::Smtp => {
                return Err(MailError::authentication(
                    "Mailer connection does not support OAuth token refresh.",
                ));
            }
        };

        let scope = refreshed
            .scope
            .clone()
            .map(Value::String)
            .or_else(|| settings.get("scope").cloned())
            .unwrap_or(Value::Null);

        let mut merged = settings;
        merged.insert("access_token".to_owned(), Value::String(refreshed.access_token.clone()));
        merged.insert("refresh_token".to_owned(), Value::String(refreshed.refresh_token));
        merged.insert("expires_at".to_owned(), Value::String(refreshed.expires_at));
        merged.insert("scope".to_owned(), scope);

        // Save through a copy: only the settings are written, so the caller's connection is never
        // overwritten with stale columns.
        let mut stored = connection.clone();
        update!(stored { smtp_setting: merged }).await?;

        Ok(refreshed.access_token)
    }
}

fn text(settings: &ConnectionSettings, key: &str) -> String {
    match settings.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// Whether the token expires within the refresh window, or has no usable expiry.
fn needs_refresh(expires_at: Option<&Value>) -> bool {
    let Some(Value::String(expires_at)) = expires_at else {
        return true;
    };

    let Ok(expiry) = expires_at.trim().parse::<Timestamp>() else {
        return true;
    };

    let threshold = laravel::now()
        .timestamp()
        .checked_add(REFRESH_WINDOW_SECONDS.seconds())
        .unwrap_or_else(|_| laravel::now().timestamp());

    expiry <= threshold
}
