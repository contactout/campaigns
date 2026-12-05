use laravel::cache;
use laravel::db;
use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};
use laravel::url;
use serde_json::{Map, Value, json};

use super::quota::{
    is_rate_limited, next_utc_midnight, refresh_sending_window, release_send, reserve_send, spaced_until,
};
use super::{
    CampaignMailer, CampaignStepScheduler, EmailThread, MailError, OutgoingMail, PlaceholderRenderer,
    SendFailureClassifier, SendFailureType, SendingWindow, build_body,
};
use crate::http::handlers::unsubscribe;
use crate::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, ContactStatus, EmailStatus, MailerConnection,
    MailerConnectionStatus, Recipient, RecipientStatus,
};
use crate::services::oauth::iso8601;
use crate::support::suppression;

/// The key in an email's data naming the connection it is waiting on to be reactivated.
pub const DEFERRED_FOR_CONNECTION: &str = "deferred_for_connection";

const LOCK_SECONDS: i64 = 300;
const CONNECTION_DEFER_MINUTES: i64 = 60;
const TRANSIENT_RETRY_BASE_MINUTES: i64 = 15;
const TRANSIENT_RETRY_MAX_MINUTES: i64 = 360;
const MAX_SEND_ATTEMPTS: i64 = 5;
const LOCK_PREFIX: &str = "campaign-email-send:";

/// Send a scheduled campaign email through its connection.
///
/// Two workers must not send the same email, so the send takes a lock keyed on the email. An email
/// that is not due, whose campaign is not running, or whose recipient must not be contacted is left
/// alone or failed, and everything a send decides about the connection (reactivation, the daily
/// cap, spacing between sends) pushes the email back to a later time instead of failing it.
pub async fn send_email(email_id: i64, mailer: &dyn CampaignMailer) -> laravel::Result<()> {
    let lock = cache::lock(&format!("{LOCK_PREFIX}{email_id}"), LOCK_SECONDS.seconds())?;

    // Leave the email scheduled when another worker holds the lock; the next dispatch cycle picks it
    // up once that worker is done.
    if !lock.acquire().await? {
        return Ok(());
    }

    let result = send(email_id, mailer).await;

    if let Err(error) = lock.release().await {
        tracing::warn!(%error, email_id, "could not release the send lock");
    }

    result
}

/// What a send needs to know to place an email in the campaign's sending window.
struct Placement<'a> {
    campaign: &'a Campaign,
    recipient: &'a Recipient,
}

impl Placement<'_> {
    fn next_allowed_at(&self, at: Timestamp) -> Timestamp {
        SendingWindow.next_allowed_at(
            at,
            &CampaignStepScheduler::timezone_for(self.campaign, Some(self.recipient)),
            &self.campaign.campaign_settings(),
        )
    }
}

async fn send(email_id: i64, mailer: &dyn CampaignMailer) -> laravel::Result<()> {
    // Re-read the row: the job may have sat in the queue while the email was sent, failed, or pushed
    // back by a rate limit.
    let Some(mut email) = CampaignEmail::find(email_id).await? else {
        return Ok(());
    };

    if !is_due(&email) {
        return Ok(());
    }

    let campaign = Campaign::find_or_fail(email.campaign_id).await?;

    if campaign.status != CampaignStatus::Active {
        return Ok(());
    }

    let mut recipient = Recipient::find_or_fail(email.recipient_id).await?;
    let mut contact = Contact::find_or_fail(recipient.contact_id).await?;
    let step = CampaignStep::find_or_fail(email.campaign_step_id).await?;
    let placement = Placement {
        campaign: &campaign,
        recipient: &recipient,
    };

    let to = contact.email().await?.unwrap_or_default();

    if to.is_empty() || is_suppressed(&recipient, &contact, &to).await? {
        return mark_failed(&mut email).await;
    }

    let connection = match email.mailer_connection_id {
        Some(id) => MailerConnection::find(id).await?,
        None => None,
    };
    let connection = match (connection, campaign.mailer_connection_id) {
        (Some(connection), _) => Some(connection),
        (None, Some(id)) => MailerConnection::find(id).await?,
        (None, None) => None,
    };

    // With no connection at all there is nothing to reactivate and resume the email from, so it
    // fails rather than being deferred forever.
    let Some(mut connection) = connection else {
        return mark_failed(&mut email).await;
    };

    if connection.status != MailerConnectionStatus::Active {
        return defer_for_connection(&mut email, connection.id, &placement).await;
    }

    // An email can come due outside its window, e.g. once a capped connection's backlog is released
    // at the UTC rollover.
    let allowed_at = placement.next_allowed_at(laravel::now().timestamp());

    if allowed_at > laravel::now().timestamp() {
        update!(email {
            scheduled_at: Some(allowed_at)
        })
        .await?;

        return Ok(());
    }

    refresh_sending_window(&mut connection).await?;

    if is_rate_limited(&connection) {
        return hold_until_limit_refreshes(&mut email, &mut connection, &placement).await;
    }

    if let Some(spaced_until) = spaced_until(&connection) {
        let scheduled_at = placement.next_allowed_at(spaced_until);

        update!(email {
            scheduled_at: Some(scheduled_at)
        })
        .await?;

        return Ok(());
    }

    let renderer = PlaceholderRenderer::new();
    let subject = renderer.render_text(&step.subject, &recipient).await?;
    let html = renderer.render(&step.body, &recipient, Some(&connection)).await?;
    let html = build_body(&email, &campaign.campaign_settings(), &html).await?;

    // The check above read this worker's copy of the counter; other workers sending through the
    // connection may have used up the remaining quota since, so the send is only made once a slot is
    // reserved.
    if !reserve_send(&mut connection).await? {
        return hold_until_limit_refreshes(&mut email, &mut connection, &placement).await;
    }

    // The window the slot was counted in, so a failed send gives it back to that window and never to
    // the next day's.
    let reserved_in = connection.sending_limit_refreshed_at;

    let thread = resolve_thread(&email, &step, &connection).await?;
    let headers = unsubscribe_headers(&email)?;
    let name = recipient_name(&contact);

    let mail = OutgoingMail::new(&to, &subject, &html)
        .headers(&headers)
        .thread(thread.as_ref())
        .to_name(name.as_deref());

    let result = match mailer.send(&connection, &mail).await {
        Ok(result) => result,
        Err(error) => {
            release_send(&connection, reserved_in).await?;

            return match SendFailureClassifier.classify(&error) {
                SendFailureType::Recipient => mark_bounced(&mut email, &mut recipient, &mut contact, &to, &error).await,
                SendFailureType::Transient => retry_later(&mut email, &error, &placement).await,
                SendFailureType::Connection => fail_connection(&mut email, &mut connection, &error, &placement).await,
            };
        }
    };

    let data = without_deferral(email.data.as_ref());
    let message_id = filled(result.message_id.as_deref()).unwrap_or_else(|| email.message_id.clone());
    let thread_id = filled(result.thread_id.as_deref()).unwrap_or_else(|| email.thread_id.clone());
    let reply_to_id = filled(result.reply_to_id.as_deref()).unwrap_or_else(|| email.reply_to_id.clone());
    let now = laravel::now().timestamp();

    // The connection that actually sent the email is recorded: an email seeded before its campaign had
    // a connection falls back to the campaign's, and replies and bounces are matched on this column.
    // It is written explicitly because switching the campaign's connection repoints unsent rows in
    // bulk, and may have done so while the provider call was in flight.
    // update!() writes only the fields that differ from this copy, so forget the connection to make
    // sure the write happens whatever the row says now.
    email.mailer_connection_id = None;

    update!(email {
        status: EmailStatus::Sent,
        dispatched_at: Some(now),
        mailer_connection_id: Some(connection.id),
        data: data,
        message_id: message_id,
        thread_id: thread_id,
        reply_to_id: reply_to_id,
    })
    .await?;

    update!(recipient {
        last_delivered_at: Some(now)
    })
    .await?;
    update!(connection {
        last_sent_at: Some(now)
    })
    .await?;

    CampaignStepScheduler::schedule_next_step(&email).await
}

/// The previous email to this recipient to reply to, when the step is threaded.
async fn resolve_thread(
    email: &CampaignEmail,
    step: &CampaignStep,
    connection: &MailerConnection,
) -> laravel::Result<Option<EmailThread>> {
    if !step.is_threaded {
        return Ok(None);
    }

    let previous = CampaignEmail::query()
        .filter(
            CampaignEmail::recipient_id.eq(email.recipient_id)
                & CampaignEmail::id.ne(email.id)
                & CampaignEmail::status.is_in([
                    EmailStatus::Sent,
                    EmailStatus::Delivered,
                    EmailStatus::Opened,
                    EmailStatus::Replied,
                ]),
        )
        .order_by(CampaignEmail::dispatched_at.desc())
        .order_by(CampaignEmail::id.desc())
        .first()
        .await?;

    let Some(previous) = previous else {
        return Ok(None);
    };

    // Provider thread ids only mean something inside the mailbox that sent the earlier email.
    let same_mailbox = previous.mailer_connection_id == Some(connection.id);

    let thread = EmailThread {
        message_id: filled(Some(&previous.message_id)),
        thread_id: filled(Some(&previous.thread_id)).filter(|_| same_mailbox),
        reply_to_id: filled(Some(&previous.reply_to_id)).filter(|_| same_mailbox),
    };

    Ok(thread.is_threaded().then_some(thread))
}

fn filled(value: Option<&str>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty()).map(str::to_owned)
}

fn is_due(email: &CampaignEmail) -> bool {
    email.status == EmailStatus::Scheduled
        && email
            .scheduled_at
            .is_none_or(|scheduled_at| scheduled_at <= laravel::now().timestamp())
}

/// The recipient's name when it is one, and nothing when it is blank or an address.
fn recipient_name(contact: &Contact) -> Option<String> {
    let name = contact.name.trim();

    (!name.is_empty() && !name.contains('@')).then(|| name.to_owned())
}

/// The RFC 8058 headers that let a mail client unsubscribe the recipient in one click.
fn unsubscribe_headers(email: &CampaignEmail) -> laravel::Result<Vec<(String, String)>> {
    let link = url::signed_route(unsubscribe::store, email.recipient_id)?;

    Ok(vec![
        ("List-Unsubscribe".to_owned(), format!("<{link}>")),
        (
            "List-Unsubscribe-Post".to_owned(),
            "List-Unsubscribe=One-Click".to_owned(),
        ),
    ])
}

async fn hold_until_limit_refreshes(
    email: &mut CampaignEmail,
    connection: &mut MailerConnection,
    placement: &Placement<'_>,
) -> laravel::Result<()> {
    // refresh_sending_window() has set the rollover for a capped connection.
    let retry_at = connection.sending_limit_refreshed_at.unwrap_or_else(next_utc_midnight);
    let scheduled_at = placement.next_allowed_at(retry_at);

    update!(email {
        scheduled_at: Some(scheduled_at)
    })
    .await?;

    // When the connection may try again, not when it was throttled.
    update!(connection {
        rate_limit_expired_at: Some(retry_at)
    })
    .await?;

    Ok(())
}

async fn is_suppressed(recipient: &Recipient, contact: &Contact, to: &str) -> laravel::Result<bool> {
    if matches!(
        recipient.status,
        RecipientStatus::Unsubscribed | RecipientStatus::Replied | RecipientStatus::Bounced
    ) {
        return Ok(true);
    }

    suppression::is_suppressed(contact, to).await
}

async fn mark_failed(email: &mut CampaignEmail) -> laravel::Result<()> {
    let data = email.data.clone();

    update!(email {
        status: EmailStatus::Failed,
        data: data,
    })
    .await?;

    Ok(())
}

async fn mark_bounced(
    email: &mut CampaignEmail,
    recipient: &mut Recipient,
    contact: &mut Contact,
    to: &str,
    error: &MailError,
) -> laravel::Result<()> {
    let data = with_error(email.data.as_ref(), SendFailureType::Recipient, error);
    let campaign = Campaign::find_or_fail(email.campaign_id).await?;

    db::transaction(async |_| -> laravel::Result<()> {
        update!(email {
            status: EmailStatus::Bounced,
            data: Some(Value::Object(data)),
        })
        .await?;

        update!(recipient {
            status: RecipientStatus::Bounced
        })
        .await?;
        update!(contact {
            status: ContactStatus::Bounced
        })
        .await?;

        suppression::add(
            campaign.team_id,
            to,
            "bounce",
            Some(email.campaign_id),
            Some(recipient.id),
        )
        .await
    })
    .await
}

/// Try the same email again later, backing off, until it has failed too many times to keep trying.
async fn retry_later(email: &mut CampaignEmail, error: &MailError, placement: &Placement<'_>) -> laravel::Result<()> {
    let mut data = with_error(email.data.as_ref(), SendFailureType::Transient, error);
    let attempts = data.get("send_attempts").and_then(Value::as_i64).unwrap_or(0) + 1;

    data.insert("send_attempts".to_owned(), json!(attempts));

    if attempts >= MAX_SEND_ATTEMPTS {
        update!(email {
            status: EmailStatus::Failed,
            data: Some(Value::Object(data)),
        })
        .await?;

        return Ok(());
    }

    let minutes = (TRANSIENT_RETRY_BASE_MINUTES * 2_i64.pow(attempts as u32 - 1)).min(TRANSIENT_RETRY_MAX_MINUTES);
    let retry_at = laravel::now()
        .timestamp()
        .checked_add(minutes.minutes())
        .unwrap_or_else(|_| laravel::now().timestamp());
    let scheduled_at = placement.next_allowed_at(retry_at);

    update!(email {
        scheduled_at: Some(scheduled_at),
        data: Some(Value::Object(data)),
    })
    .await?;

    Ok(())
}

/// The connection's credentials were refused: stop using it and hold the email until it is fixed.
async fn fail_connection(
    email: &mut CampaignEmail,
    connection: &mut MailerConnection,
    error: &MailError,
    placement: &Placement<'_>,
) -> laravel::Result<()> {
    update!(connection {
        status: MailerConnectionStatus::Deactivated,
        exception_type: Some(error.class_name().to_owned()),
        exception_data: Some(json!({ "message": error.message })),
        threw_at: Some(laravel::now().timestamp()),
    })
    .await?;

    email.data = Some(Value::Object(with_error(
        email.data.as_ref(),
        SendFailureType::Connection,
        error,
    )));

    defer_for_connection(email, connection.id, placement).await
}

/// Hold the email, marked with the connection it waits on, for when that connection works again.
async fn defer_for_connection(
    email: &mut CampaignEmail,
    connection_id: i64,
    placement: &Placement<'_>,
) -> laravel::Result<()> {
    let mut data = match email.data.clone() {
        Some(Value::Object(data)) => data,
        _ => Map::new(),
    };

    data.insert(DEFERRED_FOR_CONNECTION.to_owned(), json!(connection_id));

    let retry_at = laravel::now()
        .timestamp()
        .checked_add(CONNECTION_DEFER_MINUTES.minutes())
        .unwrap_or_else(|_| laravel::now().timestamp());
    let scheduled_at = placement.next_allowed_at(retry_at);

    update!(email {
        scheduled_at: Some(scheduled_at),
        data: Some(Value::Object(data)),
    })
    .await?;

    Ok(())
}

/// The email's data with the last error replaced.
fn with_error(data: Option<&Value>, kind: SendFailureType, error: &MailError) -> Map<String, Value> {
    let mut data = match data {
        Some(Value::Object(data)) => data.clone(),
        _ => Map::new(),
    };

    data.insert(
        "last_error".to_owned(),
        json!({
            "type": kind.as_str(),
            "message": limit(&error.message, 255),
            "at": iso8601(laravel::now().timestamp()),
        }),
    );

    data
}

/// The text cut to the given length, with an ellipsis when something was cut.
fn limit(text: &str, length: usize) -> String {
    if text.chars().count() <= length {
        return text.to_owned();
    }

    format!("{}...", text.chars().take(length).collect::<String>().trim_end())
}

fn without_deferral(data: Option<&Value>) -> Option<Value> {
    let mut data = data?.clone();

    if let Value::Object(map) = &mut data {
        map.remove(DEFERRED_FOR_CONNECTION);
    }

    Some(data)
}
