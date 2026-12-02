use laravel::db::Condition;
use laravel::model::{HasMany, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// The `owner_type` the PHP application stored for templates, which placeholders must keep...
pub const EMAIL_TEMPLATE_MORPH: &str = "App\\Models\\EmailTemplate";

#[model]
pub struct EmailTemplate {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub folder_id: Option<i64>,
    pub name: String,
    #[default]
    pub subject: String,
    pub body: String,
    #[default]
    pub is_draft: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl EmailTemplate {
    pub fn for_team(team_id: i64) -> Condition {
        EmailTemplate::team_id.eq(team_id)
    }
}

#[model]
pub struct TemplateFolder {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(foreign_key = "folder_id")]
    pub templates: HasMany<EmailTemplate>,
}

impl TemplateFolder {
    pub fn for_team(team_id: i64) -> Condition {
        TemplateFolder::team_id.eq(team_id)
    }
}

#[model]
pub struct Signature {
    pub id: i64,
    pub team_id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    pub body: String,
    #[default]
    pub is_default: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Signature {
    pub fn for_team(team_id: i64) -> Condition {
        Signature::team_id.eq(team_id)
    }
}

#[model]
pub struct Placeholder {
    pub id: i64,
    pub team_id: i64,
    pub owner_type: String,
    pub owner_id: i64,
    pub name: String,
    pub fallback: Option<String>,
    #[default]
    #[column("type")]
    #[serde(rename = "type")]
    pub kind: PlaceholderType,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl PlaceholderType {
    pub fn value(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Number => "Number",
            Self::Date => "Date",
        }
    }

    pub fn label(self) -> &'static str {
        self.value()
    }
}

impl Placeholder {
    pub fn for_template(template: &EmailTemplate) -> Condition {
        Placeholder::owner_type.eq(EMAIL_TEMPLATE_MORPH) & Placeholder::owner_id.eq(template.id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
pub enum PlaceholderType {
    #[default]
    Text,
    Number,
    Date,
}
