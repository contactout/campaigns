//! Google OAuth for Gmail connections.

use laravel::http::client;
use serde_json::Value;

use super::{Exchange, Refreshed, expires_at, filled, filled_field, query_string, string_field};
use crate::config::services::Google;
use crate::services::mail::MailError;

/// The scopes a Gmail connection asks for.
pub const SCOPES: [&str; 5] = [
    "openid",
    "email",
    "profile",
    "https://www.googleapis.com/auth/gmail.send",
    "https://www.googleapis.com/auth/gmail.readonly",
];

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v3/userinfo";

fn config() -> Google {
    laravel::config().section::<Google>().clone()
}

fn redirect(config: &Google) -> String {
    config
        .redirect_uri
        .clone()
        .filter(|uri| !uri.is_empty())
        .unwrap_or_else(|| laravel::url::to("/oauth/google/callback"))
}

fn client_id(config: &Google) -> String {
    config.client_id.clone().unwrap_or_default()
}

fn client_secret(config: &Google) -> String {
    config.client_secret.clone().unwrap_or_default()
}

/// Whether the application has Google credentials, so the connect button can be offered.
pub fn configured() -> bool {
    let config = config();

    filled(&config.client_id) && filled(&config.client_secret)
}

/// The URL that sends the user to Google's consent screen.
pub fn authorize_url(state: &str) -> String {
    let config = config();

    let query = query_string(&[
        ("client_id", client_id(&config)),
        ("redirect_uri", redirect(&config)),
        ("response_type", "code".to_owned()),
        ("scope", SCOPES.join(" ")),
        ("access_type", "offline".to_owned()),
        ("prompt", "consent".to_owned()),
        ("include_granted_scopes", "true".to_owned()),
        ("state", state.to_owned()),
    ]);

    format!("https://accounts.google.com/o/oauth2/v2/auth?{query}")
}

/// Trade the authorization code Google sent back for tokens and the account they belong to.
pub async fn exchange_code(code: &str) -> Result<Exchange, MailError> {
    let config = config();

    let response = client::post(TOKEN_URL)
        .form([
            ("code", code.to_owned()),
            ("client_id", client_id(&config)),
            ("client_secret", client_secret(&config)),
            ("redirect_uri", redirect(&config)),
            ("grant_type", "authorization_code".to_owned()),
        ])
        .await?;

    if !response.successful() {
        return Err(MailError::runtime("Google token exchange failed."));
    }

    let payload = response.json::<Value>().unwrap_or(Value::Null);

    let Some(access_token) = filled_field(&payload, "access_token") else {
        return Err(MailError::runtime(
            "Google token exchange returned an invalid response.",
        ));
    };

    let profile = user_info(&access_token).await?;

    Ok(Exchange {
        refresh_token: string_field(&payload, "refresh_token"),
        expires_at: expires_at(payload.get("expires_in")),
        scope: string_field(&payload, "scope"),
        email: profile.email,
        name: profile.name,
        provider_user_id: profile.sub,
        access_token,
    })
}

/// Trade a refresh token for a new access token.
pub async fn refresh(refresh_token: &str) -> Result<Refreshed, MailError> {
    let config = config();

    let response = client::post(TOKEN_URL)
        .form([
            ("client_id", client_id(&config)),
            ("client_secret", client_secret(&config)),
            ("refresh_token", refresh_token.to_owned()),
            ("grant_type", "refresh_token".to_owned()),
        ])
        .await?;

    if !response.successful() {
        return Err(MailError::from_response("Google token refresh failed.", &response));
    }

    let payload = response.json::<Value>().unwrap_or(Value::Null);

    let Some(access_token) = filled_field(&payload, "access_token") else {
        return Err(MailError::runtime("Google token refresh returned an invalid response."));
    };

    Ok(Refreshed {
        refresh_token: string_field(&payload, "refresh_token").unwrap_or_else(|| refresh_token.to_owned()),
        expires_at: expires_at(payload.get("expires_in")),
        scope: string_field(&payload, "scope"),
        access_token,
    })
}

struct UserInfo {
    email: String,
    name: Option<String>,
    sub: String,
}

async fn user_info(access_token: &str) -> Result<UserInfo, MailError> {
    let response = client::get(USERINFO_URL).token(access_token).await?;

    if !response.successful() {
        return Err(MailError::runtime("Google userinfo request failed."));
    }

    let payload = response.json::<Value>().unwrap_or(Value::Null);

    let (Some(email), Some(sub)) = (filled_field(&payload, "email"), filled_field(&payload, "sub")) else {
        return Err(MailError::runtime("Google userinfo returned an invalid response."));
    };

    Ok(UserInfo {
        email,
        name: string_field(&payload, "name"),
        sub,
    })
}
