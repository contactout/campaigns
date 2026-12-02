#![allow(dead_code)]

use app::models::{MailerConnection, MailerConnectionStatus, MailerType, Team};
use laravel::model::create;
use serde_json::{Value, json};

/// Settings for an SMTP connection that sends as `from@example.com`.
pub fn smtp_settings() -> Value {
    json!({
        "host": "smtp.example.com",
        "port": 587,
        "encryption": "tls",
        "username": "user",
        "password": "secret",
        "from_email": "from@example.com",
        "from_name": "From Name",
    })
}

/// Settings for an OAuth connection with a token that is still valid.
pub fn oauth_settings(email: &str) -> Value {
    json!({
        "access_token": "access-token",
        "refresh_token": "refresh-token",
        "expires_at": "2099-01-01T00:00:00+00:00",
        "scope": "scope",
        "email": email,
        "name": "Sender Name",
        "provider_user_id": "provider-id",
        "from_email": email,
        "from_name": "Sender Name",
    })
}

/// An active connection of the given type for the team.
pub async fn connection(team: &Team, mailer_type: MailerType, settings: Value) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        name: "Connection",
        mailer_type,
        smtp_setting: serde_json::from_value::<std::collections::BTreeMap<String, Value>>(settings)
            .expect("settings are an object"),
        status: MailerConnectionStatus::Active,
    })
    .await
}
