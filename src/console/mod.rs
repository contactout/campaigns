mod check_campaign_mailboxes;
mod dispatch_due_campaign_emails;
mod verify_user_email;

use laravel::schedule::{self, Schedule};

use crate::models::TeamInvitation;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .command("campaigns:dispatch-due")
        .every_minute()
        .without_overlapping();

    schedule
        .command("campaigns:check-mailboxes")
        .every_ten_minutes()
        .without_overlapping();

    schedule
        .call(delete_expired_team_invitations)
        .name("delete-expired-team-invitations")
        .daily();
}

/// Delete the team invitations that expired without being accepted.
pub async fn delete_expired_team_invitations() -> laravel::Result<()> {
    TeamInvitation::query()
        .filter(TeamInvitation::expires_at.is_not_null() & TeamInvitation::expires_at.lt(laravel::now()))
        .delete()
        .await?;

    Ok(())
}
