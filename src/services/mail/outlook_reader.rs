use std::collections::HashSet;

use async_trait::async_trait;
use laravel::http::client;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use super::reader::{MailboxReader, has_credentials};
use super::{InboundMessage, MailError, MailboxBatch};
use crate::models::{MailerConnection, MailerType};
use crate::services::oauth::{OAuthTokenManager, iso8601};

const INBOX: &str = "https://graph.microsoft.com/v1.0/me/mailFolders/inbox/messages";

/// The most messages Graph returns per page.
const MAX_PAGE_SIZE: usize = 100;

/// Reads an Outlook connection's inbox through Microsoft Graph.
#[derive(Clone, Copy, Debug, Default)]
pub struct OutlookMailboxReader;

#[async_trait]
impl MailboxReader for OutlookMailboxReader {
    async fn fetch(
        &self,
        connection: &MailerConnection,
        since: Option<Timestamp>,
        limit: usize,
        before: Option<Timestamp>,
        skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        if connection.mailer_type != MailerType::Outlook || !has_credentials(connection) {
            return Ok(MailboxBatch::empty());
        }

        let access_token = OAuthTokenManager.access_token(connection).await?;

        let mut query = json!({
            "$top": limit.min(MAX_PAGE_SIZE),
            "$select": "internetMessageId,conversationId,subject,from,bodyPreview,body,receivedDateTime,internetMessageHeaders",
            "$orderby": "receivedDateTime asc",
        });

        let mut filters = Vec::new();

        if let Some(since) = since {
            filters.push(format!("receivedDateTime ge {}", iso8601(since)));
        }

        if let Some(before) = before {
            filters.push(format!("receivedDateTime lt {}", iso8601(before)));
        }

        if !filters.is_empty() {
            query["$filter"] = json!(filters.join(" and "));
        }

        let skip: HashSet<&str> = skip.iter().map(String::as_str).collect();
        let mut inbound = Vec::new();
        let mut url = INBOX.to_owned();
        let mut query = Some(query);

        let more_pages = loop {
            let mut request = client::get(&url).token(&access_token);

            // The next link already carries its query, and sending any query would replace it.
            if let Some(query) = query.take() {
                request = request.query(query);
            }

            let response = request.await?;

            if !response.successful() {
                return Err(MailError::from_response("Outlook mailbox read failed.", &response));
            }

            let payload = response.json::<Value>().unwrap_or(Value::Null);

            for message in payload
                .get("value")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|message| message.is_object())
            {
                let message = to_inbound(message);

                if !skip.contains(message.resume_id()) {
                    inbound.push(message);
                }
            }

            let next = payload
                .get("@odata.nextLink")
                .and_then(Value::as_str)
                .filter(|next| !next.is_empty())
                .map(str::to_owned);

            match next {
                Some(next) if inbound.len() < limit => url = next,
                other => break other.is_some(),
            }
        };

        let has_more = more_pages || inbound.len() > limit;

        inbound.truncate(limit);

        Ok(MailboxBatch::new(inbound, has_more))
    }
}

fn to_inbound(message: &Value) -> InboundMessage {
    let mut headers = std::collections::HashMap::new();

    for header in message
        .get("internetMessageHeaders")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|header| header.is_object())
    {
        let name = text(header, "name").to_ascii_lowercase();

        if !name.is_empty() {
            headers.insert(name, text(header, "value"));
        }
    }

    let references = headers
        .get("references")
        .map(|references| {
            references
                .split(|character: char| character.is_ascii_whitespace() || character == '\u{0B}')
                .filter(|piece| !piece.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let in_reply_to = headers
        .get("in-reply-to")
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    let body = message
        .pointer("/body/content")
        .and_then(Value::as_str)
        .filter(|body| !body.is_empty())
        .map(str::to_owned);

    let preview = message
        .get("bodyPreview")
        .filter(|preview| !preview.is_null())
        .map(|_| text(message, "bodyPreview"));

    let message_id = match text(message, "internetMessageId") {
        id if !id.is_empty() => id,
        _ => text(message, "id"),
    };

    InboundMessage {
        message_id,
        in_reply_to,
        references,
        from_email: message
            .pointer("/from/emailAddress/address")
            .and_then(Value::as_str)
            .map(str::to_lowercase),
        subject: text(message, "subject"),
        text: body.or(preview),
        received_at: message
            .get("receivedDateTime")
            .and_then(Value::as_str)
            .and_then(|received| received.parse::<Timestamp>().ok()),
        mailbox_id: None,
    }
}

fn text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}
