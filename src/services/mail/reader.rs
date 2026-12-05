use async_trait::async_trait;
use laravel::container::singleton;
use laravel::time::Timestamp;

use super::gmail_reader::GmailMailboxReader;
use super::imap::ImapMailboxReader;
use super::outlook_reader::OutlookMailboxReader;
use super::{MailError, MailboxBatch};
use crate::models::{MailerConnection, MailerType};

/// Reads incoming mail from a connection's mailbox.
#[async_trait]
pub trait MailboxReader: Send + Sync {
    /// Read one bounded batch of messages, oldest first.
    ///
    /// With `since` the window is everything received at or after it, otherwise it is the
    /// unread mail. `before` closes the window, `limit` caps the batch, and `skip` names messages
    /// a resumed read has already handled. A mailbox that cannot be read is an error, never an empty
    /// batch, so a failed read is never mistaken for a quiet inbox.
    async fn fetch(
        &self,
        connection: &MailerConnection,
        since: Option<Timestamp>,
        limit: usize,
        before: Option<Timestamp>,
        skip: &[String],
    ) -> Result<MailboxBatch, MailError>;
}

/// Reads through whichever reader the connection's type calls for.
#[derive(Clone, Copy, Debug, Default)]
pub struct MailboxReaderResolver;

#[async_trait]
impl MailboxReader for MailboxReaderResolver {
    async fn fetch(
        &self,
        connection: &MailerConnection,
        since: Option<Timestamp>,
        limit: usize,
        before: Option<Timestamp>,
        skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        match connection.mailer_type {
            MailerType::Gmail => GmailMailboxReader.fetch(connection, since, limit, before, skip).await,
            MailerType::Outlook => OutlookMailboxReader.fetch(connection, since, limit, before, skip).await,
            MailerType::Smtp => ImapMailboxReader.fetch(connection, since, limit, before, skip).await,
        }
    }
}

#[singleton(as = dyn MailboxReader)]
async fn mailbox_reader() -> laravel::Result<MailboxReaderResolver> {
    Ok(MailboxReaderResolver)
}

/// Whether the connection has any OAuth credentials to read with.
pub(super) fn has_credentials(connection: &MailerConnection) -> bool {
    ["access_token", "refresh_token"].into_iter().any(|key| {
        connection
            .setting(key)
            .is_some_and(|value| !value.is_empty() && value != "0")
    })
}
