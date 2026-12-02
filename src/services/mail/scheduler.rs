use laravel::db;
use laravel::model::{FoundOrCreated, create, update};
use laravel::stream::TryStreamExt;
use laravel::time::civil::Time;
use laravel::time::{Timestamp, ToSpan};

use super::SendingWindow;
use crate::models::{Campaign, CampaignEmail, CampaignStep, EmailStatus, Recipient, RecipientStatus};

/// Attempts for the next-step transaction before it gives up.
///
/// On SQLite `lock_for_update` is a no-op, so two workers can both read in a deferred transaction
/// and one then fails to upgrade to a writer with "database is locked". The transaction is retried
/// whole, reads included. Without retries the error would surface after the email was already
/// marked Sent, and the recipient would never advance.
pub const TRANSACTION_ATTEMPTS: u32 = 5;

/// Recipients seeded per transaction, so the campaign row is not held locked for the whole
/// enrolment.
const SEED_CHUNK_SIZE: u64 = 200;

/// Works out when campaign steps should send and materialises the queue rows.
pub struct CampaignStepScheduler;

impl CampaignStepScheduler {
    /// Compute the UTC send time for a step, relative to the recipient.
    ///
    /// The baseline is interpreted in the recipient's timezone, moved to the start of that day,
    /// offset by the step's day, and set to the step's configured time (defaulting to 09:00). Times
    /// already in the past fall back to roughly now so they send on the next run, and the result is
    /// then pushed onto the campaign's sending window.
    ///
    /// The step's `day` is counted from the recipient's baseline, which is the later of the campaign
    /// start and the moment the recipient joined. A step is never counted from the previous step's
    /// actual send time: `day` is an offset from the start of the sequence, and anchoring it to the
    /// previous send would silently stretch a 0/3/7 sequence.
    pub fn scheduled_at_for(
        campaign: &Campaign,
        step: &CampaignStep,
        recipient: Option<&Recipient>,
    ) -> laravel::Result<Timestamp> {
        let timezone = Self::timezone_for(campaign, recipient);
        let time = step.time.unwrap_or_else(|| Time::constant(9, 0, 0, 0));

        let local_date = Self::baseline_for(campaign, recipient)
            .in_tz(&timezone)?
            .date()
            .checked_add(step.day.unwrap_or(0).days())?;

        let mut scheduled = local_date.to_datetime(time).in_tz(&timezone)?.timestamp();

        if scheduled < laravel::now().timestamp() {
            scheduled = laravel::now().timestamp().checked_add(1.minute())?;
        }

        Ok(SendingWindow.next_allowed_at(scheduled, &timezone, &campaign.campaign_settings()))
    }

    /// The timezone a recipient's schedule is planned in.
    ///
    /// A recipient keeps the timezone it was added with; the campaign's timezone is the fallback
    /// for recipients that have none.
    pub fn timezone_for(campaign: &Campaign, recipient: Option<&Recipient>) -> String {
        recipient
            .and_then(|recipient| recipient.timezone.clone())
            .filter(|timezone| !timezone.is_empty())
            .unwrap_or_else(|| campaign.timezone.clone())
    }

    /// The instant a recipient's schedule is counted from.
    ///
    /// Contacts added to a running campaign join later than the campaign start, so counting their
    /// steps from `started_at` would put every step in the past and fire the whole sequence within
    /// minutes.
    pub fn baseline_for(campaign: &Campaign, recipient: Option<&Recipient>) -> Timestamp {
        let started_at = campaign.started_at.unwrap_or_else(|| laravel::now().timestamp());

        match recipient.and_then(|recipient| recipient.created_at) {
            Some(joined_at) if joined_at > started_at => joined_at,
            _ => started_at,
        }
    }

    /// Create the first-step email for every eligible recipient of the campaign.
    ///
    /// Only recipients without an email for the first step are read, in chunks by id, so adding a
    /// contact to a large running campaign touches just the new recipient rather than every one
    /// already seeded. Two enrollments arriving together can still both pick up the same
    /// recipient; the unique index on (recipient_id, campaign_step_id) settles which insert wins
    /// and `first_or_create` returns the row that landed.
    ///
    /// Each chunk of recipients is inserted under the campaign row lock that switching connections
    /// takes, with the connection re-read there: a chunk inserted before a switch is moved by it,
    /// and one inserted after it lands on the new connection.
    ///
    /// Returns the number of emails created.
    pub async fn schedule_first_steps(campaign: &Campaign) -> laravel::Result<u64> {
        let Some(first_step) = campaign.ordered_steps().await?.into_iter().next() else {
            return Ok(0);
        };

        let already_seeded = CampaignEmail::query()
            .filter(CampaignEmail::campaign_step_id.eq(first_step.id))
            .select_column(CampaignEmail::recipient_id);

        let mut pages = Recipient::query()
            .filter(
                Recipient::campaign_id.eq(campaign.id)
                    & Recipient::status.is_in([RecipientStatus::Active, RecipientStatus::Pending])
                    & Recipient::id.is_not_in(already_seeded),
            )
            .chunk_by_id(SEED_CHUNK_SIZE);

        let mut created = 0;

        while let Some(chunk) = pages.try_next().await? {
            let (campaign, first_step, chunk) = (campaign, &first_step, &chunk);

            created += db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async move |_| {
                let connection_id: Option<i64> = Campaign::query()
                    .filter(Campaign::id.eq(campaign.id))
                    .lock_for_update()
                    .value(Campaign::mailer_connection_id)
                    .await?
                    .flatten();

                let mut created = 0;

                for recipient in chunk {
                    let email = CampaignEmail::first_or_create(
                        CampaignEmail::recipient_id.eq(recipient.id)
                            & CampaignEmail::campaign_step_id.eq(first_step.id),
                        create!(CampaignEmail {
                            campaign_id: campaign.id,
                            mailer_connection_id: connection_id,
                            tracker: CampaignEmail::new_tracker(),
                            status: EmailStatus::Scheduled,
                            scheduled_at: Some(Self::scheduled_at_for(campaign, first_step, Some(recipient))?),
                            ..
                        }),
                    )
                    .found_or_created()
                    .await?;

                    if matches!(email, FoundOrCreated::Created(_)) {
                        created += 1;
                    }
                }

                Ok(created)
            })
            .await?;
        }

        Ok(created)
    }

    /// Queue the step following the given email, or complete the recipient.
    ///
    /// When no later step exists the recipient is marked completed and its `last_delivered_at`
    /// timestamp is refreshed.
    ///
    /// Deleting a step locks the campaign row while it moves the recipients waiting on that step
    /// along. Taking the same lock here means the next step is read either before a deletion or
    /// after it has renumbered the sequence, never in between: an email queued for a step that is
    /// about to go is always seen and moved on, rather than cascaded away with the step. The step
    /// is re-read under the lock for the same reason. If it is gone, the deletion has already moved
    /// this recipient on.
    ///
    /// The next step sends through the campaign's current connection, read under the same lock
    /// switching it takes, so an email sent just before a switch does not schedule its follow-up on
    /// the old connection. Only a campaign with no connection falls back to the one the email went
    /// out through.
    pub async fn schedule_next_step(email: &CampaignEmail) -> laravel::Result<()> {
        db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async move |_| {
            let campaign = Campaign::query()
                .filter(Campaign::id.eq(email.campaign_id))
                .lock_for_update()
                .first()
                .await?;
            let current_step = CampaignStep::find(email.campaign_step_id).await?;

            let (Some(campaign), Some(current_step)) = (campaign, current_step) else {
                return Ok(());
            };

            let next_step = CampaignStep::query()
                .filter(CampaignStep::campaign_id.eq(campaign.id) & CampaignStep::sequence.gt(current_step.sequence))
                .order_by(CampaignStep::sequence)
                .order_by(CampaignStep::id)
                .first()
                .await?;

            let mut recipient = Recipient::find_or_fail(email.recipient_id).await?;

            let Some(next_step) = next_step else {
                update!(recipient {
                    status: RecipientStatus::Completed,
                    last_delivered_at: Some(laravel::now().timestamp()),
                })
                .await?;

                return Ok(());
            };

            CampaignEmail::first_or_create(
                CampaignEmail::recipient_id.eq(email.recipient_id) & CampaignEmail::campaign_step_id.eq(next_step.id),
                create!(CampaignEmail {
                    campaign_id: campaign.id,
                    mailer_connection_id: campaign.mailer_connection_id.or(email.mailer_connection_id),
                    tracker: CampaignEmail::new_tracker(),
                    status: EmailStatus::Scheduled,
                    scheduled_at: Some(Self::scheduled_at_for(&campaign, &next_step, Some(&recipient))?),
                    ..
                }),
            )
            .await?;

            Ok(())
        })
        .await
    }
}
