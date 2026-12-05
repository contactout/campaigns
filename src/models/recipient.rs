use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{Campaign, Contact};

#[model]
pub struct Recipient {
    pub id: i64,
    pub campaign_id: i64,
    pub contact_id: i64,
    pub timezone: Option<String>,
    #[default]
    pub status: RecipientStatus,
    pub source: Option<String>,
    pub placeholders: Option<Value>,
    #[default]
    pub sequence: i64,
    pub next_scheduled_at: Option<Timestamp>,
    pub last_responded_at: Option<Timestamp>,
    pub last_delivered_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub campaign: BelongsTo<Campaign>,
    #[belongs_to]
    pub contact: BelongsTo<Contact>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum RecipientStatus {
    #[default]
    Active,
    Pending,
    Bounced,
    Completed,
    Error,
    Paused,
    Replied,
    Unsubscribed,
    Archived,
}

impl RecipientStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Pending => "Pending",
            Self::Bounced => "Bounced",
            Self::Completed => "Completed",
            Self::Error => "Error",
            Self::Paused => "Paused",
            Self::Replied => "Replied",
            Self::Unsubscribed => "Unsubscribed",
            Self::Archived => "Archived",
        }
    }
}
