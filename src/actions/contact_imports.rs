//! Starting a contact import from an uploaded CSV, and importing a batch of its rows...
use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db::{self, col, values};
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::storage;
use serde_json::{Value, json};

use crate::actions::contacts::{
    ContactData, attach_contacts_to_list, create_contact, create_contact_field, save_contact_property,
};
use crate::jobs::ImportContactsFromCsv;
use crate::models::{
    Contact, ContactField, ContactIdentity, ContactIdentityType, ContactImport, ContactImportDuplicateAction,
    ContactImportStatus, ContactList, PlaceholderType, Team, User,
};
use crate::support::csv_rows::CsvRows;
use crate::support::suppression;

const CHUNK_SIZE: usize = 500;
const MAX_FAILURES: usize = 100;
/// The largest import file the import reads into memory, above the upload's own 10 MB limit.
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// The stored mapping of column index to target, which PHP wrote as a list when the indexes ran
/// from 0 and as an object otherwise.
pub fn mapping_entries(mapping: &Value) -> Vec<(usize, String)> {
    match mapping {
        Value::Array(targets) => targets
            .iter()
            .enumerate()
            .filter_map(|(index, target)| Some((index, target.as_str()?.to_owned())))
            .collect(),
        Value::Object(targets) => targets
            .iter()
            .filter_map(|(index, target)| Some((index.parse().ok()?, target.as_str()?.to_owned())))
            .collect(),
        _ => Vec::new(),
    }
}

pub async fn start_contact_import(
    team: &Team,
    user: &User,
    file: &UploadedFile,
    columns: &[Option<String>],
    duplicate_action: ContactImportDuplicateAction,
    list_id: Option<i64>,
) -> laravel::Result<ContactImport> {
    let contents = file.bytes().await?;
    let header = CsvRows::header(&contents);
    let path = file.store("contact-imports").await?;

    let import = db::transaction(async |_| {
        let mut mapping: BTreeMap<String, String> = BTreeMap::new();

        for (index, target) in columns.iter().enumerate() {
            let Some(target) = target else { continue };

            let target = if target == "new" {
                let name = header.get(index).map(String::as_str).unwrap_or_default();

                if name.is_empty() {
                    continue;
                }

                let existing = ContactField::query()
                    .filter(ContactField::for_team(team.id) & ContactField::name.eq(name))
                    .first()
                    .await?;
                let field = match existing {
                    Some(field) => field,
                    None => create_contact_field(team, user, name, PlaceholderType::Text, None).await?,
                };

                format!("field:{}", field.id)
            } else {
                target.clone()
            };

            mapping.insert(index.to_string(), target);
        }

        laravel::model::create!(ContactImport {
            team_id: team.id,
            user_id: user.id,
            contact_list_id: list_id,
            original_name: file.client_name(),
            file_path: &path,
            mapping: json!(mapping),
            duplicate_action,
            status: ContactImportStatus::Pending,
        })
        .await
    })
    .await?;

    ImportContactsFromCsv {
        import: import.clone(),
        offset: 0,
        rows_per_run: ImportContactsFromCsv::ROWS_PER_RUN,
    }
    .dispatch()
    .await?;

    Ok(import)
}

struct ParsedRow {
    email: String,
    name: Option<String>,
    properties: Vec<(usize, String)>,
}

struct Run<'a> {
    import: &'a ContactImport,
    team: Team,
    user: User,
    name_column: Option<usize>,
    email_column: usize,
    field_columns: Vec<(usize, ContactField)>,
    list: Option<ContactList>,
    created: i64,
    updated: i64,
    skipped: i64,
    invalid: i64,
    failures: Vec<Value>,
}

/// Imports up to `max_rows` data rows from the import's saved file offset. Rows are deduplicated on
/// normalized email against the team's existing identities and earlier rows of the same file, and
/// addresses on the team's suppression list are skipped. The counters, offset and status are saved on
/// the import, which completes once the end of the file is reached.
pub async fn import_contacts(import: &mut ContactImport, max_rows: usize) -> laravel::Result<()> {
    let team = Team::find_or_fail(import.team_id).await?;
    let user = User::find_or_fail(import.user_id).await?;
    let bytes = storage::get_with_limit(&import.file_path, MAX_FILE_BYTES).await?;

    let mut run = Run {
        import,
        team,
        user,
        name_column: None,
        email_column: usize::MAX,
        field_columns: Vec::new(),
        list: None,
        created: import.created_count,
        updated: import.updated_count,
        skipped: import.skipped_count,
        invalid: import.invalid_count,
        failures: import
            .failures
            .as_ref()
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
    };

    run.resolve_mapping().await?;

    let mut offset = import.byte_offset as usize;
    let mut line = import.rows_read;
    let mut is_header = offset == 0;
    let mut rows_read = 0;
    let mut finished = true;
    let mut chunk: Vec<(i64, Vec<String>)> = Vec::new();

    for row in CsvRows::new(&bytes, offset, line) {
        if rows_read == max_rows {
            finished = false;

            break;
        }

        offset = row.end;
        line = row.line;

        if is_header {
            is_header = false;

            continue;
        }

        rows_read += 1;
        chunk.push((row.line, row.values));

        if chunk.len() == CHUNK_SIZE {
            run.process_chunk(std::mem::take(&mut chunk)).await?;
        }
    }

    run.process_chunk(chunk).await?;

    let (created, updated, skipped, invalid, failures) =
        (run.created, run.updated, run.skipped, run.invalid, run.failures);

    update!(import {
        created_count: created,
        updated_count: updated,
        skipped_count: skipped,
        invalid_count: invalid,
        failures: Some(Value::Array(failures)),
        byte_offset: offset as i64,
        rows_read: line,
        status: if finished {
            ContactImportStatus::Completed
        } else {
            ContactImportStatus::Processing
        },
        completed_at: finished.then(laravel::now),
    })
    .await?;

    if finished {
        db::table("contact_import_emails")
            .filter(col("contact_import_id").eq(import.id))
            .delete()
            .await?;
    }

    Ok(())
}

impl Run<'_> {
    async fn resolve_mapping(&mut self) -> laravel::Result<()> {
        let mut field_ids: Vec<(usize, i64)> = Vec::new();

        for (index, target) in mapping_entries(&self.import.mapping) {
            match target.as_str() {
                "name" => self.name_column = Some(index),
                "email" => self.email_column = index,
                other => {
                    if let Some(id) = other.strip_prefix("field:").and_then(|id| id.parse().ok()) {
                        field_ids.push((index, id));
                    }
                }
            }
        }

        let ids: Vec<i64> = field_ids.iter().map(|(_, id)| *id).collect();
        let fields: HashMap<i64, ContactField> = ContactField::query()
            .filter(ContactField::for_team(self.import.team_id) & ContactField::id.is_in(ids))
            .get()
            .await?
            .into_iter()
            .map(|field| (field.id, field))
            .collect();

        for (index, id) in field_ids {
            if let Some(field) = fields.get(&id) {
                self.field_columns.push((index, field.clone()));
            }
        }

        if let Some(list_id) = self.import.contact_list_id {
            self.list = ContactList::query()
                .filter(ContactList::for_team(self.import.team_id) & ContactList::id.eq(list_id))
                .first()
                .await?;
        }

        Ok(())
    }

    async fn process_chunk(&mut self, chunk: Vec<(i64, Vec<String>)>) -> laravel::Result<()> {
        let mut rows: Vec<(i64, ParsedRow)> = Vec::new();

        for (row, values) in chunk {
            if let Some(parsed) = self.parse_row(row, &values) {
                rows.push((row, parsed));
            }
        }

        let rows = self.without_file_duplicates(rows).await?;

        if rows.is_empty() {
            return Ok(());
        }

        let emails: Vec<String> = rows.iter().map(|(_, data)| data.email.clone()).collect();
        let suppressed: HashSet<String> = suppression::listed_emails(self.import.team_id, &emails)
            .await?
            .into_iter()
            .collect();

        let identities: HashMap<String, ContactIdentity> = ContactIdentity::query()
            .filter(
                ContactIdentity::team_id.eq(self.import.team_id)
                    & ContactIdentity::identity_type.eq(ContactIdentityType::Email)
                    & ContactIdentity::normalized_value.is_in(emails),
            )
            .with(ContactIdentity::contact)
            .get()
            .await?
            .into_iter()
            .map(|identity| (identity.normalized_value.clone(), identity))
            .collect();

        let mut list_contact_ids: Vec<i64> = Vec::new();

        for (row, data) in rows {
            if suppressed.contains(&data.email) {
                self.skip(row, "Email is on the suppression list.".to_owned());

                continue;
            }

            let contact = identities.get(&data.email).map(|identity| (*identity.contact).clone());
            let contact_id = match contact {
                None => self.create_contact(row, &data).await?,
                Some(contact) => self.update_contact(row, contact, &data).await?,
            };

            list_contact_ids.extend(contact_id);
        }

        if let Some(list) = &self.list
            && !list_contact_ids.is_empty()
        {
            attach_contacts_to_list(list, &list_contact_ids).await?;
        }

        Ok(())
    }

    /// Drops rows whose email appeared on an earlier row of the file. Seen emails are stored per
    /// import, so duplicates are caught across job runs.
    async fn without_file_duplicates(&mut self, rows: Vec<(i64, ParsedRow)>) -> laravel::Result<Vec<(i64, ParsedRow)>> {
        if rows.is_empty() {
            return Ok(rows);
        }

        let emails: Vec<String> = rows.iter().map(|(_, data)| data.email.clone()).collect();
        let seen_rows: Vec<(String, i64)> = db::table("contact_import_emails")
            .select(["email", "row"])
            .filter(col("contact_import_id").eq(self.import.id) & col("email").is_in(emails))
            .get()
            .await?;
        let mut seen: HashMap<String, i64> = seen_rows.into_iter().collect();

        let mut unique = Vec::new();

        for (row, data) in rows {
            if let Some(first) = seen.get(&data.email) {
                self.skip(row, format!("Duplicate of row {first} in this file."));

                continue;
            }

            seen.insert(data.email.clone(), row);
            unique.push((row, data));
        }

        for (row, data) in &unique {
            db::table("contact_import_emails")
                .insert(values! { contact_import_id: self.import.id, email: data.email.as_str(), row: *row })
                .await?;
        }

        Ok(unique)
    }

    fn parse_row(&mut self, row: i64, values: &[String]) -> Option<ParsedRow> {
        let cell = |index: usize| values.get(index).map(String::as_str).unwrap_or_default();
        let email = ContactIdentityType::Email.normalize(cell(self.email_column));

        if email.is_empty() || email.chars().count() > 255 || !is_valid_email(&email) {
            self.invalid(row, "Missing or invalid email address.".to_owned());

            return None;
        }

        let name = self.name_column.map(cell).unwrap_or_default();

        if name.chars().count() > 255 {
            self.invalid(row, "Name must not be longer than 255 characters.".to_owned());

            return None;
        }

        let mut properties = Vec::new();

        for (index, field) in &self.field_columns {
            let value = cell(*index);

            if value.chars().count() > 2000 {
                let reason = format!("{} must not be longer than 2000 characters.", field.name);
                self.invalid(row, reason);

                return None;
            }

            if !value.is_empty() {
                properties.push((*index, value.to_owned()));
            }
        }

        Some(ParsedRow {
            email,
            name: (!name.is_empty()).then(|| name.to_owned()),
            properties,
        })
    }

    /// Creates a contact for the row, returning its id when it was created.
    async fn create_contact(&mut self, row: i64, data: &ParsedRow) -> laravel::Result<Option<i64>> {
        let created = db::transaction(async |_| {
            let contact = create_contact(
                &self.team,
                &self.user,
                ContactData {
                    name: data.name.clone().unwrap_or_else(|| data.email.clone()),
                    email: data.email.clone(),
                    source: Some("import".to_owned()),
                    ..ContactData::default()
                },
            )
            .await?;

            self.save_properties(&contact, &data.properties).await?;

            Ok(contact)
        })
        .await;

        match created {
            Ok(contact) => {
                self.created += 1;

                Ok(Some(contact.id))
            }
            Err(error) if db::is_unique_violation(&error) => {
                self.skip(row, "A contact with this email already exists.".to_owned());

                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Updates or skips the existing contact for the row, returning its id unless it's deleted.
    /// Only mapped, non-blank cells overwrite existing values; skipped contacts are left unchanged
    /// but still join the chosen list.
    async fn update_contact(
        &mut self,
        row: i64,
        mut contact: Contact,
        data: &ParsedRow,
    ) -> laravel::Result<Option<i64>> {
        if contact.deleted_at.is_some() {
            self.skip(row, "Email belongs to a deleted contact.".to_owned());

            return Ok(None);
        }

        if self.import.duplicate_action == ContactImportDuplicateAction::Skip {
            self.skip(row, "A contact with this email already exists.".to_owned());

            return Ok(Some(contact.id));
        }

        db::transaction(async |_| {
            if let Some(name) = &data.name {
                update!(contact { name: name }).await?;
            }

            self.save_properties(&contact, &data.properties).await
        })
        .await?;

        self.updated += 1;

        Ok(Some(contact.id))
    }

    async fn save_properties(&self, contact: &Contact, properties: &[(usize, String)]) -> laravel::Result<()> {
        for (index, value) in properties {
            if let Some((_, field)) = self.field_columns.iter().find(|(column, _)| column == index) {
                save_contact_property(contact, field, Some(value)).await?;
            }
        }

        Ok(())
    }

    fn skip(&mut self, row: i64, reason: String) {
        self.skipped += 1;
        self.record_failure(row, reason);
    }

    fn invalid(&mut self, row: i64, reason: String) {
        self.invalid += 1;
        self.record_failure(row, reason);
    }

    fn record_failure(&mut self, row: i64, reason: String) {
        if self.failures.len() < MAX_FAILURES {
            self.failures.push(json!({ "row": row, "reason": reason }));
        }
    }
}

/// A pragmatic address check in the spirit of PHP's `FILTER_VALIDATE_EMAIL`: one `@`, a dotted domain
/// of letters, digits and hyphens, and a local part of ordinary characters.
fn is_valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };

    if local.is_empty() || local.len() > 64 || domain.contains('@') {
        return false;
    }

    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }

    if !local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+/=?^_`{|}~.-".contains(c))
    {
        return false;
    }

    let labels: Vec<&str> = domain.split('.').collect();

    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}
