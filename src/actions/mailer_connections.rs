use laravel::model::update;
use laravel::stream::TryStreamExt;
use serde_json::json;

use crate::models::{Campaign, CampaignEmail, EmailStatus, MailerConnection, MailerConnectionStatus, Recipient};
use crate::services::mail::{CampaignStepScheduler, DEFERRED_FOR_CONNECTION, SendingWindow, verify_connection};

/// Emails resumed per page.
const CHUNK_SIZE: u64 = 200;

/// Probe the connection and record whether it works.
///
/// A connection that fails is deactivated with the error kept for the page to show. One that works
/// is activated, any earlier error is cleared, and the emails that were held back while it was down
/// are released.
pub async fn verify_mailer_connection(mut connection: MailerConnection) -> laravel::Result<MailerConnection> {
    if let Err(error) = verify_connection(&connection).await {
        update!(connection {
            status: MailerConnectionStatus::Deactivated,
            exception_type: Some(error.class_name().to_owned()),
            exception_data: Some(json!({ "message": error.message })),
            threw_at: Some(laravel::now().timestamp()),
        })
        .await?;

        return Ok(connection);
    }

    update!(connection {
        status: MailerConnectionStatus::Active,
        exception_type: None,
        exception_data: None,
        threw_at: None,
    })
    .await?;

    resume_deferred_emails(&connection).await?;

    Ok(connection)
}

/// Release the emails held back for a connection that works again.
///
/// Each goes back to the first moment its campaign may send. Returns how many were released.
pub async fn resume_deferred_emails(connection: &MailerConnection) -> laravel::Result<u64> {
    let mut resumed = 0;

    let mut pages = CampaignEmail::query()
        .filter(
            CampaignEmail::status.eq(EmailStatus::Scheduled)
                & CampaignEmail::data.path(DEFERRED_FOR_CONNECTION).eq(connection.id),
        )
        .chunk_by_id(CHUNK_SIZE);

    while let Some(emails) = pages.try_next().await? {
        let now = laravel::now().timestamp();

        for mut email in emails {
            let campaign = Campaign::find_or_fail(email.campaign_id).await?;
            let recipient = Recipient::find_or_fail(email.recipient_id).await?;

            let mut data = email.data.clone();

            if let Some(serde_json::Value::Object(map)) = &mut data {
                map.remove(DEFERRED_FOR_CONNECTION);
            }

            let scheduled_at = SendingWindow.next_allowed_at(
                now,
                &CampaignStepScheduler::timezone_for(&campaign, Some(&recipient)),
                &campaign.campaign_settings(),
            );

            update!(email {
                data: data,
                scheduled_at: Some(scheduled_at),
            })
            .await?;

            resumed += 1;
        }
    }

    Ok(resumed)
}
