//! The mail layer: building campaign messages, sending them through a connection's provider,
//! reading replies and bounces back, and deciding what a failure means.

mod body;
mod data;
mod error;
mod failure;
mod html;
mod message;
mod placeholder;
mod scheduler;
mod window;

pub use body::build_body;
pub use data::{EmailThread, InboundMessage, MailboxBatch, SendResult};
pub use error::{GoogleError, MailError, MailErrorKind};
pub use failure::{SendFailureClassifier, SendFailureType};
pub use message::{CampaignMessage, build_message, message_id_for, plain_text};
pub use placeholder::PlaceholderRenderer;
pub use scheduler::CampaignStepScheduler;
pub use window::SendingWindow;
