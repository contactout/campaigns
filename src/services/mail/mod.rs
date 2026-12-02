//! The mail layer: building campaign messages, sending them through a connection's provider,
//! reading replies and bounces back, and deciding what a failure means.

mod body;
mod data;
mod error;
mod failure;
mod gmail;
mod html;
mod mailer;
mod message;
mod outlook;
mod placeholder;
mod scheduler;
mod smtp;
mod verify;
mod window;

pub use body::build_body;
pub use data::{EmailThread, InboundMessage, MailboxBatch, SendResult};
pub use error::{GoogleError, MailError, MailErrorKind};
pub use failure::{SendFailureClassifier, SendFailureType};
pub use gmail::{GmailApi, GmailCampaignMailer, GmailMessage, GmailPage, GmailSent, GoogleGmailApi};
pub use mailer::{CampaignMailer, CampaignMailerResolver, OutgoingMail};
pub use message::{CampaignMessage, build_message, message_id_for, plain_text};
pub use outlook::OutlookCampaignMailer;
pub use placeholder::PlaceholderRenderer;
pub use scheduler::CampaignStepScheduler;
pub use smtp::{NativeSmtpSender, NativeSmtpVerifier, SmtpCampaignMailer, SmtpSender, SmtpVerifier};
pub use verify::verify_connection;
pub use window::SendingWindow;
