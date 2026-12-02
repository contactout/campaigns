use async_trait::async_trait;
use laravel::http::client;
use serde_json::{Map, Value, json};

use super::mailer::{CampaignMailer, OutgoingMail};
use super::{MailError, SendResult};
use crate::models::{MailerConnection, MailerType};
use crate::services::oauth::OAuthTokenManager;

const GRAPH: &str = "https://graph.microsoft.com/v1.0/me";

/// Sends campaign emails through Microsoft Graph.
#[derive(Clone, Copy, Debug, Default)]
pub struct OutlookCampaignMailer;

#[async_trait]
impl CampaignMailer for OutlookCampaignMailer {
    async fn send(&self, connection: &MailerConnection, mail: &OutgoingMail<'_>) -> Result<SendResult, MailError> {
        if connection.mailer_type != MailerType::Outlook {
            return Err(MailError::runtime(
                "OutlookCampaignMailer requires an Outlook connection.",
            ));
        }

        let access_token = OAuthTokenManager.access_token(connection).await?;

        let from_email = connection
            .setting("from_email")
            .or_else(|| connection.setting("email"))
            .unwrap_or_default();
        let from_name = connection
            .setting("from_name")
            .or_else(|| connection.setting("name"))
            .unwrap_or_default();

        let mut message = json!({
            "subject": mail.subject,
            "body": { "contentType": "HTML", "content": mail.html },
            "toRecipients": [{ "emailAddress": address(mail.to, mail.to_name) }],
        });

        if !mail.headers.is_empty() {
            message["internetMessageHeaders"] = mail
                .headers
                .iter()
                .map(|(name, value)| json!({ "name": name, "value": value }))
                .collect();
        }

        if !from_email.is_empty() {
            message["from"] = json!({ "emailAddress": address(&from_email, Some(&from_name)) });
        }

        let reply_to_id = mail
            .thread
            .and_then(|thread| thread.reply_to_id.as_deref())
            .filter(|id| !id.is_empty());

        let id = match reply_to_id {
            Some(reply_to_id) => create_reply(&access_token, reply_to_id, &message).await?,
            None => create_message(&access_token, &message).await?,
        };

        send_message(&access_token, &id).await?;

        // The Graph id is known even when the follow-up read fails, so a later step can still
        // reply to this message.
        let result = SendResult {
            reply_to_id: Some(id.clone()),
            ..SendResult::default()
        };

        let response = client::get(format!("{GRAPH}/messages/{id}"))
            .token(&access_token)
            .query([("$select", "internetMessageId,conversationId")])
            .await?;

        if !response.successful() {
            return Ok(result);
        }

        let Ok(payload) = response.json::<Value>() else {
            return Ok(result);
        };

        if !payload.is_object() {
            return Ok(result);
        }

        Ok(SendResult {
            message_id: text(&payload, "internetMessageId").filter(|id| !id.is_empty()),
            thread_id: text(&payload, "conversationId").filter(|id| !id.is_empty()),
            reply_to_id: Some(id),
        })
    }
}

/// An address with its display name, leaving out whichever is empty.
fn address(address: &str, name: Option<&str>) -> Value {
    let mut object = Map::new();

    if !address.is_empty() {
        object.insert("address".to_owned(), json!(address));
    }

    if let Some(name) = name.filter(|name| !name.is_empty()) {
        object.insert("name".to_owned(), json!(name));
    }

    Value::Object(object)
}

fn text(payload: &Value, key: &str) -> Option<String> {
    match payload.get(key)? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

async fn create_message(access_token: &str, message: &Value) -> Result<String, MailError> {
    let response = client::post(format!("{GRAPH}/messages"))
        .token(access_token)
        .json(message.clone())
        .await?;

    if !response.successful() {
        return Err(MailError::from_response("Outlook message create failed.", &response));
    }

    created_id(&response.json::<Value>().unwrap_or(Value::Null))
        .ok_or_else(|| MailError::runtime("Outlook message create returned no id."))
}

async fn create_reply(access_token: &str, reply_to_id: &str, message: &Value) -> Result<String, MailError> {
    let response = client::post(format!("{GRAPH}/messages/{reply_to_id}/createReply"))
        .token(access_token)
        .await?;

    if !response.successful() {
        return Err(MailError::from_response("Outlook reply create failed.", &response));
    }

    let id = created_id(&response.json::<Value>().unwrap_or(Value::Null))
        .ok_or_else(|| MailError::runtime("Outlook reply create returned no id."))?;

    // Graph builds the reply's headers itself, so only the content is patched in.
    let mut update = message.clone();

    if let Some(object) = update.as_object_mut() {
        object.remove("internetMessageHeaders");
    }

    let patch = client::patch(format!("{GRAPH}/messages/{id}"))
        .token(access_token)
        .json(update)
        .await?;

    if !patch.successful() {
        return Err(MailError::from_response("Outlook reply update failed.", &patch));
    }

    Ok(id)
}

async fn send_message(access_token: &str, id: &str) -> Result<(), MailError> {
    let response = client::post(format!("{GRAPH}/messages/{id}/send"))
        .token(access_token)
        .await?;

    if !response.successful() {
        return Err(MailError::from_response("Outlook message send failed.", &response));
    }

    Ok(())
}

fn created_id(payload: &Value) -> Option<String> {
    text(payload, "id").filter(|id| !id.is_empty())
}
