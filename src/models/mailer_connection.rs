use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use serde_json::Value;

use crate::models::{Team, User};

pub type ConnectionSettings = BTreeMap<String, Value>;

#[model]
pub struct MailerConnection {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub signature_id: Option<i64>,
    pub name: String,
    pub mailer_type: MailerType,
    #[serde(skip)]
    pub smtp_setting: Option<Encrypted<ConnectionSettings>>,
    #[default]
    pub status: MailerConnectionStatus,
    pub exception_type: Option<String>,
    pub exception_data: Option<Value>,
    pub threw_at: Option<Timestamp>,
    pub rate_limit_expired_at: Option<Timestamp>,
    pub sending_limit: Option<i64>,
    pub min_seconds_between_sends: Option<i64>,
    #[default]
    pub sent_count: i64,
    pub last_sent_at: Option<Timestamp>,
    pub sending_limit_refreshed_at: Option<Timestamp>,
    pub last_checked_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl MailerConnection {
    pub fn settings(&self) -> ConnectionSettings {
        self.smtp_setting.as_deref().cloned().unwrap_or_default()
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        let value = self.smtp_setting.as_deref()?.get(key)?;

        match value {
            Value::String(text) => Some(text.clone()),
            Value::Null => None,
            other => Some(other.to_string()),
        }
    }

    pub fn display_status(&self) -> MailerConnectionDisplayStatus {
        MailerConnectionDisplayStatus::derive(self.status, self.exception_type.is_some())
    }

    pub fn needs_attention(&self) -> bool {
        self.display_status() != MailerConnectionDisplayStatus::Verified
    }

    /// The connection as the campaign and dashboard pages list it.
    pub fn option_payload(&self) -> serde_json::Value {
        let display = self.display_status();

        serde_json::json!({
            "id": self.id,
            "name": self.name,
            "status": self.status,
            "status_label": self.status.label(),
            "display_status": display,
            "display_status_label": display.label(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum MailerType {
    Smtp,
    Gmail,
    Outlook,
}

impl MailerType {
    pub fn label(self) -> &'static str {
        match self {
            MailerType::Smtp => "SMTP",
            MailerType::Gmail => "Gmail",
            MailerType::Outlook => "Outlook",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum MailerConnectionStatus {
    #[default]
    Pending,
    Active,
    Deactivated,
    Disconnected,
}

impl MailerConnectionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Active => "Active",
            Self::Deactivated => "Deactivated",
            Self::Disconnected => "Disconnected",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MailerConnectionDisplayStatus {
    Verified,
    Failed,
    Pending,
    Deactivated,
    Disconnected,
}

impl MailerConnectionDisplayStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Verified => "Verified",
            Self::Failed => "Failed",
            Self::Pending => "Pending",
            Self::Deactivated => "Deactivated",
            Self::Disconnected => "Disconnected",
        }
    }

    pub fn derive(status: MailerConnectionStatus, has_exception: bool) -> Self {
        if has_exception {
            return Self::Failed;
        }

        match status {
            MailerConnectionStatus::Active => Self::Verified,
            MailerConnectionStatus::Pending => Self::Pending,
            MailerConnectionStatus::Deactivated => Self::Deactivated,
            MailerConnectionStatus::Disconnected => Self::Disconnected,
        }
    }
}
