//! The team dashboard: setup progress, pending invitations, the 30-day email metrics and the
//! "Jump back in" counts, all narrowed to the team in the URL.
mod support;

use app::models::{
    Campaign, CampaignEmail, CampaignStatus, ContactList, EmailStatus, EmailTemplate, MailerConnection,
    MailerConnectionStatus, MailerType, Recipient, Team, TeamInvitation, TeamRole, TemplateFolder, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

fn url(team: &Team) -> String {
    format!("/{}/dashboard", team.slug)
}

fn days_ago(days: i64) -> Timestamp {
    laravel::now().timestamp().checked_sub((days * 24).hours()).unwrap()
}

async fn connection(
    team: &Team,
    user: &User,
    name: &str,
    status: MailerConnectionStatus,
    exception: Option<&str>,
) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        user_id: Some(user.id),
        name: name,
        mailer_type: MailerType::Smtp,
        status: status,
        exception_type: exception.map(str::to_owned),
    })
    .await
}

/// A verified user with a team of their own, so `/dashboard` has somewhere to land.
async fn invited_user() -> laravel::Result<User> {
    let mut user = User::factory().create().await?;

    laravel::model::update!(user {
        email: "invited@example.com"
    })
    .await?;

    let team = support::team_for(&user, TeamRole::Owner).await?;

    laravel::model::update!(user {
        current_team_id: Some(team.id)
    })
    .await?;

    Ok(user)
}

async fn invitation(
    team: &Team,
    inviter: &User,
    email: &str,
    role: TeamRole,
    expires_at: Option<Timestamp>,
) -> laravel::Result<TeamInvitation> {
    create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: email,
        role: role,
        invited_by: inviter.id,
        expires_at: expires_at,
    })
    .await
}

/// A draft campaign owned by the team with one dispatched email per entry.
async fn campaign_with_emails(
    team: &Team,
    user: &User,
    sends: &[(Timestamp, bool, bool)],
) -> laravel::Result<Campaign> {
    let campaign = create!(Campaign {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Campaign",
    })
    .await?;
    let step = create!(app::models::CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        body: "<p>Hi</p>",
    })
    .await?;

    for (index, (dispatched_at, opened, replied)) in sends.iter().enumerate() {
        let contact = support::contact(team, &format!("Contact {index}"), None).await?;
        let recipient = create!(Recipient {
            campaign_id: campaign.id,
            contact_id: contact.id,
        })
        .await?;

        create!(CampaignEmail {
            campaign_id: campaign.id,
            campaign_step_id: step.id,
            recipient_id: recipient.id,
            tracker: CampaignEmail::new_tracker(),
            status: EmailStatus::Sent,
            dispatched_at: Some(*dispatched_at),
            opened_at: opened.then(|| dispatched_at.checked_add(1.hours()).unwrap()),
            replied_at: replied.then(|| dispatched_at.checked_add(2.hours()).unwrap()),
        })
        .await?;
    }

    Ok(campaign)
}

#[laravel::test]
async fn guests_are_redirected_to_the_login_page(app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;

    app.get(url(&team)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_setup_flags_follow_the_current_teams_own_rows(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .equals("setup.has_connection", false)
        .equals("setup.has_contact", false)
        .equals("setup.has_campaign", false);

    connection(&team, &user, "Maya Gmail", MailerConnectionStatus::Active, None).await?;
    support::contact(&team, "Ada", Some("ada@example.com")).await?;
    create!(Campaign {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Launch",
    })
    .await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("setup.has_connection", true)
        .equals("setup.has_contact", true)
        .equals("setup.has_campaign", true);

    Ok(())
}

#[laravel::test]
async fn the_setup_flags_ignore_other_teams(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;
    let (other_owner, other_team) = support::owner().await?;

    connection(
        &other_team,
        &other_owner,
        "Theirs",
        MailerConnectionStatus::Active,
        None,
    )
    .await?;
    support::contact(&other_team, "Elsewhere", Some("elsewhere@example.com")).await?;
    create!(Campaign {
        team_id: other_team.id,
        user_id: Some(other_owner.id),
        name: "Theirs",
    })
    .await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("setup.has_connection", false)
        .equals("setup.has_contact", false)
        .equals("setup.has_campaign", false);

    Ok(())
}

#[laravel::test]
async fn pending_invitations_are_listed_for_the_signed_in_email(app: Application) -> laravel::Result<()> {
    let (mut owner, _) = support::owner().await?;
    laravel::model::update!(owner { name: "Taylor Otwell" }).await?;
    let invited = invited_user().await?;

    let mut team = Team::factory().create().await?;
    laravel::model::update!(team { name: "Laravel Team" }).await?;
    let pending = invitation(
        &team,
        &owner,
        "invited@example.com",
        TeamRole::Member,
        Some(laravel::now().timestamp().checked_add(72.hours()).unwrap()),
    )
    .await?;

    app.get("/dashboard")
        .acting_as(&invited)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .has_count("pendingInvitations", 1)
        .equals("pendingInvitations.0.code", pending.code.as_str())
        .equals("pendingInvitations.0.inviterName", "Taylor Otwell")
        .equals("pendingInvitations.0.team.name", "Laravel Team")
        .equals("pendingInvitations.0.team.slug", team.slug.as_str())
        .missing("pendingInvitations.0.teamName");

    Ok(())
}

#[laravel::test]
async fn pending_invitations_leave_out_accepted_owner_and_expired_rows(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invited = invited_user().await?;

    let mut accepted = invitation(
        &team,
        &owner,
        "invited@example.com",
        TeamRole::Member,
        Some(laravel::now().timestamp().checked_add(72.hours()).unwrap()),
    )
    .await?;
    laravel::model::update!(accepted {
        accepted_at: Some(laravel::now())
    })
    .await?;
    invitation(
        &team,
        &owner,
        "invited@example.com",
        TeamRole::Owner,
        Some(laravel::now().timestamp().checked_add(72.hours()).unwrap()),
    )
    .await?;
    let expired = invitation(
        &team,
        &owner,
        "invited@example.com",
        TeamRole::Member,
        Some(laravel::now().timestamp().checked_sub(1.hours()).unwrap()),
    )
    .await?;
    let other = invitation(
        &team,
        &owner,
        "someone@example.com",
        TeamRole::Member,
        Some(laravel::now().timestamp().checked_add(72.hours()).unwrap()),
    )
    .await?;

    app.get("/dashboard")
        .acting_as(&invited)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("pendingInvitations", 0);

    // An expired invitation is hidden, not deleted, and another person's is untouched.
    app.assert_database_has("team_invitations", json!({ "id": expired.id }))
        .await;
    app.assert_database_has("team_invitations", json!({ "id": other.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_metrics_compare_the_last_thirty_days_with_the_thirty_before(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    campaign_with_emails(
        &team,
        &user,
        &[
            (days_ago(2), true, true),
            (days_ago(4), false, false),
            (days_ago(20), false, false),
            (days_ago(35), true, true),
            (days_ago(45), false, false),
            (days_ago(70), true, true),
        ],
    )
    .await?;

    create!(Campaign {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Running",
        status: CampaignStatus::Active,
        started_at: Some(days_ago(1)),
    })
    .await?;
    let connection = connection(&team, &user, "Maya Gmail", MailerConnectionStatus::Active, None).await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .equals("metrics.emails_sent", 3)
        .equals("metrics.open_rate", json!(33.3))
        .equals("metrics.reply_rate", json!(33.3))
        .equals("metrics.active_campaigns", 1)
        .equals("metrics.emails_sent_delta", json!(50.0))
        .equals("metrics.open_rate_delta", json!(-16.7))
        .equals("metrics.reply_rate_delta", json!(-16.7))
        .equals("can.create", true)
        .has_count("mailerConnections", 1)
        .equals("mailerConnections.0.id", connection.id)
        .equals("mailerConnections.0.name", "Maya Gmail")
        .equals("mailerConnections.0.status", "Active")
        .equals("mailerConnections.0.status_label", "Active");

    Ok(())
}

#[laravel::test]
async fn empty_windows_leave_the_rates_and_deltas_null(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("metrics.emails_sent", 0)
        .equals("metrics.open_rate", Value::Null)
        .equals("metrics.reply_rate", Value::Null)
        .equals("metrics.emails_sent_delta", Value::Null)
        .equals("metrics.open_rate_delta", Value::Null)
        .equals("metrics.reply_rate_delta", Value::Null)
        .equals("metrics.active_campaigns", 0);

    Ok(())
}

#[laravel::test]
async fn the_jump_back_in_rows_count_the_teams_rows(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    support::contact(&team, "Ada", Some("ada@example.com")).await?;
    support::contact(&team, "Grace", Some("grace@example.com")).await?;
    create!(ContactList {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Prospects",
    })
    .await?;
    create!(Campaign {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Running",
        status: CampaignStatus::Active,
    })
    .await?;
    create!(Campaign {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Draft",
    })
    .await?;
    let folder = create!(TemplateFolder {
        team_id: team.id,
        user_id: Some(user.id),
        name: "Outreach",
    })
    .await?;
    create!(EmailTemplate {
        team_id: team.id,
        user_id: Some(user.id),
        folder_id: Some(folder.id),
        name: "Intro",
        body: "<p>Hi</p>",
    })
    .await?;
    connection(&team, &user, "Healthy", MailerConnectionStatus::Active, None).await?;
    connection(
        &team,
        &user,
        "Broken",
        MailerConnectionStatus::Active,
        Some("SMTPException"),
    )
    .await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .equals("jumpBackIn.contacts", 2)
        .equals("jumpBackIn.lists", 1)
        .equals("jumpBackIn.active_campaigns", 1)
        .equals("jumpBackIn.draft_campaigns", 1)
        .equals("jumpBackIn.templates", 1)
        .equals("jumpBackIn.template_folders", 1)
        .equals("jumpBackIn.connections", 2)
        .equals("jumpBackIn.connections_needing_attention", 1)
        .has_count("mailerConnections", 2);

    Ok(())
}

#[laravel::test]
async fn the_metrics_and_rows_ignore_other_teams(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;
    let other = Team::factory().create().await?;

    let theirs = create!(Campaign {
        team_id: other.id,
        user_id: Some(user.id),
        name: "Theirs",
        status: CampaignStatus::Active,
    })
    .await?;
    let step = create!(app::models::CampaignStep {
        campaign_id: theirs.id,
        sequence: 1,
        body: "<p>Hi</p>",
    })
    .await?;
    let contact = support::contact(&other, "Theirs", Some("theirs@example.com")).await?;
    let recipient = create!(Recipient {
        campaign_id: theirs.id,
        contact_id: contact.id,
    })
    .await?;
    create!(CampaignEmail {
        campaign_id: theirs.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Sent,
        dispatched_at: Some(days_ago(1)),
        opened_at: Some(laravel::now().timestamp()),
    })
    .await?;
    support::contact(&other, "Theirs", None).await?;
    create!(ContactList {
        team_id: other.id,
        user_id: Some(user.id),
        name: "Theirs",
    })
    .await?;
    create!(EmailTemplate {
        team_id: other.id,
        user_id: Some(user.id),
        name: "Theirs",
        body: "<p>Hi</p>",
    })
    .await?;
    create!(TemplateFolder {
        team_id: other.id,
        user_id: Some(user.id),
        name: "Theirs",
    })
    .await?;
    connection(
        &other,
        &user,
        "Theirs",
        MailerConnectionStatus::Active,
        Some("SMTPException"),
    )
    .await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("metrics.emails_sent", 0)
        .equals("metrics.open_rate", Value::Null)
        .equals("metrics.reply_rate", Value::Null)
        .equals("metrics.active_campaigns", 0)
        .equals("metrics.emails_sent_delta", Value::Null)
        .equals("metrics.open_rate_delta", Value::Null)
        .equals("metrics.reply_rate_delta", Value::Null)
        .equals("jumpBackIn.contacts", 0)
        .equals("jumpBackIn.lists", 0)
        .equals("jumpBackIn.active_campaigns", 0)
        .equals("jumpBackIn.draft_campaigns", 0)
        .equals("jumpBackIn.templates", 0)
        .equals("jumpBackIn.template_folders", 0)
        .equals("jumpBackIn.connections", 0)
        .equals("jumpBackIn.connections_needing_attention", 0)
        .has_count("mailerConnections", 0);

    Ok(())
}

#[laravel::test]
async fn every_connection_that_cannot_send_needs_attention(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    let states: [(MailerConnectionStatus, Option<&str>); 5] = [
        (MailerConnectionStatus::Active, None),
        (MailerConnectionStatus::Active, Some("SMTPException")),
        (MailerConnectionStatus::Pending, None),
        (MailerConnectionStatus::Deactivated, None),
        (MailerConnectionStatus::Disconnected, None),
    ];

    for (index, (status, exception)) in states.into_iter().enumerate() {
        connection(&team, &user, &format!("Connection {index}"), status, exception).await?;
    }

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .equals("jumpBackIn.connections", 5)
        .equals("jumpBackIn.connections_needing_attention", 4);

    Ok(())
}

#[laravel::test]
async fn a_team_with_no_connections_gets_an_empty_payload(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.get(url(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .has_count("mailerConnections", 0)
        .equals("jumpBackIn.connections", 0)
        .equals("jumpBackIn.connections_needing_attention", 0)
        .equals("setup.has_connection", false)
        .equals("can.create", true);

    Ok(())
}
