use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use regex::{Captures, Regex};

use super::html;
use crate::models::{
    Contact, ContactField, ContactIdentityType, ContactProperty, MailerConnection, Recipient, Signature,
};
use crate::support::merge_fields;

/// The merge field pattern with PHP's ASCII-only `\s`.
static MERGE_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&merge_fields::PATTERN.replace(r"\s", r"(?-u:\s)")).expect("valid merge field pattern")
});

/// Renders campaign email content by replacing recipient placeholders.
///
/// Supports the built-in `name`, `email` and `phone` placeholders plus any custom contact field
/// defined for the recipient's team. Matching is case-insensitive and tolerant of optional
/// surrounding whitespace; unknown placeholders resolve to an empty string.
///
/// Contact values are untrusted text, often from a CSV import, so they are HTML-escaped when
/// rendered into a body and substituted as-is only into plain text such as the subject line.
///
/// When rendered for a connection, `signature` resolves to that connection's plain-text signature
/// (or the team default), escaped with newlines converted to HTML line breaks just like the text
/// shown in the signature editor.
#[derive(Default)]
pub struct PlaceholderRenderer {
    /// The contact fields already read, keyed by team id.
    ///
    /// A send renders the subject and the body for the same recipient, so the team's fields are
    /// read once per renderer rather than once per render. A renderer lives for one job, so a field
    /// added later is still seen by the next send.
    fields: Mutex<HashMap<i64, Vec<ContactField>>>,
}

impl PlaceholderRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Render the given HTML for a single recipient.
    pub async fn render(
        &self,
        html: &str,
        recipient: &Recipient,
        connection: Option<&MailerConnection>,
    ) -> laravel::Result<String> {
        let mut values: HashMap<String, String> = self
            .values_for(recipient)
            .await?
            .into_iter()
            .map(|(name, value)| (name, html::escape(&value)))
            .collect();

        if let Some(connection) = connection {
            let body = resolve_signature(connection).await?.map(|signature| signature.body);

            values.insert(
                "signature".to_owned(),
                html::nl2br(&html::escape(&body.unwrap_or_default())),
            );
        }

        Ok(replace(html, &values, true))
    }

    /// Render plain text, such as a subject line, for a single recipient.
    pub async fn render_text(&self, text: &str, recipient: &Recipient) -> laravel::Result<String> {
        let values = self.values_for(recipient).await?;

        Ok(replace(text, &values, false))
    }

    /// The placeholder value map for the recipient's contact.
    async fn values_for(&self, recipient: &Recipient) -> laravel::Result<HashMap<String, String>> {
        let contact = Contact::find_or_fail(recipient.contact_id).await?;
        let properties = ContactProperty::query()
            .filter(ContactProperty::contact_id.eq(contact.id))
            .get()
            .await?;

        let mut values = HashMap::from([
            ("name".to_owned(), contact.name.clone()),
            ("email".to_owned(), contact.email().await?.unwrap_or_default()),
            (
                "phone".to_owned(),
                contact.identity(ContactIdentityType::Phone).await?.unwrap_or_default(),
            ),
        ]);

        for field in self.fields_for(contact.team_id).await? {
            let value = properties
                .iter()
                .find(|property| property.contact_field_id == field.id)
                .and_then(|property| property.value.clone())
                .unwrap_or_default();

            values.insert(field.name.to_ascii_lowercase(), value);
        }

        Ok(values)
    }

    /// The contact fields defined for the team.
    async fn fields_for(&self, team_id: i64) -> laravel::Result<Vec<ContactField>> {
        if let Some(fields) = self
            .fields
            .lock()
            .expect("the field cache is not poisoned")
            .get(&team_id)
        {
            return Ok(fields.clone());
        }

        let fields = ContactField::query()
            .filter(ContactField::for_team(team_id))
            .get()
            .await?;

        self.fields
            .lock()
            .expect("the field cache is not poisoned")
            .insert(team_id, fields.clone());

        Ok(fields)
    }
}

/// The connection's signature, falling back to the team's default.
async fn resolve_signature(connection: &MailerConnection) -> laravel::Result<Option<Signature>> {
    if let Some(id) = connection.signature_id
        && let Some(signature) = Signature::find(id).await?
    {
        return Ok(Some(signature));
    }

    Signature::query()
        .filter(Signature::for_team(connection.team_id) & Signature::is_default.eq(true))
        .first()
        .await
}

/// Replace every placeholder in the content with its value.
///
/// HTML content stores `{{R&D}}` as `{{R&amp;D}}`, so with `decode_names` the captured name is
/// entity-decoded before lookup.
fn replace(content: &str, values: &HashMap<String, String>, decode_names: bool) -> String {
    MERGE_FIELD
        .replace_all(content, |captures: &Captures<'_>| {
            let name = if decode_names {
                html::decode(&captures[1]).to_ascii_lowercase()
            } else {
                captures[1].to_ascii_lowercase()
            };

            values.get(&name).cloned().unwrap_or_default()
        })
        .into_owned()
}
