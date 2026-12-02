//! The mail layer: building campaign messages, sending them through a connection's provider,
//! reading replies and bounces back, and deciding what a failure means.

mod body;
mod data;
mod error;
mod failure;
mod gmail;
mod gmail_reader;
mod html;
mod imap;
mod inbound;
mod mailbox;
mod mailer;
mod message;
mod outlook;
mod outlook_reader;
mod placeholder;
mod quota;
mod reader;
mod scheduler;
mod send;
mod smtp;
mod tls;
mod verify;
mod window;

pub use body::build_body;
pub use data::{EmailThread, InboundMessage, MailboxBatch, SendResult};
pub use error::{GoogleError, MailError, MailErrorKind};
pub use failure::{SendFailureClassifier, SendFailureType};
pub use gmail::{GmailApi, GmailCampaignMailer, GmailMessage, GmailPage, GmailSent, GoogleGmailApi};
pub use gmail_reader::GmailMailboxReader;
pub use imap::ImapMailboxReader;
pub use inbound::{InboundProcessor, ProcessInboundMessage};
pub use mailbox::{MESSAGES_PER_RUN, check_mailbox};
pub use mailer::{CampaignMailer, CampaignMailerResolver, OutgoingMail};
pub use message::{CampaignMessage, build_message, message_id_for, plain_text};
pub use outlook::OutlookCampaignMailer;
pub use outlook_reader::OutlookMailboxReader;
pub use placeholder::PlaceholderRenderer;
pub use quota::{is_rate_limited, next_utc_midnight, refresh_sending_window, release_send, reserve_send, spaced_until};
pub use reader::{MailboxReader, MailboxReaderResolver};
pub use scheduler::CampaignStepScheduler;
pub use send::{DEFERRED_FOR_CONNECTION, send_email};
pub use smtp::{NativeSmtpSender, NativeSmtpVerifier, SmtpCampaignMailer, SmtpSender, SmtpVerifier};
pub use verify::verify_connection;
pub use window::SendingWindow;
