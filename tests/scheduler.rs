mod support;

use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, EmailStatus, Recipient, RecipientStatus, Team,
};
use app::services::mail::CampaignStepScheduler;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Time;
use serde_json::{Value, json};

struct Window {
    campaign: Campaign,
    recipient: Recipient,
}

/// An active campaign whose first step sends on day 0 at the given local time.
async fn window_campaign(
    settings: Value,
    started_at: &str,
    recipient_timezone: Option<&str>,
    step_time: Time,
) -> laravel::Result<Window> {
    let team = Team::factory().create().await?;

    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
        timezone: "UTC",
        started_at: Some(started_at.parse::<Timestamp>().unwrap()),
        settings: Some(settings),
    })
    .await?;

    create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        body: "<p>Hi</p>",
        day: Some(0),
        time: Some(step_time),
    })
    .await?;

    let contact = create!(Contact {
        team_id: team.id,
        name: "Ada"
    })
    .await?;

    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
        timezone: recipient_timezone.map(str::to_owned),
    })
    .await?;

    Ok(Window { campaign, recipient })
}

/// Schedule the campaign's first step and return the resulting UTC send time.
async fn scheduled_at(window: &Window) -> laravel::Result<String> {
    CampaignStepScheduler::schedule_first_steps(&window.campaign).await?;

    let email = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(window.recipient.id))
        .sole()
        .await?;

    Ok(email.scheduled_at.expect("the email is scheduled").to_string())
}

fn nine() -> Time {
    Time::constant(9, 0, 0, 0)
}

fn all_days() -> Value {
    json!([1, 2, 3, 4, 5, 6, 7])
}

#[laravel::test]
async fn an_unrestricted_campaign_keeps_the_step_time(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(
        json!({ "sending_days": all_days(), "sending_hour_from": 0, "sending_hour_to": 0 }),
        "2026-01-05T00:00:00Z",
        None,
        nine(),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-05T09:00:00Z");

    Ok(())
}

#[laravel::test]
async fn a_weekday_window_moves_a_weekend_send_to_the_next_allowed_day(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-02T08:00:00Z".parse::<Timestamp>().unwrap());

    // 2026-01-03 is a Saturday; the next allowed weekday is Monday 2026-01-05.
    let window = window_campaign(
        json!({ "sending_days": [1, 2, 3, 4, 5] }),
        "2026-01-03T00:00:00Z",
        None,
        nine(),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-05T09:00:00Z");

    Ok(())
}

#[laravel::test]
async fn an_hour_window_moves_an_early_send_to_the_opening_hour(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(
        json!({ "sending_days": all_days(), "sending_hour_from": 9, "sending_hour_to": 17 }),
        "2026-01-05T00:00:00Z",
        None,
        Time::constant(6, 0, 0, 0),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-05T09:00:00Z");

    Ok(())
}

#[laravel::test]
async fn an_hour_window_moves_a_send_after_the_window_to_the_next_day(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(
        json!({ "sending_days": all_days(), "sending_hour_from": 9, "sending_hour_to": 17 }),
        "2026-01-05T00:00:00Z",
        None,
        Time::constant(18, 0, 0, 0),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-06T09:00:00Z");

    Ok(())
}

#[laravel::test]
async fn a_23_to_0_window_only_allows_the_last_hour_of_the_day(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(
        json!({ "sending_days": all_days(), "sending_hour_from": 23, "sending_hour_to": 0 }),
        "2026-01-05T00:00:00Z",
        None,
        nine(),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-05T23:00:00Z");

    Ok(())
}

#[laravel::test]
async fn the_campaign_timezone_decides_the_local_hour_when_the_recipient_has_none(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(
        json!({ "sending_days": all_days() }),
        "2026-01-05T00:00:00Z",
        None,
        nine(),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-05T09:00:00Z");

    Ok(())
}

#[laravel::test]
async fn a_recipients_own_timezone_overrides_the_campaign_timezone(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    // 09:00 in Auckland (UTC+13 in January) is 20:00 the previous day in UTC.
    let window = window_campaign(
        json!({ "sending_days": all_days() }),
        "2026-01-05T00:00:00Z",
        Some("Pacific/Auckland"),
        nine(),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-04T20:00:00Z");

    Ok(())
}

#[laravel::test]
async fn the_sending_window_is_evaluated_in_the_recipient_timezone(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    // 09:00 in New York on the campaign's start day is a Sunday, so the weekday window pushes it
    // to Monday 09:00 in New York, which is 14:00 UTC.
    let window = window_campaign(
        json!({ "sending_days": [1, 2, 3, 4, 5] }),
        "2026-01-05T00:00:00Z",
        Some("America/New_York"),
        nine(),
    )
    .await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-05T14:00:00Z");

    Ok(())
}

#[laravel::test]
async fn a_send_time_in_the_past_falls_back_to_the_next_minute(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-06T12:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(json!({}), "2026-01-05T00:00:00Z", None, nine()).await?;

    assert_eq!(scheduled_at(&window).await?, "2026-01-06T12:01:00Z");

    Ok(())
}

#[laravel::test]
async fn seeding_twice_creates_each_first_email_once(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(json!({}), "2026-01-05T00:00:00Z", None, nine()).await?;

    assert_eq!(CampaignStepScheduler::schedule_first_steps(&window.campaign).await?, 1);
    assert_eq!(CampaignStepScheduler::schedule_first_steps(&window.campaign).await?, 0);
    assert_eq!(CampaignEmail::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_next_step_is_scheduled_from_the_campaign_baseline_and_the_last_completes_the_recipient(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-01-04T00:00:00Z".parse::<Timestamp>().unwrap());

    let window = window_campaign(json!({}), "2026-01-05T00:00:00Z", None, nine()).await?;
    let second = create!(CampaignStep {
        campaign_id: window.campaign.id,
        sequence: 2,
        body: "<p>Again</p>",
        day: Some(3),
        time: Some(Time::constant(10, 30, 0, 0)),
    })
    .await?;

    CampaignStepScheduler::schedule_first_steps(&window.campaign).await?;

    let first = CampaignEmail::query().sole().await?;

    CampaignStepScheduler::schedule_next_step(&first).await?;
    // Scheduling again does not duplicate the follow-up.
    CampaignStepScheduler::schedule_next_step(&first).await?;

    let followup = CampaignEmail::query()
        .filter(CampaignEmail::campaign_step_id.eq(second.id))
        .sole()
        .await?;

    assert_eq!(followup.status, EmailStatus::Scheduled);
    assert_eq!(followup.recipient_id, window.recipient.id);
    assert_eq!(followup.scheduled_at.unwrap().to_string(), "2026-01-08T10:30:00Z");

    CampaignStepScheduler::schedule_next_step(&followup).await?;

    let recipient = Recipient::find_or_fail(window.recipient.id).await?;

    assert_eq!(recipient.status, RecipientStatus::Completed);
    assert!(recipient.last_delivered_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_recipient_who_joined_late_is_counted_from_when_they_joined(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-01-10T00:00:00Z".parse::<Timestamp>().unwrap());

    let mut window = window_campaign(json!({}), "2026-01-05T00:00:00Z", None, nine()).await?;

    update!(window.recipient {
        created_at: Some("2026-01-12T15:00:00Z".parse::<Timestamp>().unwrap())
    })
    .await?;

    assert_eq!(
        CampaignStepScheduler::baseline_for(&window.campaign, Some(&window.recipient)).to_string(),
        "2026-01-12T15:00:00Z"
    );
    assert_eq!(scheduled_at(&window).await?, "2026-01-12T09:00:00Z");

    Ok(())
}
