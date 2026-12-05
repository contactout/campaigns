mod support;

use app::models::{Team, TeamInvitation, TeamRole, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

async fn invitation(
    team: &Team,
    user: &User,
    code: &str,
    expires_at: Option<Timestamp>,
) -> laravel::Result<TeamInvitation> {
    create!(TeamInvitation {
        code: code,
        team_id: team.id,
        email: format!("{code}@example.com"),
        role: TeamRole::Member,
        invited_by: user.id,
        expires_at: expires_at,
    })
    .await
}

#[laravel::test]
async fn expired_team_invitations_are_deleted_and_the_rest_are_kept(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let team = Team::factory().create().await?;
    let now = laravel::now().timestamp();

    invitation(&team, &user, "expired", Some(now.checked_sub(1.hours()).unwrap())).await?;
    let pending = invitation(&team, &user, "pending", Some(now.checked_add(1.hours()).unwrap())).await?;
    let open_ended = invitation(&team, &user, "open-ended", None).await?;

    app::console::delete_expired_team_invitations().await?;

    let mut remaining = TeamInvitation::query()
        .get()
        .await?
        .into_iter()
        .map(|invitation| invitation.id)
        .collect::<Vec<_>>();

    remaining.sort_unstable();

    assert_eq!(remaining, [pending.id, open_ended.id]);

    Ok(())
}

#[laravel::test]
async fn the_schedule_lists_the_dispatch_mailbox_and_invitation_tasks(app: Application) {
    app.command("schedule:list")
        .await
        .assert_successful()
        .assert_output_contains("campaigns:dispatch-due")
        .assert_output_contains("campaigns:check-mailboxes")
        .assert_output_contains("delete-expired-team-invitations");
}
