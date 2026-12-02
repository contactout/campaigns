//! The mailer connection actions the handlers share, as the PHP `Actions/MailerConnections` did.
use laravel::model::create;
use serde_json::{Value, json};

use crate::models::{ConnectionSettings, MailerConnection, MailerConnectionStatus, MailerType, Signature, Team, User};
use crate::services::gateway::{MailerGateway, OAuthTokens};

/// What the connection form submits besides the settings.
#[derive(Clone, Debug)]
pub struct ConnectionData {
    pub name: String,
    pub settings: ConnectionSettings,
    pub sending_limit: Option<i64>,
    pub min_seconds_between_sends: Option<i64>,
}

pub async fn create_connection(team: &Team, user: &User, data: ConnectionData) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        user_id: Some(user.id),
        name: data.name,
        mailer_type: MailerType::Smtp,
        smtp_setting: Some(data.settings),
        sending_limit: data.sending_limit,
        min_seconds_between_sends: data.min_seconds_between_sends,
        status: MailerConnectionStatus::Pending,
    })
    .await
}

/// Merges the submitted settings over the stored ones, so a blank password (which the form leaves
/// out of the settings) keeps the stored credential.
pub async fn update_connection(connection: &mut MailerConnection, data: ConnectionData) -> laravel::Result<()> {
    let mut settings = connection.settings();
    settings.extend(data.settings);

    connection
        .update()
        .name(data.name)
        .smtp_setting(Some(settings))
        .sending_limit(data.sending_limit)
        .min_seconds_between_sends(data.min_seconds_between_sends)
        .await?;

    Ok(())
}

pub async fn update_signature(connection: &mut MailerConnection, signature: Option<&Signature>) -> laravel::Result<()> {
    connection
        .update()
        .signature_id(signature.map(|signature| signature.id))
        .await?;

    Ok(())
}

pub async fn delete_connection(connection: MailerConnection) -> laravel::Result<()> {
    connection.delete().await
}

/// Probes the connection and records the outcome on it. A successful probe also resumes the
/// emails held back while the connection was inactive.
pub async fn verify_connection(connection: &mut MailerConnection, gateway: &dyn MailerGateway) -> laravel::Result<()> {
    match gateway.verify(connection).await {
        Err(failure) => {
            connection
                .update()
                .status(MailerConnectionStatus::Deactivated)
                .exception_type(Some(failure.exception_type))
                .exception_data(Some(json!({ "message": failure.message })))
                .threw_at(Some(laravel::now()))
                .await?;
        }
        Ok(()) => {
            connection
                .update()
                .status(MailerConnectionStatus::Active)
                .exception_type(None::<String>)
                .exception_data(None::<Value>)
                .threw_at(None::<laravel::time::Timestamp>)
                .await?;

            gateway.resume_deferred_emails(connection).await?;
        }
    }

    Ok(())
}

/// Creates the OAuth connection for the account, or reconnects the team's existing one for the
/// same address: reactivated, with fresh tokens, and its held-back emails resumed.
pub async fn create_oauth_connection(
    team: &Team,
    user: &User,
    mailer_type: MailerType,
    tokens: OAuthTokens,
    gateway: &dyn MailerGateway,
) -> laravel::Result<MailerConnection> {
    let email = tokens.email.trim().to_lowercase();
    let name = tokens
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(|| email.clone(), str::to_owned);

    let mut settings = ConnectionSettings::new();

    for (key, value) in [
        ("access_token", json!(tokens.access_token)),
        ("refresh_token", json!(tokens.refresh_token)),
        ("expires_at", json!(tokens.expires_at)),
        ("scope", json!(tokens.scope)),
        ("email", json!(email)),
        ("name", json!(name)),
        ("provider_user_id", json!(tokens.provider_user_id)),
        ("from_email", json!(email)),
        ("from_name", json!(name)),
    ] {
        settings.insert(key.to_owned(), value);
    }

    let existing = MailerConnection::query()
        .filter(MailerConnection::team_id.eq(team.id) & MailerConnection::mailer_type.eq(mailer_type))
        .get()
        .await?
        .into_iter()
        .find(|existing| {
            let settings = existing.settings();
            let stored = settings
                .get("email")
                .and_then(Value::as_str)
                .or_else(|| settings.get("from_email").and_then(Value::as_str))
                .unwrap_or_default();

            stored.to_lowercase() == email
        });

    let Some(mut connection) = existing else {
        return create!(MailerConnection {
            team_id: team.id,
            user_id: Some(user.id),
            name: name,
            mailer_type: mailer_type,
            smtp_setting: Some(settings),
            status: MailerConnectionStatus::Active,
        })
        .await;
    };

    connection
        .update()
        .user_id(Some(user.id))
        .name(name)
        .smtp_setting(Some(settings))
        .status(MailerConnectionStatus::Active)
        .exception_type(None::<String>)
        .exception_data(None::<Value>)
        .threw_at(None::<laravel::time::Timestamp>)
        .await?;

    gateway.resume_deferred_emails(&connection).await?;

    Ok(connection)
}
