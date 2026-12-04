use std::collections::{BTreeMap, BTreeSet};

use laravel::db::{self, Condition};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::Timestamp;
use laravel::validation::{Rule, Rules, Sometimes, ValidatesRequest, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::campaigns::{
    CampaignData, archive_campaign, create_campaign, delete_campaign, duplicate_campaign, start_campaign,
    stop_campaign, update_campaign,
};
use crate::models::{
    Campaign, CampaignSettings, CampaignStatus, CampaignStep, Contact, ContactIdentity, ContactIdentityType,
    ContactList, ContactStatus, CurrentTeam, EmailStatus, EmailTemplate, MailerConnection,
    MailerConnectionDisplayStatus, Recipient, RecipientStatus, Signature, User,
};
use crate::support::merge_fields;
use crate::support::scoped::TeamScoped;
use crate::support::toast;

const PER_PAGE: u64 = 25;

const STATUSES: [CampaignStatus; 5] = [
    CampaignStatus::Draft,
    CampaignStatus::Active,
    CampaignStatus::Stopped,
    CampaignStatus::Completed,
    CampaignStatus::Archived,
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(255))]
    pub q: Option<String>,
    pub status: Option<CampaignStatus>,
}

#[laravel::query]
pub struct ShowQuery {
    #[validate(max_length(255))]
    pub recipients_q: Option<String>,
}

#[derive(Serialize)]
struct CampaignSummary {
    id: i64,
    name: String,
    status: CampaignStatus,
    status_label: &'static str,
    steps_count: i64,
    recipients_count: i64,
    started_at: Option<Timestamp>,
    created_at: Option<Timestamp>,
}

pub async fn index(Bound(team): Bound<CurrentTeam>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let filters = Filters {
        q: filters.q.map(|q| q.trim().to_owned()).filter(|q| !q.is_empty()),
        status: filters.status,
    };

    let campaigns = Campaign::query()
        .filter(Campaign::for_team(team.id))
        .filter(filters.q.as_deref().map(|search| Campaign::name.contains(search)))
        .filter(filters.status.map(|status| Campaign::status.eq(status)))
        .with_count((Campaign::steps, Campaign::recipients))
        .order_by(Campaign::created_at.desc())
        .order_by(Campaign::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string()
        .map(|campaign| CampaignSummary {
            id: campaign.id,
            name: campaign.name.clone(),
            status: campaign.status,
            status_label: campaign.status.label(),
            steps_count: campaign.steps.count() as i64,
            recipients_count: campaign.recipients.count() as i64,
            started_at: campaign.started_at,
            created_at: campaign.created_at,
        });

    Ok(inertia::render(
        "campaigns/index",
        props! {
            campaigns,
            filters,
            statuses => statuses(),
            can => json!({ "create": true }),
            mailerConnections => mailer_options(team.id).await?,
        },
    ))
}

fn statuses() -> Vec<Value> {
    STATUSES
        .iter()
        .map(|status| json!({ "value": status, "label": status.label() }))
        .collect()
}

async fn mailer_options(team_id: i64) -> laravel::Result<Vec<Value>> {
    Ok(MailerConnection::query()
        .filter(MailerConnection::team_id.eq(team_id))
        .order_by(MailerConnection::name)
        .get()
        .await?
        .iter()
        .map(MailerConnection::option_payload)
        .collect())
}

#[laravel::input]
pub struct CampaignInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, timezone)]
    pub timezone: String,
    pub mailer_connection_id: Sometimes<Option<i64>>,
    pub settings: Sometimes<SettingsInput>,
}

#[laravel::input]
pub struct SettingsInput {
    #[validate(required, min_items(1), distinct, each(min_value(1), max_value(7)))]
    pub sending_days: Vec<i64>,
    #[validate(required, min_value(0), max_value(23))]
    pub sending_hour_from: i64,
    #[validate(required, min_value(0), max_value(23))]
    pub sending_hour_to: i64,
    pub open_tracking: Sometimes<bool>,
    pub link_tracking: Sometimes<bool>,
}

impl ValidatesRequest for CampaignInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;

        Ok(rules.field(
            "mailer_connection_id",
            [Rule::exists(MailerConnection::id).filter(MailerConnection::team_id.eq(team.id))],
        ))
    }
}

impl CampaignInput {
    /// The campaign data, with the sending window checked the way the PHP request did after its
    /// rules: the last send hour must be later than the first, unless both are midnight.
    fn data(self) -> laravel::Result<CampaignData> {
        let settings = match self.settings.present() {
            None => None,
            Some(settings) => {
                if !CampaignSettings::is_valid_hour_range(
                    settings.sending_hour_from as u8,
                    settings.sending_hour_to as u8,
                ) {
                    invalid!("settings.sending_hour_to" => "The last send hour must be later than the first, or both 00:00 for no restriction.");
                }

                let defaults = CampaignSettings::default();

                Some(CampaignSettings::from_value(Some(&json!({
                    "sending_days": settings.sending_days,
                    "sending_hour_from": settings.sending_hour_from,
                    "sending_hour_to": settings.sending_hour_to,
                    "open_tracking": settings.open_tracking.present().copied().unwrap_or(defaults.open_tracking),
                    "link_tracking": settings.link_tracking.present().copied().unwrap_or(defaults.link_tracking),
                }))))
            }
        };

        Ok(CampaignData {
            name: self.name,
            timezone: self.timezone,
            mailer_connection_id: self.mailer_connection_id.present().copied(),
            settings,
        })
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<CampaignInput>,
) -> laravel::Result<Redirect> {
    let campaign = create_campaign(&team, &user, input.data()?).await?;

    toast::success("Campaign created.")?;

    Ok(redirect!(show, team.slug.as_str(), &campaign))
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Valid(input): Valid<CampaignInput>,
) -> laravel::Result<Redirect> {
    let mut campaign = campaign.in_team(&team)?;

    abort_if_archived(&campaign)?;

    update_campaign(&mut campaign, input.data()?).await?;

    toast::success("Campaign updated.")?;

    Ok(redirect!(show, team.slug.as_str(), &campaign))
}

/// The campaign policy's `update`: an archived campaign is read-only.
pub fn abort_if_archived(campaign: &Campaign) -> laravel::Result<()> {
    laravel::abort_unless(campaign.status != CampaignStatus::Archived, 403)
}

pub async fn destroy(Bound(team): Bound<CurrentTeam>, campaign: Campaign) -> laravel::Result<Redirect> {
    delete_campaign(campaign.in_team(&team)?).await?;

    toast::success("Campaign deleted.")?;

    Ok(redirect!(index, team.slug.as_str()))
}

pub async fn start(Bound(team): Bound<CurrentTeam>, campaign: Campaign) -> laravel::Result<Redirect> {
    let mut campaign = campaign.in_team(&team)?;
    let resuming = campaign.status == CampaignStatus::Stopped;

    start_campaign(&mut campaign).await?;

    toast::success(if resuming {
        "Campaign resumed."
    } else {
        "Campaign started."
    })?;

    Ok(Redirect::back())
}

pub async fn stop(Bound(team): Bound<CurrentTeam>, campaign: Campaign) -> laravel::Result<Redirect> {
    let mut campaign = campaign.in_team(&team)?;

    stop_campaign(&mut campaign).await?;

    toast::success("Campaign stopped.")?;

    Ok(Redirect::back())
}

pub async fn archive(Bound(team): Bound<CurrentTeam>, campaign: Campaign) -> laravel::Result<Redirect> {
    let mut campaign = campaign.in_team(&team)?;

    archive_campaign(&mut campaign).await?;

    toast::success("Campaign archived.")?;

    Ok(Redirect::back())
}

pub async fn duplicate(Bound(team): Bound<CurrentTeam>, campaign: Campaign) -> laravel::Result<Redirect> {
    let copy = duplicate_campaign(&campaign.in_team(&team)?).await?;

    toast::success("Campaign duplicated.")?;

    Ok(redirect!(show, team.slug.as_str(), &copy))
}

pub async fn show(
    Authenticated(_user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Query(query): Query<ShowQuery>,
) -> laravel::Result<Page> {
    let campaign = campaign.in_team(&team)?;
    let steps = campaign.ordered_steps().await?;
    let connection = match campaign.mailer_connection_id {
        Some(id) => MailerConnection::find(id).await?,
        None => None,
    };

    let history_steps: Vec<i64> = db::table("campaign_emails")
        .select(["campaign_step_id"])
        .distinct()
        .filter(
            db::col("campaign_id").eq(campaign.id)
                & db::col("status").is_not_in([EmailStatus::Pending.label(), EmailStatus::Scheduled.label()]),
        )
        .pluck("campaign_step_id")
        .await?;
    let with_history: BTreeSet<i64> = history_steps.into_iter().collect();

    let search = query
        .recipients_q
        .map(|q| q.trim().to_owned())
        .filter(|q| !q.is_empty());

    let recipients_query = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .filter(search.as_deref().map(|search| recipient_search(team.id, search)));

    let recipients = recipients_query
        .order_by(Recipient::created_at.desc())
        .order_by(Recipient::id.desc())
        .paginate(PER_PAGE)
        .page_name("recipients_page")
        .await?
        .with_query_string();

    // One grouped query for the page's recipients rather than one per row.
    let recipient_ids: Vec<i64> = recipients.items().iter().map(|recipient| recipient.id).collect();
    let engagement = recipient_engagement(campaign.id, &recipient_ids).await?;

    // Deleting a contact leaves its recipient rows behind, so the page resolves the contacts itself,
    // soft-deleted ones included, and scopes them to the team: a recipient row for a foreign contact
    // would otherwise leak its name and email here.
    let contact_ids: Vec<i64> = recipients
        .items()
        .iter()
        .map(|recipient| recipient.contact_id)
        .collect();
    let contacts: BTreeMap<i64, (Contact, Option<String>)> = {
        let found = Contact::query()
            .filter(Contact::team_id.eq(team.id) & Contact::id.is_in(contact_ids))
            .get()
            .await?;
        let ids: Vec<i64> = found.iter().map(|contact| contact.id).collect();
        let mut emails = Contact::emails_of(&ids).await?;

        found
            .into_iter()
            .map(|contact| {
                let email = emails.remove(&contact.id);
                (contact.id, (contact, email))
            })
            .collect()
    };

    let recipients = recipients.map(|recipient| {
        recipient_row(
            &recipient,
            contacts.get(&recipient.contact_id),
            engagement.get(&recipient.id).copied().unwrap_or_default(),
        )
    });

    let in_campaign = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .select_column(Recipient::contact_id);

    let available = Contact::query()
        .filter(Contact::for_team(team.id) & Contact::id.is_not_in(in_campaign))
        .order_by(Contact::name)
        .limit(200)
        .get()
        .await?;
    let available_ids: Vec<i64> = available.iter().map(|contact| contact.id).collect();
    let mut available_emails = Contact::emails_of(&available_ids).await?;
    let available_contacts: Vec<Value> = available
        .into_iter()
        .map(|contact| {
            json!({
                "id": contact.id,
                "name": contact.name,
                "email": available_emails.remove(&contact.id),
            })
        })
        .collect();

    let lists = ContactList::query()
        .filter(ContactList::for_team(team.id))
        .with_count(ContactList::contacts.query(|contacts| contacts.filter(Contact::deleted_at.is_null())))
        .order_by(ContactList::name)
        .get()
        .await?
        .into_iter()
        .map(|list| json!({ "id": list.id, "name": list.name, "contacts_count": list.contacts.count() }))
        .collect::<Vec<_>>();

    let templates = EmailTemplate::query()
        .filter(EmailTemplate::for_team(team.id))
        .order_by(EmailTemplate::name)
        .get()
        .await?
        .into_iter()
        .map(|template| {
            json!({ "id": template.id, "name": template.name, "subject": template.subject, "body": template.body })
        })
        .collect::<Vec<_>>();

    let signatures = Signature::query()
        .filter(Signature::for_team(team.id))
        .order_by(Signature::is_default.desc())
        .order_by(Signature::name)
        .get()
        .await?
        .into_iter()
        .map(|signature| {
            json!({
                "id": signature.id,
                "name": signature.name,
                "body": signature.body,
                "is_default": signature.is_default,
            })
        })
        .collect::<Vec<_>>();

    let step_metrics = step_metrics(campaign.id).await?;
    let do_not_contact = do_not_contact_recipients(campaign.id).await?;
    let recipients_count = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .count()
        .await?;

    let steps_payload = steps
        .iter()
        .map(|step| {
            json!({
                "id": step.id,
                "sequence": step.sequence,
                "subject": step.subject,
                "body": step.body,
                "day": step.day,
                "time": step.time.map(|time| format!("{:02}:{:02}:{:02}", time.hour(), time.minute(), time.second())),
                "is_threaded": step.is_threaded,
                "setting": step.setting,
                "can_delete": !with_history.contains(&step.id),
                "metrics": step_metrics.get(&step.id).cloned().unwrap_or_else(|| json!({
                    "sent": 0, "opened": 0, "replied": 0, "opened_rate": null, "replied_rate": null,
                })),
            })
        })
        .collect::<Vec<_>>();

    let totals = email_totals(campaign.id).await?;

    let stats = json!({
        "steps_count": steps.len(),
        "recipients_count": recipients_count,
        "emails_sent": totals.sent,
        "emails_failed": totals.failed,
        "opened": totals.opened,
        "clicked": clicked(campaign.id).await?,
        "unsubscribed": unsubscribed(campaign.id).await?,
    });

    let start = start_state(&campaign, &steps, connection.as_ref(), do_not_contact);
    let archived = campaign.status == CampaignStatus::Archived;

    Ok(inertia::render(
        "campaigns/show",
        props! {
            campaign => json!({
                "id": campaign.id,
                "name": campaign.name,
                "status": campaign.status,
                "status_label": campaign.status.label(),
                "timezone": campaign.timezone,
                "settings": campaign.campaign_settings(),
                "mailer_connection_id": campaign.mailer_connection_id,
                "started_at": campaign.started_at,
                "interrupted_reason": campaign.interrupted_reason,
                "created_at": campaign.created_at,
                "updated_at": campaign.updated_at,
            }),
            connection => connection_summary(connection.as_ref()),
            steps => steps_payload,
            stats,
            recipients,
            recipientsSearch => search,
            start,
            availableContacts => available_contacts,
            lists,
            templates,
            signatures,
            placeholders => merge_fields::for_team(team.id).await?,
            can => json!({
                "update": !archived,
                "delete": true,
                "start": true,
                "stop": true,
                "archive": true,
                "duplicate": true,
            }),
            mailerConnections => mailer_options(team.id).await?,
        },
    ))
}

/// The recipients whose contact, within the team, matches the search by name or email.
///
/// Grouped, so the OR cannot escape the team predicate: the search is not an existence oracle for
/// another team's contacts.
fn recipient_search(team_id: i64, search: &str) -> Condition {
    Recipient::contact.exists_where(
        Contact::team_id.eq(team_id)
            & (Contact::name.contains(search)
                | Contact::identities.exists_where(
                    ContactIdentity::identity_type.eq(ContactIdentityType::Email)
                        & ContactIdentity::normalized_value.contains(search),
                )),
    )
}

/// The campaign's own connection as the detail page shows it. The settings hold the passwords, so
/// only the sender address leaves here.
fn connection_summary(connection: Option<&MailerConnection>) -> Option<Value> {
    let connection = connection?;
    let mut payload = connection.option_payload();

    payload["from_email"] = ["from_email", "email"]
        .iter()
        .filter_map(|key| connection.setting(key))
        .next()
        .map_or(Value::Null, Value::String);

    Some(payload)
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// Sent, opened and replied counts per step. `sent` counts dispatched emails only, so an opened or
/// replied email is always a subset of it and the percentages cannot exceed 100.
async fn step_metrics(campaign_id: i64) -> laravel::Result<BTreeMap<i64, Value>> {
    #[derive(db::FromRow)]
    struct Row {
        campaign_step_id: i64,
        sent_count: i64,
        opened_count: i64,
        replied_count: i64,
    }

    let rows = db::query!(
        "SELECT campaign_step_id,
            count(case when dispatched_at is not null then 1 end) as sent_count,
            count(case when opened_at is not null then 1 end) as opened_count,
            count(case when replied_at is not null then 1 end) as replied_count
        FROM campaign_emails WHERE campaign_id = {campaign_id} GROUP BY campaign_step_id"
    )
    .select_as::<Row>()
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let rate = |part: i64| (row.sent_count > 0).then(|| round1(part as f64 / row.sent_count as f64 * 100.0));

            (
                row.campaign_step_id,
                json!({
                    "sent": row.sent_count,
                    "opened": row.opened_count,
                    "replied": row.replied_count,
                    "opened_rate": rate(row.opened_count),
                    "replied_rate": rate(row.replied_count),
                }),
            )
        })
        .collect())
}

#[derive(Clone, Copy, Default)]
struct Engagement {
    sent: i64,
    opened: i64,
    replied: i64,
    bounced: i64,
}

/// Dispatched, opened, replied and bounced counts for the given recipients.
async fn recipient_engagement(campaign_id: i64, recipient_ids: &[i64]) -> laravel::Result<BTreeMap<i64, Engagement>> {
    let mut engagement: BTreeMap<i64, Engagement> = BTreeMap::new();

    if recipient_ids.is_empty() {
        return Ok(engagement);
    }

    let bounced = EmailStatus::Bounced.label();
    let rows: Vec<(i64, i64, i64, i64, i64)> = db::table("campaign_emails")
        .select([
            db::col("recipient_id").alias("recipient_id"),
            db::raw!("count(case when dispatched_at is not null then 1 end)").alias("sent"),
            db::raw!("count(case when opened_at is not null then 1 end)").alias("opened"),
            db::raw!("count(case when replied_at is not null then 1 end)").alias("replied"),
            db::raw!("count(case when status = {bounced} then 1 end)").alias("bounced"),
        ])
        .filter(db::col("campaign_id").eq(campaign_id) & db::col("recipient_id").is_in(recipient_ids.to_vec()))
        .group_by(["recipient_id"])
        .get()
        .await?;

    for (recipient_id, sent, opened, replied, bounced) in rows {
        engagement.insert(
            recipient_id,
            Engagement {
                sent,
                opened,
                replied,
                bounced,
            },
        );
    }

    Ok(engagement)
}

#[derive(db::FromRow)]
struct EmailTotals {
    sent: i64,
    failed: i64,
    opened: i64,
}

/// The campaign's sent, failed and opened email counts in one pass over its emails.
async fn email_totals(campaign_id: i64) -> laravel::Result<EmailTotals> {
    let failed = EmailStatus::Failed.label();

    let totals = db::query!(
        "SELECT
            count(case when dispatched_at is not null then 1 end) as sent,
            count(case when status = {failed} then 1 end) as failed,
            count(case when opened_at is not null then 1 end) as opened
        FROM campaign_emails WHERE campaign_id = {campaign_id}"
    )
    .select_as::<EmailTotals>()
    .await?
    .into_iter()
    .next();

    Ok(totals.unwrap_or(EmailTotals {
        sent: 0,
        failed: 0,
        opened: 0,
    }))
}

/// Counts the campaign's recipients whose contact is flagged do-not-contact.
///
/// This follows the app's own definition rather than the status column alone: a contact with only
/// `do_not_contact_at` set is blocked too, and the contact page reports "Do not contact" from that
/// column. Soft-deleted contacts are excluded, as everywhere else.
async fn do_not_contact_recipients(campaign_id: i64) -> laravel::Result<i64> {
    let status = ContactStatus::DoNotContact.value();

    Ok(db::query!(
        "SELECT COUNT(*) FROM recipients JOIN contacts ON contacts.id = recipients.contact_id
        WHERE recipients.campaign_id = {campaign_id} AND contacts.deleted_at IS NULL
        AND (contacts.status = {status} OR contacts.do_not_contact_at IS NOT NULL)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

async fn clicked(campaign_id: i64) -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT COUNT(DISTINCT campaign_email_id) FROM link_clicks
        WHERE campaign_email_id IN (SELECT id FROM campaign_emails WHERE campaign_id = {campaign_id})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

async fn unsubscribed(campaign_id: i64) -> laravel::Result<i64> {
    Ok(
        db::query!("SELECT COUNT(*) FROM unsubscribes WHERE campaign_id = {campaign_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0),
    )
}

/// A recipient row, deriving the board's status vocabulary from data.
///
/// `RecipientStatus` cannot express the board's Contacted / Opened / Not contacted split; the
/// campaign's own emails can. Terminal recipient states win over engagement, so a replied contact
/// never reads as merely opened.
fn recipient_row(recipient: &Recipient, contact: Option<&(Contact, Option<String>)>, engagement: Engagement) -> Value {
    let (display_status, display_label) = match recipient.status {
        _ if engagement.replied > 0 => ("replied", "Replied"),
        RecipientStatus::Replied => ("replied", "Replied"),
        _ if engagement.bounced > 0 => ("bounced", "Bounced"),
        RecipientStatus::Bounced => ("bounced", "Bounced"),
        RecipientStatus::Unsubscribed => ("unsubscribed", "Unsubscribed"),
        _ if engagement.opened > 0 => ("opened", "Opened"),
        _ if engagement.sent > 0 => ("contacted", "Contacted"),
        RecipientStatus::Error => ("error", "Error"),
        RecipientStatus::Paused => ("paused", "Paused"),
        RecipientStatus::Archived => ("archived", "Archived"),
        RecipientStatus::Completed => ("completed", "Completed"),
        _ => ("not_contacted", "Not contacted"),
    };

    json!({
        "id": recipient.id,
        "contact_id": recipient.contact_id,
        "name": contact.map_or("Deleted contact", |(contact, _)| contact.name.as_str()),
        "email": contact.and_then(|(_, email)| email.clone()),
        "status": recipient.status,
        "status_label": recipient.status.label(),
        "display_status": display_status,
        "display_status_label": display_label,
        "created_at": recipient.created_at,
    })
}

/// Why the campaign cannot be started, and what will be skipped.
///
/// Every reason comes from stored state. Only Draft and Stopped campaigns can be started, so only
/// they report reasons. `blocking` reasons disable Start. The do-not-contact line is a warning:
/// those recipients are suppressed at send time, not a reason to refuse. An empty recipient list is
/// deliberately not a blocker, because the scheduler supports recipients joining a running campaign.
fn start_state(
    campaign: &Campaign,
    steps: &[CampaignStep],
    connection: Option<&MailerConnection>,
    do_not_contact: i64,
) -> Value {
    if !matches!(campaign.status, CampaignStatus::Draft | CampaignStatus::Stopped) {
        return json!({ "blocked": false, "reasons": [] });
    }

    let reason = |kind: &str, message: String, step: Option<&CampaignStep>, blocking: bool| {
        json!({
            "type": kind,
            "message": message,
            "blocking": blocking,
            "step_id": step.map(|step| step.id),
            "step_sequence": step.map(|step| step.sequence),
        })
    };

    let mut reasons = Vec::new();

    if steps.is_empty() {
        reasons.push(reason(
            "steps",
            "This campaign has no steps yet.".to_owned(),
            None,
            true,
        ));
    }

    for step in steps.iter().filter(|step| step.subject.trim().is_empty()) {
        reasons.push(reason(
            "step",
            format!(
                "Step {} (Day {}) has an empty subject",
                step.sequence,
                step.day.unwrap_or(0)
            ),
            Some(step),
            true,
        ));
    }

    match connection {
        None => reasons.push(reason(
            "connection",
            "This campaign has no sending connection.".to_owned(),
            None,
            true,
        )),
        Some(connection) => match connection.display_status() {
            MailerConnectionDisplayStatus::Verified => {}
            MailerConnectionDisplayStatus::Failed => reasons.push(reason(
                "connection",
                format!("The sending connection \"{}\" failed verification", connection.name),
                None,
                true,
            )),
            status => reasons.push(reason(
                "connection",
                format!(
                    "The sending connection \"{}\" is {}",
                    connection.name,
                    status.label().to_lowercase()
                ),
                None,
                true,
            )),
        },
    }

    if do_not_contact > 0 {
        let message = if do_not_contact == 1 {
            "1 recipient is marked Do not contact and will be skipped".to_owned()
        } else {
            format!("{do_not_contact} recipients are marked Do not contact and will be skipped")
        };

        reasons.push(reason("do_not_contact", message, None, false));
    }

    let blocked = reasons.iter().any(|reason| reason["blocking"] == true);

    json!({ "blocked": blocked, "reasons": reasons })
}
