#![allow(dead_code)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::models::MailerConnection;
use app::services::mail::{InboundMessage, InboundProcessor, MailError, MailboxBatch, MailboxReader};
use async_trait::async_trait;
use laravel::time::Timestamp;

/// One read a reader was asked for.
#[derive(Clone, Debug)]
pub struct Fetch {
    pub connection_id: i64,
    pub since: Option<Timestamp>,
    pub limit: usize,
    pub before: Option<Timestamp>,
    pub skip: Vec<String>,
}

/// Answers every read with the same messages and keeps what it was asked.
#[derive(Default)]
pub struct FakeMailboxReader {
    pub messages: Vec<InboundMessage>,
    pub has_more: bool,
    pub fetched: Mutex<Vec<Fetch>>,
}

impl FakeMailboxReader {
    pub fn new(messages: Vec<InboundMessage>, has_more: bool) -> Self {
        Self {
            messages,
            has_more,
            fetched: Mutex::default(),
        }
    }
}

#[async_trait]
impl MailboxReader for FakeMailboxReader {
    async fn fetch(
        &self,
        connection: &MailerConnection,
        since: Option<Timestamp>,
        limit: usize,
        before: Option<Timestamp>,
        skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        self.fetched.lock().unwrap().push(Fetch {
            connection_id: connection.id,
            since,
            limit,
            before,
            skip: skip.to_vec(),
        });

        Ok(MailboxBatch::new(self.messages.clone(), self.has_more))
    }
}

/// A mailbox that applies the reader's window and limit to the messages it holds, the way a provider
/// would, so a test can show a cursor draining every message across several polls.
pub struct SimulatedMailbox {
    pub mailbox: Vec<InboundMessage>,
}

#[async_trait]
impl MailboxReader for SimulatedMailbox {
    async fn fetch(
        &self,
        _connection: &MailerConnection,
        since: Option<Timestamp>,
        limit: usize,
        before: Option<Timestamp>,
        skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        let mut window: Vec<InboundMessage> = self
            .mailbox
            .iter()
            .filter(|message| {
                message.received_at.is_some_and(|received| {
                    !skip.iter().any(|id| id == message.resume_id())
                        && since.is_none_or(|since| received >= since)
                        && before.is_none_or(|before| received < before)
                })
            })
            .cloned()
            .collect();

        // A stable sort keeps ties in mailbox order.
        window.sort_by_key(|message| message.received_at);

        if window.len() <= limit {
            return Ok(MailboxBatch::new(window, false));
        }

        window.truncate(limit);

        Ok(MailboxBatch::new(window, true))
    }
}

/// A reader that cannot read the mailbox.
pub struct BrokenMailbox(pub &'static str);

#[async_trait]
impl MailboxReader for BrokenMailbox {
    async fn fetch(
        &self,
        _connection: &MailerConnection,
        _since: Option<Timestamp>,
        _limit: usize,
        _before: Option<Timestamp>,
        _skip: &[String],
    ) -> Result<MailboxBatch, MailError> {
        Err(MailError::runtime(self.0))
    }
}

/// Remembers the ids of the messages it is given.
#[derive(Default)]
pub struct RecordingProcessor {
    pub handled: Mutex<Vec<String>>,
}

impl RecordingProcessor {
    pub fn count(&self) -> usize {
        self.handled.lock().unwrap().len()
    }

    pub fn ids(&self) -> Vec<String> {
        self.handled.lock().unwrap().clone()
    }
}

#[async_trait]
impl InboundProcessor for RecordingProcessor {
    async fn handle(&self, _connection: &MailerConnection, message: &InboundMessage) -> laravel::Result<()> {
        self.handled.lock().unwrap().push(message.message_id.clone());

        Ok(())
    }
}

/// Fails on its nth message, as a worker timeout would.
pub struct FailingProcessor {
    pub fail_on: usize,
    calls: AtomicUsize,
}

impl FailingProcessor {
    pub fn on(fail_on: usize) -> Self {
        Self {
            fail_on,
            calls: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl InboundProcessor for FailingProcessor {
    async fn handle(&self, _connection: &MailerConnection, _message: &InboundMessage) -> laravel::Result<()> {
        if self.calls.fetch_add(1, Ordering::SeqCst) + 1 == self.fail_on {
            return Err(laravel::Error::msg("Worker timed out."));
        }

        Ok(())
    }
}
