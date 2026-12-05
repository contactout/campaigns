use std::collections::HashSet;

use async_trait::async_trait;
use laravel::time::Timestamp;

use super::gmail::GmailApi;
use super::reader::{MailboxReader, has_credentials};
use super::{InboundMessage, MailError, MailboxBatch};
use crate::models::{MailerConnection, MailerType};
use crate::services::oauth::OAuthTokenManager;

/// How many ids to ask Gmail for per page of the listing.
const PAGE_SIZE: u32 = 500;

/// Reads a Gmail connection's mail through the Gmail API.
#[derive(Clone, Copy, Debug, Default)]
pub struct GmailMailboxReader;

#[async_trait]
impl MailboxReader for GmailMailboxReader {
    async fn fetch(
        &self,
        connection: &MailerConnection,
        since: Option<Timestamp>,
        limit: usize,
        before: Option<Timestamp>,
        skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        if connection.mailer_type != MailerType::Gmail || !has_credentials(connection) {
            return Ok(MailboxBatch::empty());
        }

        let access_token = OAuthTokenManager.access_token(connection).await?;
        let gmail = laravel::resolve::<dyn GmailApi>().await?;

        // Gmail searches whole seconds, so the window is widened to them and trimmed again below.
        let mut query = match since {
            Some(since) => format!("after:{}", since.as_second() - 1),
            None => "is:unread".to_owned(),
        };

        query.push_str(" -from:me");

        if let Some(before) = before {
            let rounded_up = i64::from(before.subsec_nanosecond() >= 1000);

            query.push_str(&format!(" before:{}", before.as_second() + rounded_up));
        }

        let mut ids = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let page = gmail
                .list_message_ids(&access_token, &query, page_token.as_deref(), PAGE_SIZE)
                .await?;

            ids.extend(page.ids);
            page_token = page.next_page_token;

            if page_token.is_none() {
                break;
            }
        }

        let skip: HashSet<&str> = skip.iter().map(String::as_str).collect();
        let mut inbound = Vec::new();
        let mut has_more = false;

        // Gmail lists the newest first; the oldest are read first so a resumed read can pick up
        // where this one stopped.
        for id in ids.iter().rev() {
            if skip.contains(id.as_str()) {
                continue;
            }

            if inbound.len() >= limit {
                has_more = true;

                break;
            }

            let Some(message) = gmail.get_message(&access_token, id).await? else {
                continue;
            };

            if !in_window(message.received_at, since, before) {
                continue;
            }

            inbound.push(InboundMessage {
                message_id: message.message_id,
                in_reply_to: message.in_reply_to,
                references: message.references,
                from_email: message.from_email,
                subject: message.subject,
                text: message.text,
                received_at: message.received_at,
                mailbox_id: Some(id.clone()),
            });
        }

        Ok(MailboxBatch::new(inbound, has_more))
    }
}

fn in_window(received_at: Option<Timestamp>, since: Option<Timestamp>, before: Option<Timestamp>) -> bool {
    let Some(received_at) = received_at else {
        return true;
    };

    since.is_none_or(|since| received_at >= since) && before.is_none_or(|before| received_at < before)
}
