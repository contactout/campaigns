use laravel::time::Timestamp;

/// Provider details needed to send an email as a reply in an existing thread.
///
/// Built from the previous sent email for a recipient when the step has `is_threaded` on. SMTP and
/// Gmail use `message_id` for the `In-Reply-To`/`References` headers, Gmail and Outlook use
/// `thread_id` to attach to a provider conversation, and Outlook uses `reply_to_id` to create the
/// reply on the original message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmailThread {
    pub message_id: Option<String>,
    pub thread_id: Option<String>,
    pub reply_to_id: Option<String>,
}

impl EmailThread {
    /// Whether any provider detail is available to thread with. With nothing to reply to, the
    /// email starts a new conversation.
    pub fn is_threaded(&self) -> bool {
        [&self.message_id, &self.thread_id, &self.reply_to_id]
            .into_iter()
            .any(|detail| detail.as_deref().is_some_and(|detail| !detail.trim().is_empty()))
    }
}

/// The outcome of a successful campaign send.
///
/// Providers that expose a Message-ID and/or conversation thread id populate these fields so later
/// steps can reply in the same conversation. SMTP returns the Message-ID it generated and no thread
/// id, because it has no provider thread to attach to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SendResult {
    pub message_id: Option<String>,
    pub thread_id: Option<String>,
    pub reply_to_id: Option<String>,
}

/// A normalized inbound email message read from a mailer connection's mailbox, so reply and bounce
/// processing never depends on the underlying mailbox implementation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InboundMessage {
    pub message_id: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub from_email: Option<String>,
    pub subject: String,
    pub text: Option<String>,
    /// When the mailbox received it, if the provider says.
    pub received_at: Option<Timestamp>,
    /// The provider's id for the message, used to skip it when a read resumes.
    pub mailbox_id: Option<String>,
}

impl InboundMessage {
    /// The id a resumed read uses to recognise this message.
    pub fn resume_id(&self) -> &str {
        self.mailbox_id.as_deref().unwrap_or(&self.message_id)
    }
}

/// One bounded read of a mailbox: the oldest unread messages in the window.
///
/// When `has_more` is set the window held more messages than were returned, so the caller must
/// resume after the newest returned message instead of skipping to the end of the window.
#[derive(Clone, Debug, Default)]
pub struct MailboxBatch {
    /// Oldest first.
    pub messages: Vec<InboundMessage>,
    pub has_more: bool,
}

impl MailboxBatch {
    pub fn new(messages: Vec<InboundMessage>, has_more: bool) -> Self {
        Self { messages, has_more }
    }

    pub fn empty() -> Self {
        Self::default()
    }
}
