use laravel::queue::{Queueable, job};

use crate::models::Campaign;
use crate::services::mail::CampaignStepScheduler;

/// Creates the first-step emails for every eligible recipient of a campaign.
#[derive(Queueable)]
pub struct SeedCampaignEmails {
    pub campaign: Campaign,
}

#[job(tries = 3)]
impl SeedCampaignEmails {
    async fn handle(self) -> laravel::Result<()> {
        CampaignStepScheduler::schedule_first_steps(&self.campaign).await?;

        Ok(())
    }
}
