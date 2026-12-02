use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use crate::actions::mailer_connections::{
    ConnectionData, create_connection, delete_connection, update_connection, update_signature, verify_connection,
};
use crate::http::params::MailerConnectionParam;
use crate::models::{ConnectionSettings, CurrentTeam, MailerConnection, MailerConnectionStatus, Signature, User};
use crate::services::gateway::{MailerGateway, OAuthProvider};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
pub struct ConnectionInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_length(255))]
    pub host: String,
    #[validate(required, min_value(1), max_value(65535))]
    pub port: i64,
    #[validate(max_length(255))]
    pub username: Option<String>,
    #[validate(max_length(255))]
    pub password: Option<String>,
    #[validate(required, one_of("none", "tls", "ssl"))]
    pub encryption: String,
    #[validate(required, email, max_length(255))]
    pub from_email: String,
    #[validate(max_length(255))]
    pub from_name: Option<String>,
    #[validate(max_length(255))]
    pub imap_host: Option<String>,
    #[validate(min_value(1), max_value(65535))]
    pub imap_port: Option<i64>,
    #[validate(one_of("ssl", "tls", "starttls", "none"))]
    pub imap_encryption: Option<String>,
    #[validate(max_length(255))]
    pub imap_username: Option<String>,
    #[validate(max_length(255))]
    pub imap_password: Option<String>,
    #[validate(min_value(1), max_value(4294967295))]
    pub sending_limit: Option<i64>,
    #[validate(min_value(1), max_value(4294967295))]
    pub min_seconds_between_sends: Option<i64>,
}

impl ValidatesRequest for ConnectionInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }
}

fn filled(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

impl ConnectionInput {
    /// The settings stored in the encrypted column. A blank IMAP field is stored as null, and a
    /// blank password is left out so an update keeps the stored credential.
    fn data(self) -> ConnectionData {
        let mut settings = ConnectionSettings::new();

        for (key, value) in [
            ("host", json!(self.host)),
            ("port", json!(self.port)),
            ("username", json!(filled(self.username))),
            ("encryption", json!(self.encryption)),
            ("from_email", json!(self.from_email)),
            ("from_name", json!(filled(self.from_name))),
            ("imap_host", json!(filled(self.imap_host))),
            ("imap_port", json!(self.imap_port)),
            ("imap_encryption", json!(filled(self.imap_encryption))),
            ("imap_username", json!(filled(self.imap_username))),
        ] {
            settings.insert(key.to_owned(), value);
        }

        if let Some(password) = filled(self.password) {
            settings.insert("password".to_owned(), json!(password));
        }

        if let Some(password) = filled(self.imap_password) {
            settings.insert("imap_password".to_owned(), json!(password));
        }

        ConnectionData {
            name: self.name,
            settings,
            sending_limit: self.sending_limit,
            min_seconds_between_sends: self.min_seconds_between_sends,
        }
    }
}

#[laravel::input]
pub struct SignatureInput {
    #[validate(min_value(1))]
    pub signature_id: Option<i64>,
}

impl ValidatesRequest for SignatureInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;

        Ok(rules.field(
            "signature_id",
            [Rule::exists(Signature::id).filter(Signature::team_id.eq(team.id))],
        ))
    }
}

pub async fn index(Bound(team): Bound<CurrentTeam>, gateway: Inject<dyn MailerGateway>) -> laravel::Result<Page> {
    let connections = MailerConnection::query()
        .filter(MailerConnection::team_id.eq(team.id))
        .order_by(MailerConnection::name)
        .get()
        .await?
        .iter()
        .map(summary)
        .collect::<Vec<_>>();

    let signatures = Signature::query()
        .filter(Signature::for_team(team.id))
        .order_by(Signature::is_default.desc())
        .order_by(Signature::name)
        .get()
        .await?
        .into_iter()
        .map(|signature| {
            json!({
                "id": signature.id,
                "name": signature.name,
                "is_default": signature.is_default,
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "mailer-connections/index",
        props! {
            connections,
            signatures,
            oauth => json!({
                "gmail": gateway.oauth_configured(OAuthProvider::Gmail),
                "outlook": gateway.oauth_configured(OAuthProvider::Outlook),
            }),
            can => json!({ "create": true }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<ConnectionInput>,
) -> laravel::Result<Redirect> {
    create_connection(&team, &user, input.data()).await?;

    toast::success("Connection created.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    Bound(MailerConnectionParam(connection)): Bound<MailerConnectionParam>,
    Valid(input): Valid<ConnectionInput>,
) -> laravel::Result<Redirect> {
    let mut connection = connection.in_team(&team)?;

    update_connection(&mut connection, input.data()).await?;

    toast::success("Connection updated.")?;

    Ok(Redirect::back())
}

pub async fn signature(
    Bound(team): Bound<CurrentTeam>,
    Bound(MailerConnectionParam(connection)): Bound<MailerConnectionParam>,
    Valid(input): Valid<SignatureInput>,
) -> laravel::Result<Redirect> {
    let mut connection = connection.in_team(&team)?;
    let signature = match input.signature_id {
        Some(id) => Some(Signature::find_or_fail(id).await?),
        None => None,
    };

    update_signature(&mut connection, signature.as_ref()).await?;

    toast::success("Signature updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    Bound(MailerConnectionParam(connection)): Bound<MailerConnectionParam>,
) -> laravel::Result<Redirect> {
    delete_connection(connection.in_team(&team)?).await?;

    toast::success("Connection deleted.")?;

    Ok(Redirect::back())
}

pub async fn verify(
    Bound(team): Bound<CurrentTeam>,
    Bound(MailerConnectionParam(connection)): Bound<MailerConnectionParam>,
    gateway: Inject<dyn MailerGateway>,
) -> laravel::Result<Redirect> {
    let mut connection = connection.in_team(&team)?;

    verify_connection(&mut connection, &*gateway).await?;

    if connection.status == MailerConnectionStatus::Active {
        toast::success("Connection verified.")?;
    } else {
        toast::error(
            connection
                .exception_data
                .as_ref()
                .and_then(|data| data.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("Unable to verify the connection."),
        )?;
    }

    Ok(Redirect::back())
}

/// The sends the day's cap is counting, so the meter cannot disagree with it.
///
/// `sent_count` is the counter the send job enforces, reset lazily on the next send after
/// `sending_limit_refreshed_at` passes. While that window is still open the counter is today's and
/// is shown as it is; once it has passed the counter is yesterday's and the meter reads 0.
fn sent_today(connection: &MailerConnection) -> i64 {
    match &connection.sending_limit_refreshed_at {
        Some(refreshed_at) if *refreshed_at > laravel::now().into() => connection.sent_count,
        _ => 0,
    }
}

/// The first of `keys` the settings hold a value for, as `??` chains read them.
fn setting(settings: &ConnectionSettings, keys: &[&str]) -> Value {
    keys.iter()
        .filter_map(|key| settings.get(*key))
        .find(|value| !value.is_null())
        .cloned()
        .unwrap_or(Value::Null)
}

/// The connection as the client sees it. SMTP and IMAP credentials, and OAuth tokens, are never
/// included.
fn summary(connection: &MailerConnection) -> Value {
    let settings = connection.settings();
    let display_status = connection.display_status();

    json!({
        "id": connection.id,
        "name": connection.name,
        "signature_id": connection.signature_id,
        "mailer_type": connection.mailer_type,
        "mailer_type_label": connection.mailer_type.label(),
        "host": setting(&settings, &["host"]),
        "port": setting(&settings, &["port"]),
        "username": setting(&settings, &["username"]),
        "encryption": setting(&settings, &["encryption"]),
        "from_email": setting(&settings, &["from_email", "email"]),
        "from_name": setting(&settings, &["from_name", "name"]),
        "imap_host": setting(&settings, &["imap_host"]),
        "imap_port": setting(&settings, &["imap_port"]),
        "imap_username": setting(&settings, &["imap_username"]),
        "imap_encryption": setting(&settings, &["imap_encryption"]),
        "status": connection.status,
        "status_label": connection.status.label(),
        "sent_count": connection.sent_count,
        "sent_today": sent_today(connection),
        "sending_limit": connection.sending_limit,
        "min_seconds_between_sends": connection.min_seconds_between_sends,
        "last_error": connection.exception_type,
        "last_error_message": exception_message(connection),
        "created_at": connection.created_at,
        "display_status": display_status,
        "display_status_label": display_status.label(),
        "needs_attention": connection.needs_attention(),
    })
}

/// The stored verification or runtime failure message, if any.
///
/// The exception class alone tells an operator nothing, so the banner shows the message the job or
/// the probe recorded. What is trimmed is the body around the reason: an HTTP client appends
/// `response: {"error":…}`, and the useful part is that reason, so it is kept and the rest dropped.
/// The cap bounds the rest.
fn exception_message(connection: &MailerConnection) -> Option<String> {
    let message = connection.exception_data.as_ref()?.get("message")?.as_str()?;

    if message.trim().is_empty() {
        return None;
    }

    let mut message = message.to_owned();

    if let Some(echo) = message.to_ascii_lowercase().find("response:") {
        let reason = provider_reason(&message[echo + "response:".len()..]);
        let head = message[..echo].trim().to_owned();

        message = match reason {
            Some(reason) => format!("{head}; {reason}"),
            None => head,
        };
    }

    Some(limit(message.trim(), 300))
}

/// Laravel's `Str::limit`: the first `max` characters, trailing space dropped, then `...`.
fn limit(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_owned();
    }

    let cut: String = value.chars().take(max).collect();

    format!("{}...", cut.trim_end())
}

/// The provider's own reason out of an echoed response body: `invalid_client` plus its description
/// is what separates a revoked grant from a bad secret.
fn provider_reason(body: &str) -> Option<String> {
    let decoded: Value = serde_json::from_str(body.trim()).ok()?;
    let decoded = decoded.as_object()?;

    let mut error = decoded.get("error").cloned();
    let mut description = decoded.get("error_description").cloned();

    if let Some(Value::Object(inner)) = &error {
        if let Some(message) = inner.get("message").filter(|message| message.is_string()) {
            description = Some(message.clone());
        }

        error = inner.get("type").or_else(|| inner.get("code")).cloned();
    }

    let error = error.and_then(|error| error.as_str().map(str::to_owned));
    let description = description.and_then(|description| description.as_str().map(str::to_owned));

    match (error, description) {
        (Some(error), Some(description)) if !description.is_empty() => Some(format!("{error}: {description}")),
        (Some(error), _) => Some(error),
        (None, description) => description,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_limits_like_laravel() {
        assert_eq!(limit("short", 300), "short");
        assert_eq!(limit(&"S".repeat(900), 300), format!("{}...", "S".repeat(300)));
        assert_eq!(limit("ab cd", 3), "ab...");
    }

    #[test]
    fn it_reads_the_provider_reason() {
        assert_eq!(
            provider_reason(r#" {"error":"invalid_client","error_description":"Unauthorized"}"#).as_deref(),
            Some("invalid_client: Unauthorized")
        );
        assert_eq!(
            provider_reason(r#"{"error":{"code":"Forbidden","message":"No access"}}"#).as_deref(),
            Some("Forbidden: No access")
        );
        assert_eq!(
            provider_reason(r#"{"error":"invalid_grant"}"#).as_deref(),
            Some("invalid_grant")
        );
        assert_eq!(provider_reason("<html>"), None);
    }
}
