use laravel::db::Condition;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;
use laravel::time::civil::Time;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{CampaignEmail, MailerConnection, Recipient, Team, User};

#[model]
pub struct Campaign {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    #[default]
    pub status: CampaignStatus,
    #[default]
    pub timezone: String,
    pub mailer_connection_id: Option<i64>,
    pub settings: Option<Value>,
    pub started_at: Option<Timestamp>,
    pub interrupted_reason: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub mailer_connection: BelongsTo<Option<MailerConnection>>,
    #[has_many]
    pub steps: HasMany<CampaignStep>,
    #[has_many]
    pub recipients: HasMany<Recipient>,
    #[has_many]
    pub emails: HasMany<CampaignEmail>,
}

impl Campaign {
    pub fn for_team(team_id: i64) -> Condition {
        Campaign::team_id.eq(team_id)
    }

    pub fn is_active() -> Condition {
        Campaign::status.eq(CampaignStatus::Active)
    }

    pub fn campaign_settings(&self) -> CampaignSettings {
        CampaignSettings::from_value(self.settings.as_ref())
    }

    pub async fn ordered_steps(&self) -> laravel::Result<Vec<CampaignStep>> {
        CampaignStep::query()
            .filter(CampaignStep::campaign_id.eq(self.id))
            .order_by(CampaignStep::sequence)
            .order_by(CampaignStep::id)
            .get()
            .await
    }

    pub async fn can_be_started(&self) -> laravel::Result<bool> {
        if !matches!(self.status, CampaignStatus::Draft | CampaignStatus::Stopped) {
            return Ok(false);
        }

        CampaignStep::query()
            .filter(CampaignStep::campaign_id.eq(self.id))
            .exists()
            .await
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum CampaignStatus {
    #[default]
    Draft,
    Active,
    Stopped,
    Completed,
    Archived,
}

impl CampaignStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Active => "Active",
            Self::Stopped => "Stopped",
            Self::Completed => "Completed",
            Self::Archived => "Archived",
        }
    }
}

#[model]
pub struct CampaignStep {
    pub id: i64,
    pub campaign_id: i64,
    #[default]
    pub sequence: i64,
    #[default]
    pub subject: String,
    pub body: String,
    pub day: Option<i64>,
    #[serde(serialize_with = "serialize_time")]
    pub time: Option<Time>,
    #[default]
    pub is_threaded: bool,
    pub setting: Option<Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub campaign: BelongsTo<Campaign>,
}

/// A campaign's sending window, read from its `settings` JSON the way the PHP application did:
/// unknown or invalid values fall back to every day and every hour...
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CampaignSettings {
    pub sending_days: Vec<u8>,
    pub sending_hour_from: u8,
    pub sending_hour_to: u8,
    pub open_tracking: bool,
    pub link_tracking: bool,
}

impl Default for CampaignSettings {
    fn default() -> Self {
        Self {
            sending_days: Self::ALL_DAYS.to_vec(),
            sending_hour_from: 0,
            sending_hour_to: 0,
            open_tracking: true,
            link_tracking: true,
        }
    }
}

impl CampaignSettings {
    pub const ALL_DAYS: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];

    pub fn from_value(settings: Option<&Value>) -> Self {
        let empty = serde_json::Map::new();
        let settings = settings.and_then(Value::as_object).unwrap_or(&empty);

        let mut days: Vec<u8> = match settings.get("sending_days").and_then(Value::as_array) {
            Some(days) => days
                .iter()
                .filter_map(int)
                .filter(|day| (1..=7).contains(day))
                .map(|day| day as u8)
                .collect(),
            None => Self::ALL_DAYS.to_vec(),
        };
        let mut seen = Vec::new();
        days.retain(|day| {
            let first = !seen.contains(day);
            seen.push(*day);
            first
        });

        let mut from = hour(settings.get("sending_hour_from"));
        let mut to = hour(settings.get("sending_hour_to"));

        if !Self::is_valid_hour_range(from, to) {
            (from, to) = (0, 0);
        }

        Self {
            sending_days: if days.is_empty() { Self::ALL_DAYS.to_vec() } else { days },
            sending_hour_from: from,
            sending_hour_to: to,
            open_tracking: truthy(settings.get("open_tracking")),
            link_tracking: truthy(settings.get("link_tracking")),
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("campaign settings serialize")
    }

    pub fn is_unrestricted_by_hour(&self) -> bool {
        self.sending_hour_from == 0 && self.sending_hour_to == 0
    }

    pub fn allows_weekday(&self, iso_weekday: u8) -> bool {
        self.sending_days.contains(&iso_weekday)
    }

    pub fn allows_hour(&self, hour: u8) -> bool {
        if self.is_unrestricted_by_hour() {
            return true;
        }

        if self.sending_hour_from == 23 && self.sending_hour_to == 0 {
            return hour == 23;
        }

        hour >= self.sending_hour_from && hour < self.sending_hour_to
    }

    pub fn is_valid_hour_range(from: u8, to: u8) -> bool {
        (from == 0 && to == 0) || (from == 23 && to == 0) || (from <= 23 && to <= 23 && from < to)
    }
}

fn int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        Value::String(text) => text.trim().parse().ok(),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

fn hour(value: Option<&Value>) -> u8 {
    value.and_then(int).unwrap_or(0).clamp(0, 23) as u8
}

/// PHP's `(bool)` cast, defaulting to `true` when the key is missing...
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() != Some(0.0),
        Some(Value::String(text)) => !(text.is_empty() || text == "0"),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(_)) => true,
    }
}

/// Times of day as `HH:MM:SS`, as the PHP application sent them to the frontend...
fn serialize_time<S: serde::Serializer>(time: &Option<Time>, serializer: S) -> Result<S::Ok, S::Error> {
    match time {
        Some(time) => {
            serializer.serialize_some(&format!("{:02}:{:02}:{:02}", time.hour(), time.minute(), time.second()))
        }
        None => serializer.serialize_none(),
    }
}
