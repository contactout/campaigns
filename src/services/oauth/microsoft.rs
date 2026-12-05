//! Microsoft identity platform OAuth for Outlook connections.

use laravel::http::client;
use serde_json::Value;

use super::{Exchange, Refreshed, expires_at, filled, filled_field, query_string, string_field};
use crate::config::services::Microsoft;
use crate::services::mail::MailError;

/// The scopes an Outlook connection asks for.
pub const SCOPES: [&str; 6] = [
    "openid",
    "offline_access",
    "profile",
    "User.Read",
    "Mail.Send",
    "Mail.Read",
];

const PROFILE_URL: &str = "https://graph.microsoft.com/v1.0/me";

fn config() -> Microsoft {
    laravel::config().section::<Microsoft>().clone()
}

fn redirect(config: &Microsoft) -> String {
    config
        .redirect_uri
        .clone()
        .filter(|uri| !uri.is_empty())
        .unwrap_or_else(|| laravel::url::to("/oauth/microsoft/callback"))
}

fn client_id(config: &Microsoft) -> String {
    config.client_id.clone().unwrap_or_default()
}

fn client_secret(config: &Microsoft) -> String {
    config.client_secret.clone().unwrap_or_default()
}

fn authority(config: &Microsoft) -> String {
    let tenant = config.tenant.clone().filter(|tenant| !tenant.is_empty());

    format!(
        "https://login.microsoftonline.com/{}",
        tenant.as_deref().unwrap_or("common")
    )
}

/// Whether the application has Microsoft credentials, so the connect button can be offered.
pub fn configured() -> bool {
    let config = config();

    filled(&config.client_id) && filled(&config.client_secret)
}

/// The URL that sends the user to Microsoft's consent screen.
pub fn authorize_url(state: &str) -> String {
    let config = config();

    let query = query_string(&[
        ("client_id", client_id(&config)),
        ("redirect_uri", redirect(&config)),
        ("response_type", "code".to_owned()),
        ("scope", SCOPES.join(" ")),
        ("response_mode", "query".to_owned()),
        ("state", state.to_owned()),
    ]);

    format!("{}/oauth2/v2.0/authorize?{query}", authority(&config))
}

/// Trade the authorization code Microsoft sent back for tokens and the account they belong to.
pub async fn exchange_code(code: &str) -> Result<Exchange, MailError> {
    let config = config();

    let response = client::post(format!("{}/oauth2/v2.0/token", authority(&config)))
        .form([
            ("code", code.to_owned()),
            ("client_id", client_id(&config)),
            ("client_secret", client_secret(&config)),
            ("redirect_uri", redirect(&config)),
            ("grant_type", "authorization_code".to_owned()),
            ("scope", SCOPES.join(" ")),
        ])
        .await?;

    if !response.successful() {
        return Err(MailError::runtime("Microsoft token exchange failed."));
    }

    let payload = response.json::<Value>().unwrap_or(Value::Null);

    let Some(access_token) = filled_field(&payload, "access_token") else {
        return Err(MailError::runtime(
            "Microsoft token exchange returned an invalid response.",
        ));
    };

    let profile = profile(&access_token).await?;

    Ok(Exchange {
        refresh_token: string_field(&payload, "refresh_token"),
        expires_at: expires_at(payload.get("expires_in")),
        scope: string_field(&payload, "scope"),
        email: profile.email,
        name: profile.name,
        provider_user_id: profile.id,
        access_token,
    })
}

/// Trade a refresh token for a new access token.
pub async fn refresh(refresh_token: &str) -> Result<Refreshed, MailError> {
    let config = config();

    let response = client::post(format!("{}/oauth2/v2.0/token", authority(&config)))
        .form([
            ("client_id", client_id(&config)),
            ("client_secret", client_secret(&config)),
            ("refresh_token", refresh_token.to_owned()),
            ("grant_type", "refresh_token".to_owned()),
            ("scope", SCOPES.join(" ")),
        ])
        .await?;

    if !response.successful() {
        return Err(MailError::from_response("Microsoft token refresh failed.", &response));
    }

    let payload = response.json::<Value>().unwrap_or(Value::Null);

    let Some(access_token) = filled_field(&payload, "access_token") else {
        return Err(MailError::runtime(
            "Microsoft token refresh returned an invalid response.",
        ));
    };

    Ok(Refreshed {
        refresh_token: string_field(&payload, "refresh_token").unwrap_or_else(|| refresh_token.to_owned()),
        expires_at: expires_at(payload.get("expires_in")),
        scope: string_field(&payload, "scope"),
        access_token,
    })
}

/// The Microsoft account an access token belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub email: String,
    pub name: Option<String>,
    pub id: String,
}

/// Read the account behind an access token from Microsoft Graph.
pub async fn profile(access_token: &str) -> Result<Profile, MailError> {
    let response = client::get(PROFILE_URL).token(access_token).await?;

    if !response.successful() {
        return Err(MailError::runtime("Microsoft Graph profile request failed."));
    }

    let payload = response.json::<Value>().unwrap_or(Value::Null);

    let Some(id) = filled_field(&payload, "id") else {
        return Err(MailError::runtime(
            "Microsoft Graph profile returned an invalid response.",
        ));
    };

    let email = string_field(&payload, "mail")
        .or_else(|| string_field(&payload, "userPrincipalName"))
        .unwrap_or_default();

    if email.is_empty() {
        return Err(MailError::runtime(
            "Microsoft Graph profile did not include an email address.",
        ));
    }

    Ok(Profile {
        email,
        name: string_field(&payload, "displayName"),
        id,
    })
}
