mod support;

use app::jobs::SendEmail;
use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, EmailStatus, MailerConnection, MailerType,
    Recipient, Team,
};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use support::mail::{connection, smtp_settings};

fn minutes_ago(minutes: i64) -> Timestamp {
    laravel::now().timestamp().checked_sub(minutes.minutes()).unwrap()
}

async fn campaign(
    team: &Team,
    status: CampaignStatus,
    connection: Option<&MailerConnection>,
) -> laravel::Result<Campaign> {
    create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: status,
        mailer_connection_id: connection.map(|connection| connection.id),
    })
    .await
}

async fn step(campaign: &Campaign) -> laravel::Result<CampaignStep> {
    create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        body: "<p>Hi</p>",
        day: Some(0),
    })
    .await
}

async fn due_email(
    campaign: &Campaign,
    step: &CampaignStep,
    connection: Option<&MailerConnection>,
    scheduled_at: Timestamp,
) -> laravel::Result<CampaignEmail> {
    let contact = create!(Contact {
        team_id: campaign.team_id,
        name: "Ada"
    })
    .await?;

    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
    })
    .await?;

    create!(CampaignEmail {
        campaign_id: campaign.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        mailer_connection_id: connection.map(|connection| connection.id),
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Scheduled,
        scheduled_at: Some(scheduled_at),
    })
    .await
}

async fn smtp(team: &Team) -> laravel::Result<MailerConnection> {
    connection(team, MailerType::Smtp, smtp_settings()).await
}

#[laravel::test]
async fn dispatches_send_jobs_for_due_emails_on_active_campaigns(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = Team::factory().create().await?;

    let active = campaign(&team, CampaignStatus::Active, None).await?;
    let step_one = step(&active).await?;
    let due = due_email(&active, &step_one, None, minutes_ago(1)).await?;
    let future = due_email(
        &active,
        &step_one,
        None,
        laravel::now().timestamp().checked_add(1.hours()).unwrap(),
    )
    .await?;

    let stopped = campaign(&team, CampaignStatus::Stopped, None).await?;
    let stopped_step = step(&stopped).await?;
    let stopped_email = due_email(&stopped, &stopped_step, None, minutes_ago(1)).await?;

    app.command("campaigns:dispatch-due")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 1");

    queue.assert_pushed_times::<SendEmail>(1);
    queue.assert_pushed_where::<SendEmail>(|job| job.email.id == due.id);
    assert_ne!(future.id, due.id);
    assert_ne!(stopped_email.id, due.id);

    Ok(())
}

#[laravel::test]
async fn dispatches_at_most_one_email_per_interval_for_a_spaced_connection(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = Team::factory().create().await?;

    let mut spaced = smtp(&team).await?;
    let mut waiting = smtp(&team).await?;
    let unspaced = smtp(&team).await?;

    update!(spaced {
        min_seconds_between_sends: Some(60)
    })
    .await?;
    update!(waiting {
        min_seconds_between_sends: Some(60),
        last_sent_at: Some(laravel::now().timestamp().checked_sub(30.seconds()).unwrap()),
    })
    .await?;

    let campaign = campaign(&team, CampaignStatus::Active, Some(&spaced)).await?;
    let step = step(&campaign).await?;

    let first = due_email(&campaign, &step, None, minutes_ago(2)).await?;
    let second = due_email(&campaign, &step, None, minutes_ago(1)).await?;
    let waiting_email = due_email(&campaign, &step, Some(&waiting), minutes_ago(1)).await?;
    let unspaced_one = due_email(&campaign, &step, Some(&unspaced), minutes_ago(1)).await?;
    let unspaced_two = due_email(&campaign, &step, Some(&unspaced), minutes_ago(1)).await?;

    app.command("campaigns:dispatch-due")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 3");

    queue.assert_pushed_times::<SendEmail>(3);
    queue.assert_pushed_where::<SendEmail>(|job| job.email.id == first.id);
    queue.assert_pushed_where::<SendEmail>(|job| job.email.id == unspaced_one.id);
    queue.assert_pushed_where::<SendEmail>(|job| job.email.id == unspaced_two.id);
    assert_ne!(second.id, waiting_email.id);

    Ok(())
}

#[laravel::test]
async fn a_spaced_connection_backlog_does_not_crowd_out_other_connections(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = Team::factory().create().await?;

    let mut spaced = smtp(&team).await?;
    let other = smtp(&team).await?;

    update!(spaced {
        min_seconds_between_sends: Some(60)
    })
    .await?;

    let campaign = campaign(&team, CampaignStatus::Active, None).await?;
    let step = step(&campaign).await?;
    let mut backlog = Vec::new();

    for _ in 0..201 {
        backlog.push(due_email(&campaign, &step, Some(&spaced), minutes_ago(10)).await?.id);
    }

    let other_email = due_email(&campaign, &step, Some(&other), minutes_ago(1)).await?;

    app.command("campaigns:dispatch-due")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 2");

    queue.assert_pushed_times::<SendEmail>(2);
    queue.assert_pushed_where::<SendEmail>(|job| job.email.id == other_email.id);
    queue.assert_pushed_where::<SendEmail>(|job| backlog.contains(&job.email.id));

    Ok(())
}

#[laravel::test]
async fn a_capped_connection_backlog_does_not_crowd_out_other_connections(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-02-02T10:00:00Z".parse::<Timestamp>().unwrap());

    let queue = queue::fake();
    let team = Team::factory().create().await?;

    let mut capped = smtp(&team).await?;
    let other = smtp(&team).await?;

    update!(capped {
        sending_limit: Some(50),
        sent_count: 50,
        sending_limit_refreshed_at: Some(laravel::now().timestamp().checked_add(14.hours()).unwrap()),
    })
    .await?;

    // The backlog sends through its campaign's connection.
    let campaign = campaign(&team, CampaignStatus::Active, Some(&capped)).await?;
    let step = step(&campaign).await?;
    let mut backlog = Vec::new();

    for _ in 0..201 {
        backlog.push(due_email(&campaign, &step, None, minutes_ago(10)).await?.id);
    }

    let other_email = due_email(&campaign, &step, Some(&other), minutes_ago(1)).await?;

    app.command("campaigns:dispatch-due")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 1");

    queue.assert_pushed_times::<SendEmail>(1);
    queue.assert_pushed_where::<SendEmail>(|job| job.email.id == other_email.id);

    // Once the limit refreshes the backlog is dispatched again.
    app.travel(15.hours());

    app.command("campaigns:dispatch-due")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 200");

    queue.assert_pushed_where::<SendEmail>(|job| backlog.contains(&job.email.id));

    Ok(())
}

#[laravel::test]
async fn reports_gracefully_when_nothing_is_due(app: Application) {
    let queue = queue::fake();

    app.command("campaigns:dispatch-due")
        .await
        .assert_successful()
        .assert_error_output_contains("No campaign emails are due.");

    queue.assert_nothing_pushed();
}

#[laravel::test]
async fn a_due_email_is_not_queued_twice_while_its_send_is_still_queued(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = Team::factory().create().await?;
    let campaign = campaign(&team, CampaignStatus::Active, None).await?;
    let step = step(&campaign).await?;

    due_email(&campaign, &step, None, minutes_ago(1)).await?;

    for _ in 0..3 {
        app.command("campaigns:dispatch-due").await.assert_successful();
    }

    queue.assert_pushed_times::<SendEmail>(1);

    Ok(())
}
