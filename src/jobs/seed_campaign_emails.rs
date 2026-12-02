use laravel::queue::{Queueable, job};

use crate::models::Campaign;
use crate::services::mail::CampaignStepScheduler;

/// Create the first step's email for each recipient of a campaign.
#[derive(Queueable)]
pub struct SeedCampaignEmails {
    pub campaign: Campaign,
}

#[job]
impl SeedCampaignEmails {
    async fn handle(self) -> laravel::Result<()> {
        CampaignStepScheduler::schedule_first_steps(&self.campaign).await?;

        Ok(())
    }
}
