use laravel::console::{Console, command};
use laravel::db::{Builder, Condition};
use laravel::time::{Timestamp, ToSpan};

use crate::jobs::SendEmail;
use crate::models::{Campaign, CampaignEmail, EmailStatus, MailerConnection};

/// Emails dispatched per run, other than those released by a spaced connection.
const BATCH_SIZE: u64 = 200;

/// Dispatch scheduled campaign emails that are due
#[command("campaigns:dispatch-due")]
pub async fn dispatch_due_campaign_emails(console: &mut Console) -> laravel::Result<()> {
    let spaced = MailerConnection::query()
        .filter(MailerConnection::min_seconds_between_sends.is_not_null())
        .get()
        .await?;

    let capped = capped_connection_ids().await?;

    let mut held_back: Vec<i64> = Vec::new();

    for id in spaced
        .iter()
        .map(|connection| connection.id)
        .chain(capped.iter().copied())
    {
        if !held_back.contains(&id) {
            held_back.push(id);
        }
    }

    let mut emails: Vec<CampaignEmail> = if held_back.is_empty() {
        due_emails().limit(BATCH_SIZE).get().await?
    } else {
        due_emails()
            .filter(without_connections(&held_back))
            .limit(BATCH_SIZE)
            .get()
            .await?
    };

    // A connection that spaces its sends gets one email per run, once its spacing has passed.
    for connection in spaced
        .iter()
        .filter(|connection| !capped.contains(&connection.id) && may_dispatch(connection))
    {
        if let Some(email) = due_emails().filter(for_connection(connection.id)).first().await? {
            emails.push(email);
        }
    }

    if emails.is_empty() {
        console.info("No campaign emails are due.");

        return Ok(());
    }

    let count = emails.len();

    for email in emails {
        SendEmail::dispatch_once(email).await?;
    }

    console.info(format!("Dispatched {count} campaign email(s)."));

    Ok(())
}

/// Connections that have used up their cap for the current window.
async fn capped_connection_ids() -> laravel::Result<Vec<i64>> {
    MailerConnection::query()
        .filter(
            MailerConnection::sending_limit.is_not_null()
                & laravel::db::col("sent_count").ge(laravel::db::col("sending_limit"))
                & MailerConnection::sending_limit_refreshed_at.gt(laravel::now().timestamp()),
        )
        .pluck(MailerConnection::id)
        .await
}

/// Scheduled emails whose time has come, for campaigns that are running, oldest first.
fn due_emails() -> Builder<CampaignEmail> {
    CampaignEmail::query()
        .filter(
            CampaignEmail::status.eq(EmailStatus::Scheduled)
                & CampaignEmail::scheduled_at.le(laravel::now().timestamp())
                & CampaignEmail::campaign_id.is_in(
                    Campaign::query()
                        .filter(Campaign::is_active())
                        .select_column(Campaign::id),
                ),
        )
        .order_by(CampaignEmail::scheduled_at)
}

/// Emails sent through none of the given connections, whether set on the email or inherited from its
/// campaign.
fn without_connections(connection_ids: &[i64]) -> Condition {
    CampaignEmail::mailer_connection_id.is_not_in(connection_ids)
        | (CampaignEmail::mailer_connection_id.is_null()
            & CampaignEmail::campaign_id.is_in(
                Campaign::query()
                    .filter(
                        Campaign::mailer_connection_id.is_null()
                            | Campaign::mailer_connection_id.is_not_in(connection_ids),
                    )
                    .select_column(Campaign::id),
            ))
}

/// Emails sent through the connection, whether set on the email or inherited from its campaign.
fn for_connection(connection_id: i64) -> Condition {
    CampaignEmail::mailer_connection_id.eq(connection_id)
        | (CampaignEmail::mailer_connection_id.is_null()
            & CampaignEmail::campaign_id.is_in(
                Campaign::query()
                    .filter(Campaign::mailer_connection_id.eq(connection_id))
                    .select_column(Campaign::id),
            ))
}

/// Whether the connection's minimum spacing since its last send has passed.
fn may_dispatch(connection: &MailerConnection) -> bool {
    let Some(last_sent_at) = connection.last_sent_at else {
        return true;
    };

    let spacing = connection.min_seconds_between_sends.unwrap_or(0);

    last_sent_at
        .checked_add(spacing.seconds())
        .map_or(true, |next: Timestamp| next <= laravel::now().timestamp())
}
