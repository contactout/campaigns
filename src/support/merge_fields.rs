//! The contact fields a template or campaign step may merge into its subject and body, as the PHP
//! `MergeFields` listed them for both editors and the recipient renderer.
use serde::Serialize;

use crate::models::ContactField;

/// Matches a well-formed `{{ name }}` tag, for the renderer.
pub const PATTERN: &str = r"\{\{\s*([^{}]+?)\s*\}\}";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MergeField {
    pub name: String,
    pub label: String,
}

/// The built-in fields followed by the team's own contact fields, alphabetically.
pub async fn for_team(team_id: i64) -> laravel::Result<Vec<MergeField>> {
    let mut fields: Vec<MergeField> = [("name", "Full name"), ("email", "Email"), ("phone", "Phone")]
        .into_iter()
        .map(|(name, label)| MergeField {
            name: name.to_owned(),
            label: label.to_owned(),
        })
        .collect();

    let custom = ContactField::query()
        .filter(ContactField::for_team(team_id))
        .order_by(ContactField::name)
        .get()
        .await?;

    fields.extend(custom.into_iter().map(|field| MergeField {
        label: field.name.clone(),
        name: field.name,
    }));

    Ok(fields)
}
