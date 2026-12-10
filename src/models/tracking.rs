use laravel::db::Condition;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{CampaignEmail, Recipient};

#[model]
pub struct EmailOpen {
    pub id: i64,
    pub campaign_email_id: i64,
    pub recipient_id: i64,
    pub opened_at: Timestamp,
    pub user_agent: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model(route_key = "hash")]
pub struct TrackedLink {
    pub id: i64,
    pub campaign_email_id: i64,
    pub url: String,
    pub hash: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub campaign_email: BelongsTo<CampaignEmail>,
}

#[model]
pub struct LinkClick {
    pub id: i64,
    pub tracked_link_id: i64,
    pub campaign_email_id: i64,
    pub recipient_id: i64,
    pub clicked_at: Timestamp,
    pub user_agent: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct Unsubscribe {
    pub id: i64,
    pub team_id: i64,
    pub campaign_id: Option<i64>,
    pub recipient_id: Option<i64>,
    pub email: String,
    pub reason: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub recipient: BelongsTo<Option<Recipient>>,
}

impl Unsubscribe {
    pub fn for_team(team_id: i64) -> Condition {
        Unsubscribe::team_id.eq(team_id)
    }
}
