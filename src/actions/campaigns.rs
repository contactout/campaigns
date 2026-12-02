//! The campaign actions the handlers share, as the PHP `Actions/Campaigns` did.
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Map, Value};

use crate::jobs::SeedCampaignEmails;
use crate::models::{
    Campaign, CampaignEmail, CampaignSettings, CampaignStatus, CampaignStep, Contact, ContactList, EmailStatus,
    MailerConnection, Recipient, RecipientStatus, Team, User,
};
use crate::services::mail::{CampaignStepScheduler, SendingWindow};
use crate::support::suppression;

/// The key a send job leaves in an email's `data` while it waits for an inactive connection.
pub const DEFERRED_FOR_CONNECTION: &str = "deferred_for_connection";

/// How often the transactions that take the campaign row lock retry, as the scheduler's do.
const TRANSACTION_ATTEMPTS: u32 = 5;

/// Contacts checked and inserted per query, keeping bindings under driver limits.
const CHUNK: usize = 500;

/// What the campaign form submits. `mailer_connection_id` is `None` when the request left it out,
/// which an update takes to mean "keep the connection".
#[derive(Clone, Debug)]
pub struct CampaignData {
    pub name: String,
    pub timezone: String,
    pub mailer_connection_id: Option<Option<i64>>,
    pub settings: Option<CampaignSettings>,
}

pub async fn create_campaign(team: &Team, user: &User, data: CampaignData) -> laravel::Result<Campaign> {
    create!(Campaign {
        team_id: team.id,
        user_id: Some(user.id),
        name: data.name,
        status: CampaignStatus::Draft,
        timezone: data.timezone,
        mailer_connection_id: data.mailer_connection_id.flatten(),
    })
    .await
}

/// Updates the campaign.
///
/// Unsent emails send through the campaign's connection, so moving the campaign to another
/// connection moves them with it (see [`repoint_unsent_emails`]). Clearing the connection leaves
/// them where they are: there is nothing to move them to, and failing the whole queue on an edit
/// would lose it.
///
/// The campaign row is locked like the scheduler does when it schedules a next step, so a next step
/// is scheduled either before the switch, and then moved by it, or after it on the new connection.
pub async fn update_campaign(campaign: &mut Campaign, data: CampaignData) -> laravel::Result<()> {
    let id = campaign.id;
    let before = campaign.mailer_connection_id;

    let updated = db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async |_| {
        Campaign::query()
            .filter(Campaign::id.eq(id))
            .lock_for_update()
            .first()
            .await?;

        let mut update = Campaign::find_or_fail(id).await?;
        let mut builder = update.update().name(data.name.clone()).timezone(data.timezone.clone());

        if let Some(settings) = &data.settings {
            builder = builder.settings(Some(settings.to_value()));
        }

        if let Some(connection_id) = data.mailer_connection_id {
            builder = builder.mailer_connection_id(connection_id);
        }

        builder.await?;

        if update.mailer_connection_id != before && update.mailer_connection_id.is_some() {
            repoint_unsent_emails(&update).await?;
        }

        Ok(update)
    })
    .await?;

    *campaign = updated;

    Ok(())
}

/// Moves the campaign's unsent emails onto its current connection.
///
/// Emails held back for an inactive connection are no longer waiting on it, so their deferral flag
/// is cleared and they are brought forward to the next moment the sending window allows, as on
/// reactivation (see [`resume_deferred_emails`]).
async fn repoint_unsent_emails(campaign: &Campaign) -> laravel::Result<()> {
    let unsent = || {
        CampaignEmail::campaign_id.eq(campaign.id)
            & CampaignEmail::status.is_in([EmailStatus::Pending, EmailStatus::Scheduled])
    };

    CampaignEmail::query()
        .filter(unsent())
        .update()
        .mailer_connection_id(campaign.mailer_connection_id)
        .await?;

    let deferred = CampaignEmail::query()
        .filter(unsent() & CampaignEmail::data.is_not_null())
        .get()
        .await?
        .into_iter()
        .filter(|email| is_deferred(email, None));

    reschedule(deferred).await?;

    Ok(())
}

fn is_deferred(email: &CampaignEmail, connection_id: Option<i64>) -> bool {
    let Some(value) = email.data.as_ref().and_then(|data| data.get(DEFERRED_FOR_CONNECTION)) else {
        return false;
    };

    match connection_id {
        Some(id) => value.as_i64() == Some(id),
        None => !value.is_null(),
    }
}

/// Clears each email's deferral flag and brings it forward to the next moment its campaign's
/// sending window allows from now.
async fn reschedule(emails: impl IntoIterator<Item = CampaignEmail>) -> laravel::Result<u64> {
    let mut count = 0;

    for mut email in emails {
        let campaign = Campaign::find_or_fail(email.campaign_id).await?;
        let recipient = Recipient::find(email.recipient_id).await?;

        let mut data = match email.data.take() {
            Some(Value::Object(data)) => data,
            _ => Map::new(),
        };
        data.remove(DEFERRED_FOR_CONNECTION);

        let timezone = CampaignStepScheduler::timezone_for(&campaign, recipient.as_ref());
        let scheduled_at =
            SendingWindow.next_allowed_at(laravel::now().timestamp(), &timezone, &campaign.campaign_settings());

        email
            .update()
            .data(Some(Value::Object(data)))
            .scheduled_at(Some(scheduled_at))
            .await?;

        count += 1;
    }

    Ok(count)
}

/// Brings forward the emails held back while the connection was inactive, returning how many.
pub async fn resume_deferred_emails(connection: &MailerConnection) -> laravel::Result<u64> {
    let deferred = CampaignEmail::query()
        .filter(CampaignEmail::status.eq(EmailStatus::Scheduled) & CampaignEmail::data.is_not_null())
        .get()
        .await?
        .into_iter()
        .filter(|email| is_deferred(email, Some(connection.id)));

    reschedule(deferred).await
}

pub async fn delete_campaign(campaign: Campaign) -> laravel::Result<()> {
    campaign.delete().await
}

pub async fn archive_campaign(campaign: &mut Campaign) -> laravel::Result<()> {
    campaign.update().status(CampaignStatus::Archived).await?;

    Ok(())
}

/// Starts (or restarts) the campaign and queues its first-step emails.
pub async fn start_campaign(campaign: &mut Campaign) -> laravel::Result<()> {
    if !campaign.can_be_started().await? {
        invalid!(campaign => "Campaign needs at least one step before it can be started.");
    }

    // The original start is kept on a restart: every step's `day` is counted from it, so moving it
    // would push the rest of the sequence back by however long the campaign was stopped.
    let started_at = campaign.started_at.unwrap_or_else(|| laravel::now().timestamp());

    campaign
        .update()
        .status(CampaignStatus::Active)
        .started_at(Some(started_at))
        .await?;

    SeedCampaignEmails {
        campaign: campaign.clone(),
    }
    .dispatch()
    .await?;

    Ok(())
}

pub async fn stop_campaign(campaign: &mut Campaign) -> laravel::Result<()> {
    if campaign.status != CampaignStatus::Active {
        invalid!(campaign => "Only active campaigns can be stopped.");
    }

    campaign.update().status(CampaignStatus::Stopped).await?;

    Ok(())
}

/// Duplicates the campaign and its steps as a fresh draft.
pub async fn duplicate_campaign(campaign: &Campaign) -> laravel::Result<Campaign> {
    let steps = campaign.ordered_steps().await?;

    db::transaction(async |_| {
        let copy = create!(Campaign {
            team_id: campaign.team_id,
            user_id: campaign.user_id,
            name: format!("Copy of {}", campaign.name),
            status: CampaignStatus::Draft,
            timezone: campaign.timezone.clone(),
            mailer_connection_id: campaign.mailer_connection_id,
            settings: campaign.settings.clone(),
        })
        .await?;

        for (index, step) in steps.iter().enumerate() {
            create!(CampaignStep {
                campaign_id: copy.id,
                sequence: index as i64 + 1,
                subject: step.subject.clone(),
                body: step.body.clone(),
                day: step.day,
                time: step.time,
                is_threaded: step.is_threaded,
                setting: step.setting.clone(),
            })
            .await?;
        }

        Ok(copy)
    })
    .await
}

/// Adds the given contacts and list contacts as recipients of the campaign, returning how many
/// unique contacts were added and skipped.
///
/// Contacts that are already recipients of the campaign, or that the team's suppression list rules
/// out, are skipped. The source is recorded as "manual" whenever explicit contacts were provided,
/// otherwise "list".
///
/// Adding recipients to a running campaign queues their first step; a draft or stopped campaign
/// keeps them queued for its next start.
pub async fn add_recipients(
    campaign: &Campaign,
    contact_ids: &[i64],
    list_ids: &[i64],
) -> laravel::Result<(usize, usize)> {
    let (created, skipped) = db::transaction(async |_| {
        let mut candidates = unique(contact_ids.iter().copied());
        candidates.extend(contact_ids_for_lists(&unique(list_ids.iter().copied())).await?);
        let candidates = unique(candidates);

        if candidates.is_empty() {
            return Ok((0, 0));
        }

        let source = if contact_ids.is_empty() { "list" } else { "manual" };
        let mut created = 0;

        for chunk in candidates.chunks(CHUNK) {
            let existing: Vec<i64> = Recipient::query()
                .filter(Recipient::campaign_id.eq(campaign.id) & Recipient::contact_id.is_in(chunk.to_vec()))
                .pluck(Recipient::contact_id)
                .await?;

            let new: Vec<i64> = chunk.iter().copied().filter(|id| !existing.contains(id)).collect();
            let suppressed = suppression::suppressed_contact_ids(campaign.team_id, &new).await?;
            let new: Vec<i64> = new.into_iter().filter(|id| !suppressed.contains(id)).collect();

            for contact_id in &new {
                create!(Recipient {
                    campaign_id: campaign.id,
                    contact_id: *contact_id,
                    timezone: Some(campaign.timezone.clone()),
                    status: RecipientStatus::Active,
                    source: Some(source.to_owned()),
                    sequence: 0,
                })
                .await?;
            }

            created += new.len();
        }

        Ok((created, candidates.len() - created))
    })
    .await?;

    if created > 0 && campaign.status == CampaignStatus::Active {
        SeedCampaignEmails {
            campaign: campaign.clone(),
        }
        .dispatch()
        .await?;
    }

    Ok((created, skipped))
}

fn unique(ids: impl IntoIterator<Item = i64>) -> Vec<i64> {
    let mut seen = Vec::new();

    for id in ids {
        if !seen.contains(&id) {
            seen.push(id);
        }
    }

    seen
}

/// The ids of the live contacts that belong to the given lists.
async fn contact_ids_for_lists(list_ids: &[i64]) -> laravel::Result<Vec<i64>> {
    if list_ids.is_empty() {
        return Ok(Vec::new());
    }

    Contact::query()
        .filter(Contact::deleted_at.is_null() & Contact::lists.exists_where(ContactList::id.is_in(list_ids.to_vec())))
        .pluck(Contact::id)
        .await
}

pub async fn remove_recipient(recipient: Recipient) -> laravel::Result<()> {
    recipient.delete().await
}

/// Removes the given recipients of the campaign, returning how many were removed.
pub async fn remove_recipients(campaign: &Campaign, recipient_ids: &[i64]) -> laravel::Result<u64> {
    let ids = unique(recipient_ids.iter().copied());

    if ids.is_empty() {
        return Ok(0);
    }

    Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id) & Recipient::id.is_in(ids))
        .delete()
        .await
}

/// What a step form submits.
#[derive(Clone, Debug)]
pub struct StepData {
    pub subject: String,
    pub body: String,
    pub day: i64,
    pub time: Option<laravel::time::civil::Time>,
    pub is_threaded: bool,
}

/// Creates a step appended to the end of the campaign's sequence, or updates the given one.
pub async fn save_step(
    campaign: &Campaign,
    data: StepData,
    step: Option<&mut CampaignStep>,
) -> laravel::Result<CampaignStep> {
    if let Some(step) = step {
        step.update()
            .subject(data.subject)
            .body(data.body)
            .day(Some(data.day))
            .time(data.time)
            .is_threaded(data.is_threaded)
            .await?;

        return Ok(step.clone());
    }

    let last: Option<i64> = CampaignStep::query()
        .filter(CampaignStep::campaign_id.eq(campaign.id))
        .max(CampaignStep::sequence)
        .await?;

    create!(CampaignStep {
        campaign_id: campaign.id,
        subject: data.subject,
        body: data.body,
        day: Some(data.day),
        time: data.time,
        is_threaded: data.is_threaded,
        sequence: last.unwrap_or(0) + 1,
    })
    .await
}

/// Deletes the step and closes the gap in the sequence.
///
/// Deleting a step cascades its emails. Emails that already went out carry the recipient's history
/// and thread ids, so a step with any is kept. A recipient whose next email was on the step would
/// otherwise never be scheduled again, so it is moved on to the following step instead.
pub async fn delete_step(step: &CampaignStep) -> laravel::Result<()> {
    db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async |_| {
        // Workers queueing a recipient's next step take the same lock, so no email can be added to
        // this step between collecting its waiting recipients and deleting it.
        Campaign::query()
            .filter(Campaign::id.eq(step.campaign_id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let campaign = Campaign::find_or_fail(step.campaign_id).await?;

        // Another deletion may have renumbered the sequence while this one waited for the lock.
        let step = CampaignStep::find_or_fail(step.id).await?;

        let has_history = CampaignEmail::query()
            .filter(
                CampaignEmail::campaign_step_id.eq(step.id)
                    & CampaignEmail::status.is_not_in([EmailStatus::Pending, EmailStatus::Scheduled]),
            )
            .exists()
            .await?;

        if has_history {
            invalid!(campaign => "This step cannot be deleted because emails have already gone out for it.");
        }

        advance_waiting_recipients(&campaign, &step).await?;

        step.clone().delete().await?;

        for (index, remaining) in campaign.ordered_steps().await?.into_iter().enumerate() {
            let sequence = index as i64 + 1;

            if remaining.sequence != sequence {
                let mut remaining = remaining;
                remaining.update().sequence(sequence).await?;
            }
        }

        Ok(())
    })
    .await
}

/// Moves recipients waiting on the step on to the step that follows it.
///
/// Recipients with no following step have finished the sequence and are completed. Recipients that
/// have left the sequence (replied, bounced, unsubscribed, ...) are not advanced.
async fn advance_waiting_recipients(campaign: &Campaign, step: &CampaignStep) -> laravel::Result<()> {
    let next_step = CampaignStep::query()
        .filter(CampaignStep::campaign_id.eq(campaign.id) & CampaignStep::sequence.gt(step.sequence))
        .order_by(CampaignStep::sequence)
        .order_by(CampaignStep::id)
        .first()
        .await?;

    let emails = CampaignEmail::query()
        .filter(CampaignEmail::campaign_step_id.eq(step.id))
        .get()
        .await?;

    for email in emails {
        let Some(mut recipient) = Recipient::find(email.recipient_id).await? else {
            continue;
        };

        if !matches!(recipient.status, RecipientStatus::Active | RecipientStatus::Pending) {
            continue;
        }

        let Some(next_step) = &next_step else {
            recipient.update().status(RecipientStatus::Completed).await?;

            continue;
        };

        CampaignEmail::first_or_create(
            CampaignEmail::recipient_id.eq(recipient.id) & CampaignEmail::campaign_step_id.eq(next_step.id),
            create!(CampaignEmail {
                campaign_id: campaign.id,
                mailer_connection_id: email.mailer_connection_id.or(campaign.mailer_connection_id),
                tracker: CampaignEmail::new_tracker(),
                status: EmailStatus::Scheduled,
                scheduled_at: Some(CampaignStepScheduler::scheduled_at_for(
                    campaign,
                    next_step,
                    Some(&recipient)
                )?),
                ..
            }),
        )
        .await?;
    }

    Ok(())
}

/// Reorders the campaign's steps to match the given id order (1..n).
pub async fn reorder_steps(campaign: &Campaign, ordered_ids: &[i64]) -> laravel::Result<()> {
    db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async |_| {
        // Shares the scheduler's lock so it never reads a partially reordered sequence, and re-reads
        // the campaign in case it started after validation.
        let locked = Campaign::query()
            .filter(Campaign::id.eq(campaign.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if locked.started_at.is_some() {
            invalid!(steps => "Steps cannot be reordered after the campaign has started.");
        }

        for (index, id) in ordered_ids.iter().enumerate() {
            CampaignStep::query()
                .filter(CampaignStep::campaign_id.eq(campaign.id) & CampaignStep::id.eq(*id))
                .update()
                .sequence(index as i64 + 1)
                .await?;
        }

        Ok(())
    })
    .await
}
