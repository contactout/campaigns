use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidatesRequest};
use serde_json::Value;

use crate::actions::campaigns::{add_recipients, remove_recipient, remove_recipients};
use crate::http::handlers::campaigns::abort_if_archived;
use crate::models::{Campaign, CampaignStatus, Contact, ContactList, CurrentTeam, Recipient};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

/// Rejects another team's campaign as missing, not as forbidden.
///
/// `{campaign}` is a route binding, so it resolves any campaign id. Without this check the
/// validation below would answer for another team's campaign: a redirect back with an error when it
/// is running, and another answer when it is not. That difference is a tenancy oracle over another
/// team's state, so a foreign id has to fail exactly like a nonexistent one. Rules run after this,
/// so nothing about the campaign is revealed before it.
async fn authorize_campaign(request: &Request) -> laravel::Result<bool> {
    let team: CurrentTeam = request.model("current_team").await?;
    let campaign: Campaign = request.model("campaign").await?;

    campaign.in_team(&team)?;

    request.authenticated().await
}

/// The ids in a submitted list, with an error for each entry that is not a whole number.
fn integers(field: &str, values: &[Value], errors: &mut InvalidInput) -> Vec<(usize, i64)> {
    let mut ids = Vec::new();

    for (index, value) in values.iter().enumerate() {
        let id = match value {
            Value::Number(number) => number.as_i64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        };

        match id {
            Some(id) => ids.push((index, id)),
            None => {
                errors.add(
                    format!("{field}.{index}"),
                    format!("The {field}.{index} field must be an integer."),
                );
            }
        }
    }

    ids
}

#[laravel::input]
pub struct RecipientsInput {
    #[validate(max_items(100000))]
    pub contacts: Option<Vec<Value>>,
    pub lists: Option<Vec<Value>>,
    pub idle_only: Option<bool>,
}

impl ValidatesRequest for RecipientsInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_campaign(request).await
    }
}

pub async fn store(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Valid(input): Valid<RecipientsInput>,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;
    let mut errors = InvalidInput::new();

    let contacts = input.contacts.unwrap_or_default();
    let lists = input.lists.unwrap_or_default();

    if contacts.is_empty() && lists.is_empty() {
        errors.add("contacts", "Select at least one contact or list.");
    }

    // Every submitted contact is checked in one query, and each missing id is reported under its own
    // index. Entries that are not integers keep that error alone.
    let contact_ids = integers("contacts", &contacts, &mut errors);
    let existing: Vec<i64> = Contact::query()
        .filter(
            Contact::for_team(team.id) & Contact::id.is_in(contact_ids.iter().map(|(_, id)| *id).collect::<Vec<_>>()),
        )
        .pluck(Contact::id)
        .await?;

    for (index, id) in &contact_ids {
        if !existing.contains(id) {
            errors.add(
                format!("contacts.{index}"),
                format!("The selected contacts.{index} is invalid."),
            );
        }
    }

    let list_ids = integers("lists", &lists, &mut errors);
    let existing_lists: Vec<i64> = ContactList::query()
        .filter(
            ContactList::for_team(team.id)
                & ContactList::id.is_in(list_ids.iter().map(|(_, id)| *id).collect::<Vec<_>>()),
        )
        .pluck(ContactList::id)
        .await?;

    for (index, id) in &list_ids {
        if !existing_lists.contains(id) {
            errors.add(
                format!("lists.{index}"),
                format!("The selected lists.{index} is invalid."),
            );
        }
    }

    // Sent by the contacts grid's "Add to campaign" dialog, which only offers Draft and Stopped
    // campaigns. This closes the window between the dialog's partial reload and the POST: another
    // member can start the campaign in between.
    if input.idle_only.unwrap_or(false) && !matches!(campaign.status, CampaignStatus::Draft | CampaignStatus::Stopped) {
        errors.add(
            "campaign",
            "That campaign has started and can no longer receive contacts.",
        );
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    abort_if_archived(&campaign)?;

    let (created, skipped) = add_recipients(
        &campaign,
        &contact_ids.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
        &list_ids.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
    )
    .await?;

    let mut message = match created {
        0 => "No new recipients added.".to_owned(),
        1 => "1 recipient added.".to_owned(),
        count => format!("{count} recipients added."),
    };

    if skipped > 0 {
        message.push_str(&format!(
            " {skipped} skipped (unsubscribed, bounced, do-not-contact, on the suppression list or already in the campaign)."
        ));
    }

    toast::flash(if created > 0 { "success" } else { "info" }, message)?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    recipient: Recipient,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;

    laravel::abort_unless(recipient.campaign_id == campaign.id, 404)?;
    abort_if_archived(&campaign)?;

    remove_recipient(recipient).await?;

    toast::success("Recipient removed.")?;

    Ok(Redirect::back())
}

#[laravel::input]
pub struct BulkDestroyInput {
    #[validate(required, max_items(100000))]
    pub recipients: Vec<Value>,
}

impl ValidatesRequest for BulkDestroyInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_campaign(request).await
    }
}

pub async fn bulk_destroy(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Valid(input): Valid<BulkDestroyInput>,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;
    let mut errors = InvalidInput::new();

    let ids = integers("recipients", &input.recipients, &mut errors);
    let existing: Vec<i64> = Recipient::query()
        .filter(
            Recipient::campaign_id.eq(campaign.id)
                & Recipient::id.is_in(ids.iter().map(|(_, id)| *id).collect::<Vec<_>>()),
        )
        .pluck(Recipient::id)
        .await?;

    for (index, id) in &ids {
        if !existing.contains(id) {
            errors.add(
                format!("recipients.{index}"),
                format!("The selected recipients.{index} is invalid."),
            );
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    abort_if_archived(&campaign)?;

    remove_recipients(&campaign, &ids.iter().map(|(_, id)| *id).collect::<Vec<_>>()).await?;

    toast::success("Recipients removed.")?;

    Ok(Redirect::back())
}
