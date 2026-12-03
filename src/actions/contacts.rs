//! The contact actions the handlers and the CSV import share, as the PHP `Actions/Contacts` did...
use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::models::{
    Contact, ContactField, ContactIdentity, ContactIdentityType, ContactList, ContactListMember, ContactProperty,
    ContactStatus, PlaceholderType, Team, User,
};

/// What the contact forms submit. `phone` and `lists` are `None` when the request left them out,
/// which an update takes to mean "keep the current ones"...
#[derive(Clone, Debug, Default)]
pub struct ContactData {
    pub name: String,
    pub email: String,
    pub phone: Option<Option<String>>,
    pub timezone: Option<String>,
    pub status: Option<ContactStatus>,
    pub lists: Option<Vec<i64>>,
    pub source: Option<String>,
}

/// A phone number as digits only, `None` when no digits are left.
pub fn normalize_phone(value: &str) -> Option<String> {
    let phone = ContactIdentityType::Phone.normalize(value);

    (!phone.is_empty()).then_some(phone)
}

pub async fn create_contact(team: &Team, user: &User, data: ContactData) -> laravel::Result<Contact> {
    db::transaction(async |_| {
        let contact = create!(Contact {
            team_id: team.id,
            user_id: Some(user.id),
            name: &data.name,
            source: data.source.clone().unwrap_or_else(|| "manual".to_owned()),
            timezone: data.timezone.clone(),
            status: data.status.unwrap_or_default(),
        })
        .await?;

        create!(ContactIdentity {
            team_id: team.id,
            contact_id: contact.id,
            identity_type: ContactIdentityType::Email,
            normalized_value: &data.email,
        })
        .await?;

        if let Some(Some(phone)) = &data.phone {
            create!(ContactIdentity {
                team_id: team.id,
                contact_id: contact.id,
                identity_type: ContactIdentityType::Phone,
                normalized_value: phone,
            })
            .await?;
        }

        if let Some(lists) = data.lists.as_ref().filter(|lists| !lists.is_empty()) {
            contact.lists().sync(lists).await?;
        }

        Ok(contact)
    })
    .await
}

pub async fn update_contact(contact: &mut Contact, data: ContactData) -> laravel::Result<()> {
    db::transaction(async |_| {
        let source = data.source.clone().unwrap_or_else(|| contact.source.clone());
        let mut update = contact
            .update()
            .name(data.name.as_str())
            .timezone(data.timezone.clone())
            .source(source);

        if let Some(status) = data.status {
            update = update.status(status);
        }

        update.await?;

        sync_identity(contact, ContactIdentityType::Email, &data.email).await?;

        match &data.phone {
            Some(Some(phone)) => sync_identity(contact, ContactIdentityType::Phone, phone).await?,
            Some(None) => delete_identity(contact, ContactIdentityType::Phone).await?,
            None => {}
        }

        if let Some(lists) = &data.lists {
            contact.lists().sync(lists).await?;
        }

        Ok(())
    })
    .await
}

/// Saves one cell of the contacts spreadsheet, answering a value the cell can't hold with a
/// validation error on `value`...
pub async fn update_contact_cell(contact: &mut Contact, field: &str, value: Option<&str>) -> laravel::Result<()> {
    db::transaction(async |_| {
        match field {
            "name" => {
                let name = value.unwrap_or_default().trim();

                if name.is_empty() {
                    invalid!(value => "Name cannot be empty.");
                }

                update!(contact { name: name }).await?;
            }
            "timezone" => {
                let timezone = value.filter(|value| !value.is_empty()).map(str::to_owned);

                update!(contact { timezone: timezone }).await?;
            }
            "status" => {
                let Some(status) = value.and_then(|value| serde_json::from_value::<ContactStatus>(value.into()).ok())
                else {
                    invalid!(value => "The selected value is invalid.");
                };

                update!(contact { status: status }).await?;
            }
            "email" => {
                let email = ContactIdentityType::Email.normalize(value.unwrap_or_default());

                if email.is_empty() {
                    invalid!(value => "Email is required.");
                }

                ensure_identity_is_unique(contact, ContactIdentityType::Email, &email).await?;
                sync_identity(contact, ContactIdentityType::Email, &email).await?;
            }
            "phone" => {
                let phone = ContactIdentityType::Phone.normalize(value.unwrap_or_default());

                if phone.is_empty() {
                    delete_identity(contact, ContactIdentityType::Phone).await?;
                } else {
                    ensure_identity_is_unique(contact, ContactIdentityType::Phone, &phone).await?;
                    sync_identity(contact, ContactIdentityType::Phone, &phone).await?;
                }
            }
            _ => return Err(laravel::abort(422)),
        }

        Ok(())
    })
    .await
}

async fn ensure_identity_is_unique(contact: &Contact, kind: ContactIdentityType, value: &str) -> laravel::Result<()> {
    let own = ContactIdentity::query()
        .filter(ContactIdentity::contact_id.eq(contact.id) & ContactIdentity::identity_type.eq(kind))
        .value(ContactIdentity::id)
        .await?;

    let mut duplicates = ContactIdentity::query().filter(
        ContactIdentity::team_id.eq(contact.team_id)
            & ContactIdentity::identity_type.eq(kind)
            & ContactIdentity::normalized_value.eq(value),
    );

    if let Some(own) = own {
        duplicates = duplicates.filter(ContactIdentity::id.ne(own));
    }

    if duplicates.exists().await? {
        let label = match kind {
            ContactIdentityType::Email => "Email",
            ContactIdentityType::Phone => "Phone",
        };

        invalid!(value => format!("This {label} is already used by another contact."));
    }

    Ok(())
}

async fn sync_identity(contact: &Contact, kind: ContactIdentityType, value: &str) -> laravel::Result<()> {
    ContactIdentity::update_or_create(
        ContactIdentity::contact_id.eq(contact.id) & ContactIdentity::identity_type.eq(kind),
        create!(ContactIdentity {
            team_id: contact.team_id,
            normalized_value: value,
            ..
        }),
    )
    .await?;

    Ok(())
}

async fn delete_identity(contact: &Contact, kind: ContactIdentityType) -> laravel::Result<()> {
    ContactIdentity::query()
        .filter(ContactIdentity::contact_id.eq(contact.id) & ContactIdentity::identity_type.eq(kind))
        .delete()
        .await?;

    Ok(())
}

/// Soft-deletes the contact and takes it off every list.
pub async fn delete_contact(contact: &mut Contact) -> laravel::Result<()> {
    db::transaction(async |_| {
        ContactListMember::query()
            .filter(ContactListMember::contact_id.eq(contact.id))
            .delete()
            .await?;

        update!(contact {
            deleted_at: laravel::now()
        })
        .await?;

        Ok(())
    })
    .await
}

/// Sets a contact's value for a field, or clears it when the value is blank.
pub async fn save_contact_property(
    contact: &Contact,
    field: &ContactField,
    value: Option<&str>,
) -> laravel::Result<()> {
    let condition = ContactProperty::contact_id.eq(contact.id) & ContactProperty::contact_field_id.eq(field.id);

    match value.filter(|value| !value.is_empty()) {
        None => {
            ContactProperty::query().filter(condition).delete().await?;
        }
        Some(value) => {
            ContactProperty::update_or_create(
                condition,
                create!(ContactProperty {
                    value: Some(value.to_owned()),
                    ..
                }),
            )
            .await?;
        }
    }

    Ok(())
}

pub async fn create_contact_field(
    team: &Team,
    user: &User,
    name: &str,
    kind: PlaceholderType,
    fallback: Option<String>,
) -> laravel::Result<ContactField> {
    let position = ContactField::query()
        .filter(ContactField::for_team(team.id))
        .max(ContactField::position)
        .await?
        .unwrap_or(0)
        + 1;

    create!(ContactField {
        team_id: team.id,
        user_id: Some(user.id),
        name,
        kind,
        fallback,
        position,
    })
    .await
}

pub async fn create_contact_list(
    team: &Team,
    user: &User,
    name: &str,
    is_default: bool,
) -> laravel::Result<ContactList> {
    db::transaction(async |_| {
        let list = create!(ContactList {
            team_id: team.id,
            user_id: Some(user.id),
            name,
            is_default,
        })
        .await?;

        if list.is_default {
            clear_other_default_contact_lists(team.id, Some(list.id)).await?;
        }

        Ok(list)
    })
    .await
}

/// Marks every other default list of the team as ordinary, so a team keeps a single default list
/// the way the PHP model's saving hook did...
pub async fn clear_other_default_contact_lists(team_id: i64, keep: Option<i64>) -> laravel::Result<()> {
    let mut condition = ContactList::team_id.eq(team_id) & ContactList::is_default.eq(true);

    if let Some(keep) = keep {
        condition &= ContactList::id.ne(keep);
    }

    ContactList::query()
        .filter(condition)
        .update()
        .is_default(false)
        .await?;

    Ok(())
}

/// Deletes the list and its memberships, leaving the contacts themselves alone.
pub async fn delete_contact_list(list: ContactList) -> laravel::Result<()> {
    db::transaction(async |_| {
        ContactListMember::query()
            .filter(ContactListMember::contact_list_id.eq(list.id))
            .delete()
            .await?;

        list.clone().delete().await?;

        Ok(())
    })
    .await
}

/// Adds contacts to a list, skipping the ones it already holds.
pub async fn attach_contacts_to_list(list: &ContactList, contact_ids: &[i64]) -> laravel::Result<()> {
    db::transaction(async |_| {
        let existing: Vec<i64> = ContactListMember::query()
            .filter(
                ContactListMember::contact_list_id.eq(list.id)
                    & ContactListMember::contact_id.is_in(contact_ids.to_vec()),
            )
            .pluck(ContactListMember::contact_id)
            .await?;

        let mut missing: Vec<i64> = contact_ids
            .iter()
            .copied()
            .filter(|id| !existing.contains(id))
            .collect();

        missing.sort_unstable();
        missing.dedup();

        if !missing.is_empty() {
            list.contacts().attach(&missing).await?;
        }

        Ok(())
    })
    .await
}
