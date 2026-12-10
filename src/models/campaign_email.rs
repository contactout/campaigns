use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{Campaign, CampaignStep, MailerConnection, Recipient};

#[model(route_key = "tracker")]
pub struct CampaignEmail {
    pub id: i64,
    pub campaign_id: i64,
    pub campaign_step_id: i64,
    pub recipient_id: i64,
    pub mailer_connection_id: Option<i64>,
    #[default]
    pub thread_id: String,
    #[default]
    pub message_id: String,
    #[default]
    pub reply_to_id: String,
    pub tracker: String,
    #[default]
    pub status: EmailStatus,
    pub data: Option<Value>,
    #[default]
    pub reply_count: i64,
    pub scheduled_at: Option<Timestamp>,
    pub dispatched_at: Option<Timestamp>,
    pub delivered_at: Option<Timestamp>,
    pub opened_at: Option<Timestamp>,
    pub replied_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub campaign: BelongsTo<Campaign>,
    #[belongs_to(foreign_key = "campaign_step_id")]
    pub step: BelongsTo<CampaignStep>,
    #[belongs_to]
    pub recipient: BelongsTo<Recipient>,
    #[belongs_to]
    pub mailer_connection: BelongsTo<Option<MailerConnection>>,
}

impl CampaignEmail {
    pub fn new_tracker() -> String {
        laravel::str::random(32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum EmailStatus {
    #[default]
    Pending,
    Scheduled,
    Sent,
    Delivered,
    Opened,
    Replied,
    Bounced,
    Failed,
}

impl EmailStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Scheduled => "Scheduled",
            Self::Sent => "Sent",
            Self::Delivered => "Delivered",
            Self::Opened => "Opened",
            Self::Replied => "Replied",
            Self::Bounced => "Bounced",
            Self::Failed => "Failed",
        }
    }
}
