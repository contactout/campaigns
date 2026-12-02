use async_trait::async_trait;
use base64::Engine;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE_NO_PAD};
use futures::future::BoxFuture;
use laravel::container::singleton;
use laravel::http::client::{self, Response};
use laravel::time::Timestamp;
use regex::Regex;
use serde_json::{Value, json};
use std::str::FromStr;
use std::sync::LazyLock;

use super::mailer::{CampaignMailer, OutgoingMail};
use super::{GoogleError, MailError, MailErrorKind, SendResult, build_message};
use crate::models::{MailerConnection, MailerType};
use crate::services::oauth::OAuthTokenManager;

const API: &str = "https://gmail.googleapis.com/gmail/v1/users/me";

/// Gmail data arrives base64url encoded, with or without padding.
const BODY_DECODER: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

static ANGLE_ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([^>]+)>").expect("valid address pattern"));

/// What Gmail answers once it has accepted a message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GmailSent {
    pub id: String,
    pub thread_id: String,
}

/// One page of message ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GmailPage {
    pub ids: Vec<String>,
    pub next_page_token: Option<String>,
}

/// A Gmail message reduced to what reply and bounce processing reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GmailMessage {
    pub message_id: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub from_email: Option<String>,
    pub subject: String,
    pub text: Option<String>,
    pub received_at: Option<Timestamp>,
}

/// The slice of the Gmail API the application uses.
#[async_trait]
pub trait GmailApi: Send + Sync {
    /// Send a raw base64url RFC 2822 message, optionally into an existing conversation.
    async fn send_raw(&self, access_token: &str, raw: &str, thread_id: Option<&str>) -> Result<GmailSent, MailError>;

    /// The address of the mailbox the token belongs to.
    async fn get_profile_email(&self, access_token: &str) -> Result<String, MailError>;

    /// Ids of the messages matching a Gmail search query.
    async fn list_message_ids(
        &self,
        access_token: &str,
        query: &str,
        page_token: Option<&str>,
        max_results: u32,
    ) -> Result<GmailPage, MailError>;

    /// A message, or `None` once it no longer exists.
    async fn get_message(&self, access_token: &str, message_id: &str) -> Result<Option<GmailMessage>, MailError>;
}

/// Sends campaign emails through the Gmail API.
#[derive(Clone, Copy, Debug, Default)]
pub struct GmailCampaignMailer;

#[async_trait]
impl CampaignMailer for GmailCampaignMailer {
    async fn send(&self, connection: &MailerConnection, mail: &OutgoingMail<'_>) -> Result<SendResult, MailError> {
        if connection.mailer_type != MailerType::Gmail {
            return Err(MailError::runtime("GmailCampaignMailer requires a Gmail connection."));
        }

        let access_token = OAuthTokenManager.access_token(connection).await?;

        let message = build_message(
            connection,
            mail.to,
            mail.subject,
            mail.html,
            mail.headers,
            mail.thread,
            mail.to_name,
        )?;

        let raw = URL_SAFE_NO_PAD.encode(message.formatted());
        let thread_id = mail
            .thread
            .and_then(|thread| thread.thread_id.as_deref())
            .filter(|id| !id.is_empty());

        let sent = laravel::resolve::<dyn GmailApi>()
            .await?
            .send_raw(&access_token, &raw, thread_id)
            .await
            .map_err(|error| match error.kind {
                MailErrorKind::Runtime => error,
                _ => MailError::runtime("Gmail authentication or send failed.").with_previous(error),
            })?;

        Ok(SendResult {
            message_id: Some(message.message_id).filter(|id| !id.is_empty()),
            thread_id: Some(sent.thread_id).filter(|id| !id.is_empty()),
            reply_to_id: None,
        })
    }
}

/// The Gmail REST API.
#[derive(Clone, Copy, Debug, Default)]
pub struct GoogleGmailApi;

#[async_trait]
impl GmailApi for GoogleGmailApi {
    async fn send_raw(&self, access_token: &str, raw: &str, thread_id: Option<&str>) -> Result<GmailSent, MailError> {
        let mut body = json!({ "raw": raw });

        if let Some(thread_id) = thread_id.filter(|id| !id.is_empty()) {
            body["threadId"] = json!(thread_id);
        }

        let payload = call(
            client::post(format!("{API}/messages/send"))
                .token(access_token)
                .json(body),
            "Gmail send failed",
        )
        .await?;

        Ok(GmailSent {
            id: text_of(&payload, "id"),
            thread_id: text_of(&payload, "threadId"),
        })
    }

    async fn get_profile_email(&self, access_token: &str) -> Result<String, MailError> {
        let payload = call(
            client::get(format!("{API}/profile")).token(access_token),
            "Gmail profile request failed",
        )
        .await?;

        let email = text_of(&payload, "emailAddress");

        if email.is_empty() {
            return Err(MailError::runtime("Gmail profile did not include an email address."));
        }

        Ok(email)
    }

    async fn list_message_ids(
        &self,
        access_token: &str,
        query: &str,
        page_token: Option<&str>,
        max_results: u32,
    ) -> Result<GmailPage, MailError> {
        let mut params = json!({ "q": query, "maxResults": max_results });

        if let Some(page_token) = page_token.filter(|token| !token.is_empty()) {
            params["pageToken"] = json!(page_token);
        }

        let payload = call(
            client::get(format!("{API}/messages")).token(access_token).query(params),
            "Gmail message list failed",
        )
        .await?;

        let ids = payload
            .get("messages")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|message| text_of(message, "id"))
            .filter(|id| !id.is_empty())
            .collect();

        Ok(GmailPage {
            ids,
            next_page_token: Some(text_of(&payload, "nextPageToken")).filter(|token| !token.is_empty()),
        })
    }

    async fn get_message(&self, access_token: &str, message_id: &str) -> Result<Option<GmailMessage>, MailError> {
        let response = client::get(format!("{API}/messages/{message_id}"))
            .token(access_token)
            .query([("format", "full")])
            .await
            .map_err(|error| wrap("Gmail message fetch failed", error.into()))?;

        if response.status() == 404 {
            return Ok(None);
        }

        let message = checked(response, "Gmail message fetch failed")?;

        let mut headers = std::collections::HashMap::new();

        for header in message
            .pointer("/payload/headers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            headers.insert(text_of(header, "name").to_ascii_lowercase(), text_of(header, "value"));
        }

        let references = headers
            .get("references")
            .map(|references| split_ascii_whitespace(references))
            .unwrap_or_default();

        let in_reply_to = headers
            .get("in-reply-to")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        let walker = Walker {
            access_token,
            message_id,
        };

        let text = match message.get("payload").filter(|payload| payload.is_object()) {
            Some(payload) => {
                let text = walker.part_text(payload).await?;

                Some(text.trim().to_owned()).filter(|text| !text.is_empty())
            }
            None => None,
        };

        let received_at = text_of(&message, "internalDate")
            .parse::<i64>()
            .ok()
            .filter(|_| {
                text_of(&message, "internalDate")
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
            })
            .and_then(|millis| Timestamp::from_millisecond(millis).ok());

        Ok(Some(GmailMessage {
            message_id: headers
                .get("message-id")
                .cloned()
                .unwrap_or_else(|| message_id.to_owned()),
            in_reply_to,
            references,
            from_email: extract_email(headers.get("from").map(String::as_str)),
            subject: headers.get("subject").cloned().unwrap_or_default(),
            text: text.or_else(|| {
                message
                    .get("snippet")
                    .filter(|snippet| !snippet.is_null())
                    .map(|_| text_of(&message, "snippet"))
            }),
            received_at,
        }))
    }
}

/// A field as text; missing and null fields are empty.
fn text_of(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// PHP's `preg_split('/\s+/')` on ASCII whitespace, without the empty pieces.
fn split_ascii_whitespace(text: &str) -> Vec<String> {
    text.split(|character: char| character.is_ascii_whitespace() || character == '\u{0B}')
        .filter(|piece| !piece.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The address in a `From` header, lowercased.
fn extract_email(from: Option<&str>) -> Option<String> {
    let from = from.filter(|from| !from.is_empty())?;

    if let Some(captures) = ANGLE_ADDRESS.captures(from) {
        return Some(captures[1].to_lowercase());
    }

    lettre::Address::from_str(from).ok().map(|_| from.to_lowercase())
}

/// Send a request and read its JSON answer, turning a failure into the error the classifier reads:
/// a runtime error that carries the Gmail failure it wraps.
async fn call(request: client::PendingRequest, prefix: &str) -> Result<Value, MailError> {
    let response = request.await.map_err(|error| wrap(prefix, error.into()))?;

    checked(response, prefix)
}

fn checked(response: Response, prefix: &str) -> Result<Value, MailError> {
    if response.successful() {
        return Ok(response.json::<Value>().unwrap_or(Value::Null));
    }

    Err(wrap(prefix, google_failure(&response)))
}

fn wrap(prefix: &str, inner: MailError) -> MailError {
    MailError::runtime(format!("{prefix}: {}", inner.message)).with_previous(inner)
}

/// The failure of a Gmail API call: its message is the response body, as in Google's client.
fn google_failure(response: &Response) -> MailError {
    let body = response.text().to_string();

    let errors = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|payload| payload.pointer("/error/errors").cloned())
        .and_then(|errors| errors.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|error| GoogleError {
            reason: error.get("reason").and_then(Value::as_str).map(str::to_owned),
            message: error.get("message").and_then(Value::as_str).map(str::to_owned),
        })
        .collect();

    MailError::google(body, response.status().as_u16(), errors)
}

/// Reads the readable text out of a message's parts, fetching attachments Gmail stored apart.
struct Walker<'a> {
    access_token: &'a str,
    message_id: &'a str,
}

impl Walker<'_> {
    fn part_text<'a>(&'a self, part: &'a Value) -> BoxFuture<'a, Result<String, MailError>> {
        Box::pin(async move {
            let mime_type = text_of(part, "mimeType").to_lowercase();
            let mut children: Vec<&Value> = part
                .get("parts")
                .and_then(Value::as_array)
                .map(|parts| parts.iter().collect())
                .unwrap_or_default();

            if mime_type.starts_with("multipart/") {
                if mime_type == "multipart/alternative" {
                    let plain: Vec<&Value> = children
                        .iter()
                        .copied()
                        .filter(|child| text_of(child, "mimeType").to_lowercase() == "text/plain")
                        .collect();

                    if !plain.is_empty() {
                        children = plain;
                    }
                }

                let mut texts = Vec::with_capacity(children.len());

                for child in children {
                    texts.push(self.part_text(child).await?);
                }

                return Ok(join_text(texts));
            }

            let filename = text_of(part, "filename");

            if mime_type == "message/rfc822" || mime_type == "text/rfc822-headers" {
                let body = if mime_type == "text/rfc822-headers" {
                    self.readable_text(part.get("body"), &filename).await?
                } else {
                    extract_text(part.get("body"))
                };

                let mut texts = vec![format!("Content-Type: {mime_type}"), body.unwrap_or_default()];

                for child in children {
                    for header in child.get("headers").and_then(Value::as_array).into_iter().flatten() {
                        texts.push(format!("{}: {}", text_of(header, "name"), text_of(header, "value")));
                    }

                    texts.push(self.part_text(child).await?);
                }

                return Ok(join_text(texts));
            }

            let readable = mime_type.starts_with("text/") || mime_type == "message/delivery-status";

            if !readable || !filename.is_empty() {
                return Ok(String::new());
            }

            Ok(self
                .readable_text(part.get("body"), &filename)
                .await?
                .unwrap_or_default())
        })
    }

    /// A body's text, fetching it first when Gmail stored it as an attachment. A file attached with
    /// a name is the sender's file, not message text, and is never fetched.
    async fn readable_text(&self, body: Option<&Value>, filename: &str) -> Result<Option<String>, MailError> {
        let attachment_id = body.map(|body| text_of(body, "attachmentId")).unwrap_or_default();
        let has_data = body.is_some_and(|body| !text_of(body, "data").is_empty());

        if !has_data && !attachment_id.is_empty() && filename.is_empty() {
            let fetched = self.attachment(&attachment_id).await?;

            return Ok(extract_text(fetched.as_ref()));
        }

        Ok(extract_text(body))
    }

    async fn attachment(&self, attachment_id: &str) -> Result<Option<Value>, MailError> {
        let response = client::get(format!(
            "{API}/messages/{}/attachments/{attachment_id}",
            self.message_id
        ))
        .token(self.access_token)
        .await
        .map_err(|error| wrap("Gmail attachment fetch failed", error.into()))?;

        if response.status() == 404 {
            return Ok(None);
        }

        checked(response, "Gmail attachment fetch failed").map(Some)
    }
}

fn join_text(texts: Vec<String>) -> String {
    texts
        .into_iter()
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The decoded text of a message part body, if it has any.
fn extract_text(body: Option<&Value>) -> Option<String> {
    let data = text_of(body?, "data");

    if data.is_empty() {
        return None;
    }

    let decoded = BODY_DECODER.decode(data.as_bytes()).ok()?;

    Some(String::from_utf8_lossy(&decoded).into_owned())
}

#[singleton(as = dyn GmailApi)]
async fn gmail_api() -> laravel::Result<GoogleGmailApi> {
    Ok(GoogleGmailApi)
}
