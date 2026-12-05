use laravel::cache;
use laravel::queue::{Queueable, job};
use laravel::time::ToSpan;

use crate::models::CampaignEmail;
use crate::services::mail::{CampaignMailer, send_email};

/// How long a queued send holds its email's place in the queue, in seconds.
const UNIQUE_FOR_SECONDS: i64 = 3600;

/// Send one scheduled campaign email.
#[derive(Queueable)]
pub struct SendEmail {
    pub email: CampaignEmail,
}

#[job(timeout = 120.seconds())]
impl SendEmail {
    async fn handle(self) -> laravel::Result<()> {
        let mailer = laravel::resolve::<dyn CampaignMailer>().await?;
        let result = send_email(self.email.id, &*mailer).await;

        // The email may be due again, so a new send can be queued once this one has run.
        cache::forget(&Self::unique_key(self.email.id)).await?;

        result
    }
}

impl SendEmail {
    /// Queue a send for the email unless one is already queued for it.
    ///
    /// A due email is dispatched every minute until it is sent, so without this a backlog would queue
    /// the same email again on every run. The place is held until the queued send has run, or for an
    /// hour when it never does. Returns whether a send was queued.
    pub async fn dispatch_once(email: CampaignEmail) -> laravel::Result<bool> {
        if !cache::add(&Self::unique_key(email.id), true, UNIQUE_FOR_SECONDS.seconds()).await? {
            return Ok(false);
        }

        Self { email }.dispatch().await?;

        Ok(true)
    }

    fn unique_key(email_id: i64) -> String {
        format!("send-email-unique:{email_id}")
    }
}
