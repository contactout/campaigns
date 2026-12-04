use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, HasMany, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{PlaceholderType, Recipient, Team, User};

#[model]
pub struct Contact {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    #[default]
    pub source: String,
    pub avatar_url: Option<String>,
    #[default]
    pub status: ContactStatus,
    pub timezone: Option<String>,
    pub last_contacted_at: Option<Timestamp>,
    pub last_responded_at: Option<Timestamp>,
    pub do_not_contact_at: Option<Timestamp>,
    pub do_not_contact_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    #[serde(skip)]
    pub deleted_at: Option<Timestamp>,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub identities: HasMany<ContactIdentity>,
    #[has_many]
    pub properties: HasMany<ContactProperty>,
    #[has_many]
    pub recipients: HasMany<Recipient>,
    #[belongs_to_many(
        table = "contact_list",
        foreign_join_key = "contact_id",
        related_join_key = "contact_list_id"
    )]
    pub lists: BelongsToMany<ContactList>,
}

impl Contact {
    /// The team's contacts that haven't been deleted.
    pub fn for_team(team_id: i64) -> Condition {
        Contact::team_id.eq(team_id) & Contact::deleted_at.is_null()
    }

    pub fn is_contactable() -> Condition {
        Contact::status.ne(ContactStatus::DoNotContact)
    }

    pub async fn identity(&self, kind: ContactIdentityType) -> laravel::Result<Option<String>> {
        ContactIdentity::query()
            .filter(ContactIdentity::contact_id.eq(self.id) & ContactIdentity::identity_type.eq(kind))
            .value(ContactIdentity::normalized_value)
            .await
    }

    pub async fn email(&self) -> laravel::Result<Option<String>> {
        self.identity(ContactIdentityType::Email).await
    }

    /// The email of each given contact in one query, for pages that list many contacts; a
    /// contact without an email identity is absent from the map.
    pub async fn emails_of(contact_ids: &[i64]) -> laravel::Result<std::collections::BTreeMap<i64, String>> {
        if contact_ids.is_empty() {
            return Ok(std::collections::BTreeMap::new());
        }

        let rows: Vec<(i64, String)> = laravel::db::table("contact_identities")
            .select(["contact_id", "normalized_value"])
            .filter(
                laravel::db::col("contact_id").is_in(contact_ids.to_vec())
                    & laravel::db::col("identity_type").eq("email"),
            )
            .order_by("id")
            .get()
            .await?;

        let mut emails = std::collections::BTreeMap::new();
        for (contact_id, email) in rows {
            emails.entry(contact_id).or_insert(email);
        }

        Ok(emails)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum ContactStatus {
    #[default]
    NotContacted,
    Contacted,
    Replied,
    Bounced,
    Unsubscribed,
    DoNotContact,
}

impl ContactStatus {
    pub fn value(self) -> &'static str {
        self.label()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NotContacted => "NotContacted",
            Self::Contacted => "Contacted",
            Self::Replied => "Replied",
            Self::Bounced => "Bounced",
            Self::Unsubscribed => "Unsubscribed",
            Self::DoNotContact => "DoNotContact",
        }
    }
}

#[model]
pub struct ContactIdentity {
    pub id: i64,
    pub team_id: i64,
    pub contact_id: i64,
    pub identity_type: ContactIdentityType,
    pub normalized_value: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub contact: BelongsTo<Contact>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "lowercase")]
pub enum ContactIdentityType {
    Email,
    Phone,
}

impl ContactIdentityType {
    pub fn normalize(self, value: &str) -> String {
        match self {
            Self::Email => value.trim().to_lowercase(),
            Self::Phone => value.chars().filter(char::is_ascii_digit).collect(),
        }
    }
}

#[model]
pub struct ContactField {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    #[default]
    #[column("type")]
    #[serde(rename = "type")]
    pub kind: PlaceholderType,
    pub fallback: Option<String>,
    #[default]
    pub position: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl ContactField {
    pub fn for_team(team_id: i64) -> Condition {
        ContactField::team_id.eq(team_id)
    }
}

#[model]
pub struct ContactProperty {
    pub id: i64,
    pub contact_id: i64,
    pub contact_field_id: i64,
    pub value: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "contact_field_id")]
    pub field: BelongsTo<ContactField>,
}

#[model]
pub struct ContactList {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    #[default]
    pub is_default: bool,
    pub settings: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(
        table = "contact_list",
        foreign_join_key = "contact_list_id",
        related_join_key = "contact_id"
    )]
    pub contacts: BelongsToMany<Contact>,
}

impl ContactList {
    pub fn for_team(team_id: i64) -> Condition {
        ContactList::team_id.eq(team_id)
    }
}

#[model(table = "contact_list")]
pub struct ContactListMember {
    pub id: i64,
    pub contact_id: i64,
    pub contact_list_id: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct ContactImport {
    pub id: i64,
    pub team_id: i64,
    pub user_id: i64,
    pub contact_list_id: Option<i64>,
    pub original_name: String,
    pub file_path: String,
    pub mapping: serde_json::Value,
    pub duplicate_action: ContactImportDuplicateAction,
    #[default]
    pub status: ContactImportStatus,
    #[default]
    pub created_count: i64,
    #[default]
    pub updated_count: i64,
    #[default]
    pub skipped_count: i64,
    #[default]
    pub invalid_count: i64,
    pub failures: Option<serde_json::Value>,
    #[default]
    pub byte_offset: i64,
    #[default]
    pub rows_read: i64,
    pub completed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "lowercase")]
pub enum ContactImportDuplicateAction {
    Skip,
    Update,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "lowercase")]
pub enum ContactImportStatus {
    #[default]
    Pending,
    Processing,
    Completed,
    Failed,
}

impl ContactImportStatus {
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Completed | Self::Failed)
    }
}
