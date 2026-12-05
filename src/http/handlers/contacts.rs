use std::collections::BTreeMap;

use laravel::db::Condition;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::{Rule, Rules, Sometimes, ValidatesRequest, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::contacts::{
    ContactData, create_contact, delete_contact, normalize_phone, save_contact_property, update_contact,
    update_contact_cell,
};
use crate::models::{
    Campaign, CampaignStatus, Contact, ContactField, ContactIdentity, ContactIdentityType, ContactImport, ContactList,
    ContactProperty, ContactStatus, CurrentTeam, Recipient, Team, User,
};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

const PER_PAGE: u64 = 25;

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    pub q: Option<String>,
    pub list: Option<i64>,
}

#[derive(Serialize)]
struct ContactSummary {
    id: i64,
    name: String,
    email: Option<String>,
    phone: Option<String>,
    status: &'static str,
    status_label: &'static str,
    lists_count: i64,
    properties: BTreeMap<i64, String>,
    created_at: Option<Timestamp>,
}

#[derive(Serialize)]
pub struct FieldPayload {
    id: i64,
    name: String,
    #[serde(rename = "type")]
    kind: &'static str,
    type_label: &'static str,
    fallback: Option<String>,
}

#[derive(Serialize)]
struct Choice {
    value: &'static str,
    label: &'static str,
}

const STATUSES: [ContactStatus; 6] = [
    ContactStatus::NotContacted,
    ContactStatus::Contacted,
    ContactStatus::Replied,
    ContactStatus::Bounced,
    ContactStatus::Unsubscribed,
    ContactStatus::DoNotContact,
];

fn statuses() -> Vec<Choice> {
    STATUSES
        .iter()
        .map(|status| Choice {
            value: status.value(),
            label: status.label(),
        })
        .collect()
}

/// The team's custom contact fields, as the spreadsheet's columns.
pub async fn team_fields(team: &Team) -> laravel::Result<Vec<FieldPayload>> {
    let fields = ContactField::query()
        .filter(ContactField::for_team(team.id))
        .order_by(ContactField::position)
        .order_by(ContactField::name)
        .get()
        .await?;

    Ok(fields
        .into_iter()
        .map(|field| FieldPayload {
            id: field.id,
            name: field.name,
            kind: field.kind.value(),
            type_label: field.kind.label(),
            fallback: field.fallback,
        })
        .collect())
}

fn property_map(properties: &[ContactProperty]) -> BTreeMap<i64, String> {
    properties
        .iter()
        .filter_map(|property| Some((property.contact_field_id, property.value.clone()?)))
        .collect()
}

fn search_condition(search: &str) -> Condition {
    Contact::name.contains(search)
        | Contact::identities.exists_where(
            ContactIdentity::identity_type.eq(ContactIdentityType::Email)
                & ContactIdentity::normalized_value.contains(search),
        )
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Query(filters): Query<Filters>,
) -> laravel::Result<Page> {
    let filters = Filters {
        q: filters.q.map(|q| q.trim().to_owned()).filter(|q| !q.is_empty()),
        list: filters.list.filter(|list| *list != 0),
    };

    let contacts = Contact::query()
        .filter(Contact::for_team(team.id))
        .filter(filters.q.as_deref().map(search_condition))
        .filter(
            filters
                .list
                .map(|list| Contact::lists.exists_where(ContactList::id.eq(list))),
        )
        .with((Contact::identities, Contact::properties))
        .with_count(Contact::lists)
        .order_by(Contact::created_at.desc())
        .order_by(Contact::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string()
        .map(|contact| {
            let identity = |kind| {
                contact
                    .identities
                    .iter()
                    .find(|identity| identity.identity_type == kind)
                    .map(|identity| identity.normalized_value.clone())
            };

            ContactSummary {
                id: contact.id,
                name: contact.name.clone(),
                email: identity(ContactIdentityType::Email),
                phone: identity(ContactIdentityType::Phone),
                status: contact.status.value(),
                status_label: contact.status.label(),
                lists_count: contact.lists.count() as i64,
                properties: property_map(&contact.properties),
                created_at: contact.created_at,
            }
        });

    let lists = ContactList::query()
        .filter(ContactList::for_team(team.id))
        .with_count(ContactList::contacts.query(|contacts| contacts.filter(Contact::deleted_at.is_null())))
        .order_by(ContactList::name)
        .get()
        .await?
        .into_iter()
        .map(|list| {
            json!({
                "id": list.id,
                "name": list.name,
                "is_default": list.is_default,
                "contacts_count": list.contacts.count(),
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "contacts/index",
        props! {
            contacts,
            filters,
            fields => team_fields(&team).await?,
            lists,
            latestImport => latest_import(&team, &user).await?,
            campaigns => campaign_options(&team).await?,
            can => json!({ "create": true }),
            statuses => statuses(),
        },
    ))
}

async fn latest_import(team: &Team, user: &User) -> laravel::Result<Option<Value>> {
    let since = laravel::now().checked_sub(1.days())?;
    let import = ContactImport::query()
        .filter(
            ContactImport::team_id.eq(team.id)
                & ContactImport::user_id.eq(user.id)
                & ContactImport::created_at.ge(since),
        )
        .order_by(ContactImport::id.desc())
        .first()
        .await?;

    Ok(import.map(|import| {
        json!({
            "id": import.id,
            "file_name": import.original_name,
            "status": serde_json::to_value(import.status).unwrap_or(Value::Null),
            "finished": import.status.is_finished(),
            "created_count": import.created_count,
            "updated_count": import.updated_count,
            "skipped_count": import.skipped_count,
            "invalid_count": import.invalid_count,
            "failures": import.failures.unwrap_or_else(|| json!([])),
        })
    }))
}

/// The campaigns that accept contacts from "Add to campaign": drafts and stopped ones, since adding
/// to an active campaign queues its first step immediately.
async fn campaign_options(team: &Team) -> laravel::Result<Vec<Value>> {
    let campaigns = Campaign::query()
        .filter(Campaign::for_team(team.id) & Campaign::status.is_in([CampaignStatus::Draft, CampaignStatus::Stopped]))
        .order_by(Campaign::name)
        .get()
        .await?;

    Ok(campaigns
        .into_iter()
        .map(|campaign| json!({ "id": campaign.id, "name": campaign.name, "status_label": campaign.status.label() }))
        .collect())
}

#[laravel::input]
pub struct ContactInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    pub phone: Sometimes<Option<String>>,
    #[validate(max_length(64))]
    pub timezone: Option<String>,
    pub status: Option<ContactStatus>,
    pub lists: Sometimes<Option<Vec<i64>>>,
    #[validate(max_length(255))]
    pub source: Option<String>,
}

impl ContactInput {
    /// The phone number as digits, which must fit the identity column.
    fn phone(&self) -> laravel::Result<Option<Option<String>>> {
        let Some(phone) = self.phone.present() else {
            return Ok(None);
        };

        let phone = phone.as_deref().and_then(normalize_phone);

        if phone.as_ref().is_some_and(|phone| phone.chars().count() > 32) {
            invalid!(phone => "The phone field must not be greater than 32 characters.");
        }

        Ok(Some(phone))
    }

    fn data(&self) -> laravel::Result<ContactData> {
        Ok(ContactData {
            name: self.name.clone(),
            email: self.email.trim().to_lowercase(),
            phone: self.phone()?,
            timezone: self.timezone.clone(),
            status: self.status,
            lists: self.lists.present().cloned().flatten(),
            source: self.source.clone(),
        })
    }
}

impl ValidatesRequest for ContactInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;
        let ignore = match request.route("contact") {
            Some(_) => {
                let contact: Contact = request.model("contact").await?;

                ContactIdentity::query()
                    .filter(
                        ContactIdentity::contact_id.eq(contact.id)
                            & ContactIdentity::identity_type.eq(ContactIdentityType::Email),
                    )
                    .value(ContactIdentity::id)
                    .await?
            }
            None => None,
        };

        let mut unique = Rule::unique(ContactIdentity::normalized_value).filter(
            ContactIdentity::team_id.eq(team.id) & ContactIdentity::identity_type.eq(ContactIdentityType::Email),
        );

        if let Some(id) = ignore {
            unique = unique.ignore(id);
        }

        Ok(rules.field("email", [unique]).each_value(
            "lists",
            [Rule::exists(ContactList::id).filter(ContactList::team_id.eq(team.id))],
        ))
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<ContactInput>,
) -> laravel::Result<Redirect> {
    let contact = create_contact(&team, &user, input.data()?).await?;

    toast::success("Contact created.")?;

    Ok(redirect!(show, team.slug.as_str(), &contact))
}

pub async fn show(Bound(team): Bound<CurrentTeam>, contact: Contact) -> laravel::Result<Page> {
    let contact = contact.in_team(&team)?;
    let contact = Contact::query()
        .filter(Contact::id.eq(contact.id))
        .with((Contact::identities, Contact::properties, Contact::lists))
        .first_or_fail()
        .await?;

    let identity = |kind| {
        contact
            .identities
            .iter()
            .find(|identity| identity.identity_type == kind)
            .map(|identity| identity.normalized_value.clone())
    };

    let recipients = Recipient::query()
        .filter(Recipient::contact_id.eq(contact.id))
        .with(Recipient::campaign)
        .order_by(Recipient::created_at.desc())
        .get()
        .await?
        .into_iter()
        .map(|recipient| {
            json!({
                "id": recipient.id,
                "campaign": recipient.campaign.name,
                "status": recipient.status.label(),
                "status_label": recipient.status.label(),
            })
        })
        .collect::<Vec<_>>();

    let lists: Vec<Value> = contact
        .lists
        .iter()
        .map(|list| json!({ "id": list.id, "name": list.name }))
        .collect();
    let list_ids: Vec<i64> = contact.lists.iter().map(|list| list.id).collect();

    let all_lists = ContactList::query()
        .filter(ContactList::for_team(team.id))
        .order_by(ContactList::name)
        .get()
        .await?
        .into_iter()
        .map(|list| json!({ "id": list.id, "name": list.name }))
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "contacts/show",
        props! {
            contact => json!({
                "id": contact.id,
                "name": contact.name,
                "email": identity(ContactIdentityType::Email),
                "phone": identity(ContactIdentityType::Phone),
                "status": contact.status.value(),
                "status_label": contact.status.label(),
                "timezone": contact.timezone,
                "source": contact.source,
                "created_at": contact.created_at,
                "updated_at": contact.updated_at,
                "do_not_contact": contact.do_not_contact_at.is_some(),
            }),
            lists,
            list_ids,
            fields => team_fields(&team).await?,
            properties => property_map(&contact.properties),
            allLists => all_lists,
            recipients,
            statuses => statuses(),
        },
    ))
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    contact: Contact,
    Valid(input): Valid<ContactInput>,
) -> laravel::Result<Redirect> {
    let mut contact = contact.in_team(&team)?;

    update_contact(&mut contact, input.data()?).await?;

    toast::success("Contact updated.")?;

    Ok(redirect!(show, team.slug.as_str(), &contact))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CellInput {
    #[validate(required, one_of("name", "email", "phone", "status", "timezone"))]
    pub field: String,
    #[validate(max_length(255))]
    pub value: Option<String>,
}

pub async fn cell(
    Bound(team): Bound<CurrentTeam>,
    contact: Contact,
    Valid(input): Valid<CellInput>,
) -> laravel::Result<Redirect> {
    let mut contact = contact.in_team(&team)?;

    update_contact_cell(&mut contact, &input.field, input.value.as_deref()).await?;

    toast::success("Contact updated.")?;

    Ok(Redirect::back())
}

#[laravel::input]
pub struct PropertyInput {
    #[validate(required)]
    pub contact_field_id: i64,
    #[validate(max_length(2000))]
    pub value: Option<String>,
}

impl ValidatesRequest for PropertyInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;

        Ok(rules.field(
            "contact_field_id",
            [Rule::exists(ContactField::id).filter(ContactField::team_id.eq(team.id))],
        ))
    }
}

pub async fn property(
    Bound(team): Bound<CurrentTeam>,
    contact: Contact,
    Valid(input): Valid<PropertyInput>,
) -> laravel::Result<Redirect> {
    let contact = contact.in_team(&team)?;
    let field = ContactField::find_or_fail(input.contact_field_id)
        .await?
        .in_team(&team)?;

    save_contact_property(&contact, &field, input.value.as_deref()).await?;

    toast::success("Contact updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Bound(team): Bound<CurrentTeam>, contact: Contact) -> laravel::Result<Redirect> {
    let mut contact = contact.in_team(&team)?;

    delete_contact(&mut contact).await?;

    toast::success("Contact deleted.")?;

    Ok(redirect!(index, team.slug.as_str()))
}
