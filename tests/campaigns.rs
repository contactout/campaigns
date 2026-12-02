mod support;

use std::collections::BTreeMap;

use app::actions::campaigns::{
    DEFERRED_FOR_CONNECTION, add_recipients, delete_step, reorder_steps, resume_deferred_emails,
};
use app::jobs::SeedCampaignEmails;
use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, ContactField, ContactList, ContactStatus,
    EmailStatus, EmailTemplate, LinkClick, MailerConnection, MailerConnectionStatus, MailerType, Recipient,
    RecipientStatus, Signature, Team, TrackedLink, Unsubscribe, User,
};
use app::services::mail::CampaignStepScheduler;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

fn url(team: &Team, path: &str) -> String {
    format!("/{}/{path}", team.slug)
}

fn campaign_url(team: &Team, campaign: &Campaign, path: &str) -> String {
    if path.is_empty() {
        url(team, &format!("campaigns/{}", campaign.id))
    } else {
        url(team, &format!("campaigns/{}/{path}", campaign.id))
    }
}

fn toast(kind: &str, message: &str) -> Value {
    json!({ "type": kind, "message": message })
}

fn ok(message: &str) -> Value {
    toast("success", message)
}

fn ids(field: &str, values: &[i64]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|value| (format!("{field}[]"), value.to_string()))
        .collect()
}

async fn campaign(team: &Team, name: &str) -> laravel::Result<Campaign> {
    create!(Campaign {
        team_id: team.id,
        name: name
    })
    .await
}

async fn campaign_with(team: &Team, status: CampaignStatus) -> laravel::Result<Campaign> {
    create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: status,
        timezone: "UTC",
        started_at: if status == CampaignStatus::Active {
            Some(laravel::now().timestamp())
        } else {
            None
        },
    })
    .await
}

async fn step(campaign: &Campaign, sequence: i64, subject: &str) -> laravel::Result<CampaignStep> {
    create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: sequence,
        subject: subject,
        body: "<p>Body</p>",
        day: Some(0),
    })
    .await
}

async fn timed_step(campaign: &Campaign, sequence: i64, day: i64) -> laravel::Result<CampaignStep> {
    create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: sequence,
        subject: "Subject",
        body: "<p>Body</p>",
        day: Some(day),
        time: Some(laravel::time::civil::Time::constant(9, 0, 0, 0)),
    })
    .await
}

async fn contact(team: &Team, name: &str) -> laravel::Result<Contact> {
    support::contact(team, name, None).await
}

async fn recipient(campaign: &Campaign, contact: &Contact) -> laravel::Result<Recipient> {
    create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
    })
    .await
}

async fn recipient_of(team: &Team, campaign: &Campaign) -> laravel::Result<Recipient> {
    let contact = contact(team, "Contact").await?;

    recipient(campaign, &contact).await
}

async fn email(
    campaign: &Campaign,
    step: &CampaignStep,
    recipient: &Recipient,
    status: EmailStatus,
) -> laravel::Result<CampaignEmail> {
    let dispatched = !matches!(status, EmailStatus::Pending | EmailStatus::Scheduled);

    create!(CampaignEmail {
        campaign_id: campaign.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        tracker: CampaignEmail::new_tracker(),
        status: status,
        dispatched_at: if dispatched {
            Some(laravel::now().timestamp())
        } else {
            None
        },
    })
    .await
}

async fn mailer(
    team: &Team,
    name: &str,
    status: MailerConnectionStatus,
    exception: Option<&str>,
) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        name: name,
        mailer_type: MailerType::Smtp,
        status: status,
        exception_type: exception.map(str::to_owned),
    })
    .await
}

async fn fresh_campaign(campaign: &Campaign) -> laravel::Result<Campaign> {
    Campaign::find_or_fail(campaign.id).await
}

async fn recipient_count(campaign: &Campaign) -> laravel::Result<u64> {
    Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .count()
        .await
}

async fn email_count() -> laravel::Result<u64> {
    CampaignEmail::query().count().await
}

/// The subjects of the campaign's steps, in order.
async fn subjects(campaign: &Campaign) -> laravel::Result<Vec<(i64, String)>> {
    Ok(campaign
        .ordered_steps()
        .await?
        .into_iter()
        .map(|step| (step.sequence, step.subject))
        .collect())
}

fn at(timestamp: &str) -> Timestamp {
    timestamp.parse().unwrap()
}

// ---------------------------------------------------------------------------------------------
// Campaign CRUD and pages
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn guests_are_redirected_and_non_members_cannot_use_campaigns(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;

    app.get(url(&team, "campaigns")).await.assert_redirect_to("/login");

    app.get(url(&team, "campaigns"))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post(url(&team, "campaigns"))
        .acting_as(&user)
        .form([("name", "Nope"), ("timezone", "UTC")])
        .await
        .assert_forbidden();

    app.assert_database_empty("campaigns").await;

    Ok(())
}

#[laravel::test]
async fn members_list_only_their_teams_campaigns(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = support::team_for(&user, app::models::TeamRole::Member).await?;

    let launch = campaign(&team, "Launch").await?;
    step(&launch, 1, "First").await?;
    campaign(&other, "Hidden").await?;

    app.get(url(&team, "campaigns"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("campaigns/index")
        .has_count("campaigns.data", 1)
        .equals("campaigns.data.0.name", "Launch")
        .equals("campaigns.data.0.status", "Draft")
        .equals("campaigns.data.0.status_label", "Draft")
        .equals("campaigns.data.0.steps_count", 1)
        .equals("campaigns.data.0.recipients_count", 0)
        .has_count("statuses", 5)
        .equals("can.create", true);

    Ok(())
}

#[laravel::test]
async fn campaigns_with_identical_timestamps_have_deterministic_non_overlapping_pages(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let timestamp = at("2026-03-01T10:00:00Z");

    let make = |created_at: Timestamp| {
        let team = team.clone();

        async move {
            create!(Campaign {
                team_id: team.id,
                name: "Campaign",
                created_at: Some(created_at),
            })
            .await
        }
    };

    let newer = make(timestamp.checked_add(24.hours())?).await?;
    let mut same = Vec::new();

    for _ in 0..30 {
        same.push(make(timestamp).await?);
    }

    let older = make(timestamp.checked_sub(24.hours())?).await?;

    let mut expected = vec![newer.id];
    expected.extend(same.iter().rev().map(|campaign| campaign.id));
    expected.push(older.id);

    for page in [1usize, 2] {
        let slice: Vec<i64> = expected.iter().copied().skip((page - 1) * 25).take(25).collect();
        let response = app
            .get(url(&team, &format!("campaigns?page={page}")))
            .acting_as(&user)
            .await;
        let inertia = response.assert_ok().assert_inertia();

        inertia
            .equals("campaigns.total", 32)
            .equals("campaigns.current_page", page)
            .has_count("campaigns.data", slice.len());

        for (index, id) in slice.iter().enumerate() {
            inertia.equals(&format!("campaigns.data.{index}.id"), *id);
        }
    }

    Ok(())
}

#[laravel::test]
async fn campaign_search_keeps_the_status_filter_and_team_scope(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    let matching = campaign(&team, "Launch").await?;
    create!(Campaign {
        team_id: team.id,
        name: "Launch active",
        status: CampaignStatus::Active,
    })
    .await?;
    campaign(&team, "Other").await?;
    campaign(&Team::factory().create().await?, "Launch").await?;

    app.get(url(&team, "campaigns?q=Launch&status=Draft"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("filters.q", "Launch")
        .equals("filters.status", "Draft")
        .equals("campaigns.current_page", 1)
        .has_count("campaigns.data", 1)
        .equals("campaigns.data.0.id", matching.id);

    app.get(url(&team, "campaigns?q=missing&status=Draft"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.q", "missing")
        .has_count("campaigns.data", 0);

    app.get(url(&team, "campaigns?q=&status=Draft"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.q", Value::Null)
        .equals("filters.status", "Draft")
        .has_count("campaigns.data", 2);

    Ok(())
}

#[laravel::test]
async fn members_create_a_campaign(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.post(url(&team, "campaigns"))
        .acting_as(&user)
        .form([("name", "Launch"), ("timezone", "UTC")])
        .await
        .assert_redirect()
        .assert_session_where::<Value>("_flash", |_| true);

    let campaign = Campaign::query()
        .filter(Campaign::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    assert_eq!(campaign.status, CampaignStatus::Draft);
    assert_eq!(campaign.user_id, Some(user.id));
    assert_eq!(campaign.name, "Launch");
    assert_eq!(campaign.timezone, "UTC");

    app.get(url(&team, &format!("campaigns/{}", campaign.id)))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("campaigns/show")
        .equals("campaign.id", campaign.id)
        .equals("campaign.name", "Launch")
        .equals("can.update", true);

    Ok(())
}

#[laravel::test]
async fn creating_a_campaign_flashes_and_redirects_to_it(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    let response = app
        .post(url(&team, "campaigns"))
        .acting_as(&user)
        .form([("name", "Launch"), ("timezone", "UTC")])
        .follow_redirects()
        .await;

    response
        .assert_ok()
        .assert_inertia()
        .component("campaigns/show")
        .flash("toast", ok("Campaign created."));

    Ok(())
}

#[laravel::test]
async fn a_campaign_needs_a_name_and_a_valid_timezone(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.post(url(&team, "campaigns"))
        .acting_as(&user)
        .from(&url(&team, "campaigns"))
        .form([("name", ""), ("timezone", "Mars/Olympus")])
        .await
        .assert_invalid(&["name", "timezone"]);

    app.assert_database_empty("campaigns").await;

    Ok(())
}

#[laravel::test]
async fn a_campaign_can_only_use_a_mailer_connection_from_its_own_team(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let foreign = mailer(
        &Team::factory().create().await?,
        "Foreign",
        MailerConnectionStatus::Active,
        None,
    )
    .await?;
    let foreign_id = foreign.id.to_string();

    app.post(url(&team, "campaigns"))
        .acting_as(&user)
        .from(&url(&team, "campaigns"))
        .form([
            ("name", "Launch"),
            ("timezone", "UTC"),
            ("mailer_connection_id", foreign_id.as_str()),
        ])
        .await
        .assert_invalid(&["mailer_connection_id"]);

    app.assert_database_empty("campaigns").await;

    Ok(())
}

#[laravel::test]
async fn members_view_a_campaign_with_its_steps_and_stats(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let launch = campaign(&team, "Launch").await?;
    step(&launch, 1, "First").await?;

    app.get(campaign_url(&team, &launch, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("campaigns/show")
        .equals("campaign.name", "Launch")
        .has_count("steps", 1)
        .equals("steps.0.subject", "First")
        .equals("stats.steps_count", 1)
        .equals("stats.recipients_count", 0)
        .equals("campaign.settings.sending_days", json!([1, 2, 3, 4, 5, 6, 7]))
        .equals("campaign.settings.sending_hour_from", 0)
        .equals("campaign.settings.sending_hour_to", 0)
        .equals("campaign.settings.open_tracking", true)
        .equals("campaign.settings.link_tracking", true);

    Ok(())
}

#[laravel::test]
async fn recipients_with_identical_timestamps_have_deterministic_non_overlapping_pages(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let timestamp = at("2026-03-01T10:00:00Z");

    let make = |created_at: Timestamp| {
        let campaign = campaign.clone();
        let team = team.clone();

        async move {
            let contact = support::contact(&team, "Contact", None).await?;

            create!(Recipient {
                campaign_id: campaign.id,
                contact_id: contact.id,
                created_at: Some(created_at),
            })
            .await
        }
    };

    let newer = make(timestamp.checked_add(24.hours())?).await?;
    let mut same = Vec::new();

    for _ in 0..30 {
        same.push(make(timestamp).await?);
    }

    let older = make(timestamp.checked_sub(24.hours())?).await?;

    let mut expected = vec![newer.id];
    expected.extend(same.iter().rev().map(|recipient| recipient.id));
    expected.push(older.id);

    for page in [1usize, 2] {
        let slice: Vec<i64> = expected.iter().copied().skip((page - 1) * 25).take(25).collect();
        let response = app
            .get(campaign_url(&team, &campaign, &format!("?recipients_page={page}")).replace("/?", "?"))
            .acting_as(&user)
            .await;
        let inertia = response.assert_ok().assert_inertia();

        inertia
            .equals("recipients.total", 32)
            .equals("recipients.current_page", page)
            .has_count("recipients.data", slice.len());

        for (index, id) in slice.iter().enumerate() {
            inertia.equals(&format!("recipients.data.{index}.id"), *id);
        }
    }

    Ok(())
}

#[laravel::test]
async fn the_campaign_stats_count_opens_clicks_and_unsubscribes(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = step(&campaign, 1, "First").await?;
    let recipient = recipient_of(&team, &campaign).await?;
    let mut sent = email(&campaign, &first, &recipient, EmailStatus::Opened).await?;

    update!(sent {
        opened_at: Some(laravel::now().timestamp())
    })
    .await?;

    let link = create!(TrackedLink {
        campaign_email_id: sent.id,
        url: "https://example.com",
        hash: "abc",
    })
    .await?;

    create!(LinkClick {
        tracked_link_id: link.id,
        campaign_email_id: sent.id,
        recipient_id: recipient.id,
        clicked_at: laravel::now().timestamp(),
    })
    .await?;

    create!(Unsubscribe {
        team_id: team.id,
        campaign_id: campaign.id,
        recipient_id: recipient.id,
        email: "ada@example.com",
    })
    .await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stats.opened", 1)
        .equals("stats.clicked", 1)
        .equals("stats.unsubscribed", 1)
        .equals("stats.emails_sent", 1);

    Ok(())
}

#[laravel::test]
async fn the_sent_stat_counts_every_dispatched_email_whatever_happened_after(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = step(&campaign, 1, "First").await?;

    for status in [
        EmailStatus::Sent,
        EmailStatus::Opened,
        EmailStatus::Replied,
        EmailStatus::Bounced,
    ] {
        let recipient = recipient_of(&team, &campaign).await?;
        email(&campaign, &first, &recipient, status).await?;
    }

    let waiting = recipient_of(&team, &campaign).await?;
    email(&campaign, &first, &waiting, EmailStatus::Scheduled).await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("stats.emails_sent", 4);

    Ok(())
}

#[laravel::test]
async fn members_update_a_campaign(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Old name").await?;

    app.patch(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .form([("name", "New name"), ("timezone", "Europe/London")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("campaigns/show")
        .flash("toast", ok("Campaign updated."));

    let campaign = fresh_campaign(&campaign).await?;

    assert_eq!(campaign.name, "New name");
    assert_eq!(campaign.timezone, "Europe/London");

    Ok(())
}

#[laravel::test]
async fn members_save_sending_window_and_tracking_settings(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    let mut form = vec![
        ("name".to_owned(), "Campaign".to_owned()),
        ("timezone".to_owned(), "UTC".to_owned()),
        ("settings[sending_hour_from]".to_owned(), "9".to_owned()),
        ("settings[sending_hour_to]".to_owned(), "17".to_owned()),
        ("settings[open_tracking]".to_owned(), "0".to_owned()),
        ("settings[link_tracking]".to_owned(), "0".to_owned()),
    ];
    form.extend(ids("settings[sending_days]", &[1, 2, 3, 4, 5]));

    app.patch(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect();

    let settings = fresh_campaign(&campaign).await?.settings.expect("settings are saved");

    assert_eq!(settings["sending_days"], json!([1, 2, 3, 4, 5]));
    assert_eq!(settings["sending_hour_from"], 9);
    assert_eq!(settings["sending_hour_to"], 17);
    assert_eq!(settings["open_tracking"], false);
    assert_eq!(settings["link_tracking"], false);

    Ok(())
}

#[laravel::test]
async fn updating_a_campaign_without_settings_leaves_them_untouched(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        settings: Some(json!({ "sending_days": [1, 2, 3, 4, 5], "sending_hour_from": 9, "sending_hour_to": 17 })),
    })
    .await?;

    app.patch(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .form([("name", "Renamed"), ("timezone", "UTC")])
        .await
        .assert_redirect();

    let campaign = fresh_campaign(&campaign).await?;
    let settings = campaign.settings.expect("settings are kept");

    assert_eq!(campaign.name, "Renamed");
    assert_eq!(settings["sending_days"], json!([1, 2, 3, 4, 5]));
    assert_eq!(settings["sending_hour_to"], 17);

    Ok(())
}

#[laravel::test]
async fn an_invalid_sending_hour_range_is_rejected(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    let mut form = vec![
        ("name".to_owned(), "Campaign".to_owned()),
        ("timezone".to_owned(), "UTC".to_owned()),
        ("settings[sending_hour_from]".to_owned(), "17".to_owned()),
        ("settings[sending_hour_to]".to_owned(), "9".to_owned()),
    ];
    form.extend(ids("settings[sending_days]", &[1, 2, 3, 4, 5]));

    app.patch(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form(form)
        .await
        .assert_invalid_messages(&[(
            "settings.sending_hour_to",
            "The last send hour must be later than the first, or both 00:00 for no restriction.",
        )]);

    assert!(fresh_campaign(&campaign).await?.settings.is_none());

    Ok(())
}

#[laravel::test]
async fn settings_need_at_least_one_sending_day(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    app.patch(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form([
            ("name", "Campaign"),
            ("timezone", "UTC"),
            ("settings[sending_hour_from]", "0"),
            ("settings[sending_hour_to]", "0"),
        ])
        .await
        .assert_invalid(&["settings.sending_days"]);

    Ok(())
}

#[laravel::test]
async fn members_delete_a_campaign_and_its_steps(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    step(&campaign, 1, "First").await?;

    app.delete(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_redirect_to(url(&team, "campaigns"));

    app.assert_database_empty("campaigns").await;
    app.assert_database_empty("campaign_steps").await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_campaign_flashes_a_toast(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    app.delete(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("campaigns/index")
        .flash("toast", ok("Campaign deleted."));

    Ok(())
}

#[laravel::test]
async fn a_campaign_needs_a_step_before_it_can_be_started(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    app.post(campaign_url(&team, &campaign, "start"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .await
        .assert_invalid(&["campaign"]);

    let campaign = fresh_campaign(&campaign).await?;

    assert_eq!(campaign.status, CampaignStatus::Draft);
    assert!(campaign.started_at.is_none());

    Ok(())
}

#[laravel::test]
async fn starting_a_campaign_activates_it_and_queues_the_seeding(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    step(&campaign, 1, "First").await?;
    let queue = queue::fake();

    app.post(campaign_url(&team, &campaign, "start"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Campaign started."));

    let started = fresh_campaign(&campaign).await?;

    assert_eq!(started.status, CampaignStatus::Active);
    assert!(started.started_at.is_some());
    queue.assert_pushed_where::<SeedCampaignEmails>(|job| job.campaign.id == campaign.id);

    Ok(())
}

#[laravel::test]
async fn starting_a_stopped_campaign_flashes_that_it_was_resumed(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Stopped).await?;
    step(&campaign, 1, "First").await?;
    let _queue = queue::fake();

    app.post(campaign_url(&team, &campaign, "start"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Campaign resumed."));

    assert_eq!(fresh_campaign(&campaign).await?.status, CampaignStatus::Active);

    Ok(())
}

#[laravel::test]
async fn restarting_a_stopped_campaign_keeps_the_sequence_anchored_to_the_first_start(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let _queue = queue::fake();

    app.travel_to(at("2026-01-05T08:00:00Z"));

    let campaign = campaign(&team, "Campaign").await?;
    let late = timed_step(&campaign, 1, 14).await?;
    let back = campaign_url(&team, &campaign, "");

    app.post(campaign_url(&team, &campaign, "start"))
        .acting_as(&user)
        .from(&back)
        .await
        .assert_redirect();

    app.travel_to(at("2026-01-10T08:00:00Z"));
    app.post(campaign_url(&team, &campaign, "stop"))
        .acting_as(&user)
        .from(&back)
        .await
        .assert_redirect();

    app.travel_to(at("2026-01-11T08:00:00Z"));
    app.post(campaign_url(&team, &campaign, "start"))
        .acting_as(&user)
        .from(&back)
        .await
        .assert_redirect();

    let campaign = fresh_campaign(&campaign).await?;

    assert_eq!(campaign.started_at, Some(at("2026-01-05T08:00:00Z")));
    assert_eq!(
        CampaignStepScheduler::scheduled_at_for(&campaign, &late, None)?,
        at("2026-01-19T09:00:00Z")
    );

    Ok(())
}

#[laravel::test]
async fn only_active_campaigns_can_be_stopped(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let draft = campaign(&team, "Draft").await?;
    step(&draft, 1, "First").await?;

    app.post(campaign_url(&team, &draft, "stop"))
        .acting_as(&user)
        .from(&campaign_url(&team, &draft, ""))
        .await
        .assert_invalid(&["campaign"]);

    assert_eq!(fresh_campaign(&draft).await?.status, CampaignStatus::Draft);

    let active = campaign_with(&team, CampaignStatus::Active).await?;

    app.post(campaign_url(&team, &active, "stop"))
        .acting_as(&user)
        .from(&campaign_url(&team, &active, ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Campaign stopped."));

    assert_eq!(fresh_campaign(&active).await?.status, CampaignStatus::Stopped);

    Ok(())
}

#[laravel::test]
async fn members_archive_a_campaign(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Active).await?;

    app.post(campaign_url(&team, &campaign, "archive"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Campaign archived."))
        .equals("campaign.status", "Archived")
        .equals("can.update", false)
        .equals("can.delete", true)
        .equals("can.duplicate", true);

    assert_eq!(fresh_campaign(&campaign).await?.status, CampaignStatus::Archived);

    Ok(())
}

#[laravel::test]
async fn members_duplicate_a_campaign_with_its_steps_in_order(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let mut launch = campaign_with(&team, CampaignStatus::Active).await?;
    update!(launch { name: "Launch" }).await?;
    step(&launch, 1, "First").await?;
    step(&launch, 2, "Second").await?;

    app.post(campaign_url(&team, &launch, "duplicate"))
        .acting_as(&user)
        .await
        .assert_redirect();

    let copy = Campaign::query()
        .filter(Campaign::team_id.eq(team.id) & Campaign::id.ne(launch.id))
        .first_or_fail()
        .await?;

    assert_eq!(copy.name, "Copy of Launch");
    assert_eq!(copy.status, CampaignStatus::Draft);
    assert!(copy.started_at.is_none());
    assert_eq!(
        subjects(&copy).await?,
        vec![(1, "First".to_owned()), (2, "Second".to_owned())]
    );

    app.post(campaign_url(&team, &launch, "duplicate"))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("campaigns/show")
        .flash("toast", ok("Campaign duplicated."));

    Ok(())
}

#[laravel::test]
async fn a_campaign_from_another_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let foreign = campaign(&Team::factory().create().await?, "Foreign").await?;
    let path = url(&team, &format!("campaigns/{}", foreign.id));

    app.get(&path).acting_as(&user).await.assert_not_found();
    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Hacked"), ("timezone", "UTC")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&user).await.assert_not_found();
    app.post(format!("{path}/start"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(format!("{path}/duplicate"))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(fresh_campaign(&foreign).await?.name, "Foreign");

    Ok(())
}

#[laravel::test]
async fn the_show_page_exposes_templates_signatures_and_placeholders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    create!(EmailTemplate {
        team_id: team.id,
        name: "Intro",
        subject: "Hi",
        body: "<p>Hello</p>",
    })
    .await?;
    create!(Signature {
        team_id: team.id,
        name: "Work",
        body: "Regards",
    })
    .await?;
    create!(ContactField {
        team_id: team.id,
        name: "company"
    })
    .await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("templates", 1)
        .equals("templates.0.name", "Intro")
        .has_count("signatures", 1)
        .equals("signatures.0.name", "Work")
        .has_count("placeholders", 4)
        .equals("placeholders.3.name", "company");

    Ok(())
}

#[laravel::test]
async fn the_index_and_show_pages_expose_the_teams_mailer_connections(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    mailer(&team, "Primary", MailerConnectionStatus::Active, None).await?;
    mailer(&team, "Backup", MailerConnectionStatus::Pending, None).await?;
    mailer(
        &Team::factory().create().await?,
        "Hidden",
        MailerConnectionStatus::Active,
        None,
    )
    .await?;
    let campaign = campaign(&team, "Campaign").await?;

    app.get(url(&team, "campaigns"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("campaigns/index")
        .has_count("mailerConnections", 2)
        .equals("mailerConnections.0.name", "Backup")
        .equals("mailerConnections.0.status", "Pending")
        .equals("mailerConnections.1.name", "Primary")
        .equals("mailerConnections.1.status_label", "Active")
        .missing("mailerConnections.0.smtp_setting");

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("mailerConnections", 2)
        .equals("mailerConnections.0.name", "Backup");

    Ok(())
}

#[laravel::test]
async fn the_show_page_counts_sent_opened_and_replied_per_step(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = step(&campaign, 1, "First").await?;
    let second = step(&campaign, 2, "Second").await?;
    let third = step(&campaign, 3, "Third").await?;

    async fn send(
        team: &Team,
        campaign: &Campaign,
        step: &CampaignStep,
        status: EmailStatus,
        opened: bool,
        replied: bool,
    ) -> laravel::Result<()> {
        let recipient = recipient_of(team, campaign).await?;
        let mut sent = email(campaign, step, &recipient, status).await?;

        update!(sent {
            opened_at: opened.then(|| laravel::now().timestamp()),
            replied_at: replied.then(|| laravel::now().timestamp()),
        })
        .await?;

        Ok(())
    }

    // Step one: four dispatched, three opened, one of those replied.
    send(&team, &campaign, &first, EmailStatus::Opened, true, false).await?;
    send(&team, &campaign, &first, EmailStatus::Opened, true, false).await?;
    send(&team, &campaign, &first, EmailStatus::Replied, true, true).await?;
    send(&team, &campaign, &first, EmailStatus::Sent, false, false).await?;
    // Step two: one dispatched, nothing opened.
    send(&team, &campaign, &second, EmailStatus::Sent, false, false).await?;
    // Step three: one of three opened, a non-integer rate.
    send(&team, &campaign, &third, EmailStatus::Opened, true, false).await?;
    send(&team, &campaign, &third, EmailStatus::Sent, false, false).await?;
    send(&team, &campaign, &third, EmailStatus::Sent, false, false).await?;

    // Another campaign's emails, including one that reuses this campaign's step id, must not
    // reach this campaign's metrics.
    let other = campaign_with(&team, CampaignStatus::Draft).await?;
    let other_step = step(&other, 1, "Other").await?;
    send(&team, &other, &other_step, EmailStatus::Opened, true, true).await?;
    send(&team, &other, &first, EmailStatus::Opened, true, false).await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("steps.0.metrics.sent", 4)
        .equals("steps.0.metrics.opened", 3)
        .equals("steps.0.metrics.replied", 1)
        .equals("steps.0.metrics.opened_rate", 75.0)
        .equals("steps.0.metrics.replied_rate", 25.0)
        .equals("steps.1.metrics.sent", 1)
        .equals("steps.1.metrics.opened_rate", 0.0)
        .equals("steps.1.metrics.replied_rate", 0.0)
        .equals("steps.2.metrics.opened_rate", 33.3)
        .equals("steps.2.metrics.replied_rate", 0.0);

    Ok(())
}

#[laravel::test]
async fn the_recipients_payload_derives_the_boards_status_labels(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = step(&campaign, 1, "First").await?;
    let base = at("2026-03-01T10:00:00Z");

    let make = |name: &'static str, status: RecipientStatus, minutes_ago: i64| {
        let campaign = campaign.clone();
        let team = team.clone();

        async move {
            let contact = support::contact(&team, name, None).await?;

            create!(Recipient {
                campaign_id: campaign.id,
                contact_id: contact.id,
                status: status,
                created_at: Some(base.checked_sub(minutes_ago.minutes())?),
            })
            .await
        }
    };

    let replied = make("Replied Person", RecipientStatus::Active, 6).await?;
    let bounced = make("Bounced Person", RecipientStatus::Active, 5).await?;
    make("Unsubscribed Person", RecipientStatus::Unsubscribed, 4).await?;
    let opened = make("Opened Person", RecipientStatus::Active, 3).await?;
    let contacted = make("Contacted Person", RecipientStatus::Active, 2).await?;
    make("Untouched Person", RecipientStatus::Active, 1).await?;

    let mut mail = email(&campaign, &first, &replied, EmailStatus::Replied).await?;
    update!(mail {
        opened_at: Some(laravel::now().timestamp()),
        replied_at: Some(laravel::now().timestamp()),
    })
    .await?;
    email(&campaign, &first, &bounced, EmailStatus::Bounced).await?;
    let mut mail = email(&campaign, &first, &opened, EmailStatus::Opened).await?;
    update!(mail {
        opened_at: Some(laravel::now().timestamp())
    })
    .await?;
    email(&campaign, &first, &contacted, EmailStatus::Sent).await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("recipients.data", 6)
        // Newest first.
        .equals("recipients.data.0.name", "Untouched Person")
        .equals("recipients.data.0.display_status", "not_contacted")
        .equals("recipients.data.0.display_status_label", "Not contacted")
        .equals("recipients.data.0.status", "Active")
        .equals("recipients.data.0.status_label", "Active")
        .equals("recipients.data.1.display_status", "contacted")
        .equals("recipients.data.2.display_status", "opened")
        .equals("recipients.data.3.display_status", "unsubscribed")
        .equals("recipients.data.4.display_status", "bounced")
        .equals("recipients.data.5.display_status", "replied");

    Ok(())
}

#[laravel::test]
async fn the_recipients_payload_covers_every_display_status_and_its_precedence(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    // expected display status, recipient status, email status, opened, replied
    let cases: [(&str, RecipientStatus, Option<EmailStatus>, bool, bool); 14] = [
        ("replied", RecipientStatus::Replied, None, false, false),
        ("bounced", RecipientStatus::Bounced, None, false, false),
        ("unsubscribed", RecipientStatus::Unsubscribed, None, false, false),
        ("error", RecipientStatus::Error, None, false, false),
        ("paused", RecipientStatus::Paused, None, false, false),
        ("archived", RecipientStatus::Archived, None, false, false),
        ("completed", RecipientStatus::Completed, None, false, false),
        ("not_contacted", RecipientStatus::Active, None, false, false),
        (
            "replied",
            RecipientStatus::Active,
            Some(EmailStatus::Replied),
            true,
            true,
        ),
        (
            "bounced",
            RecipientStatus::Active,
            Some(EmailStatus::Bounced),
            false,
            false,
        ),
        (
            "opened",
            RecipientStatus::Active,
            Some(EmailStatus::Opened),
            true,
            false,
        ),
        (
            "contacted",
            RecipientStatus::Active,
            Some(EmailStatus::Sent),
            false,
            false,
        ),
        // A reply outranks a bounce.
        (
            "replied",
            RecipientStatus::Replied,
            Some(EmailStatus::Bounced),
            false,
            false,
        ),
        // A dispatched email outranks a terminal recipient status.
        (
            "contacted",
            RecipientStatus::Error,
            Some(EmailStatus::Sent),
            false,
            false,
        ),
    ];

    for (expected, status, email_status, opened, replied) in cases {
        let campaign = campaign(&team, "Campaign").await?;
        let first = step(&campaign, 1, "First").await?;
        let contact = contact(&team, "Person").await?;
        let recipient = create!(Recipient {
            campaign_id: campaign.id,
            contact_id: contact.id,
            status: status,
        })
        .await?;

        if let Some(email_status) = email_status {
            let mut mail = email(&campaign, &first, &recipient, email_status).await?;
            update!(mail {
                opened_at: opened.then(|| laravel::now().timestamp()),
                replied_at: replied.then(|| laravel::now().timestamp()),
            })
            .await?;
        }

        app.get(campaign_url(&team, &campaign, ""))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("recipients.data", 1)
            .equals("recipients.data.0.display_status", expected)
            .equals("recipients.data.0.status", serde_json::to_value(status)?);
    }

    Ok(())
}

#[laravel::test]
async fn start_is_blocked_by_an_empty_subject_a_failed_connection_and_do_not_contact_recipients(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let connection = mailer(
        &team,
        "Mailgun relay",
        MailerConnectionStatus::Active,
        Some("SmtpAuthenticationFailed"),
    )
    .await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        mailer_connection_id: Some(connection.id),
    })
    .await?;

    step(&campaign, 1, "Founders, quick question").await?;
    let empty = create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 2,
        subject: "",
        body: "<p>Body</p>",
        day: Some(3),
    })
    .await?;

    let mut flagged = contact(&team, "Flagged").await?;
    update!(flagged {
        status: ContactStatus::DoNotContact
    })
    .await?;
    recipient(&campaign, &flagged).await?;

    // "Do not contact" is also the timestamp: the contact page reports it from that column.
    let mut timestamped = contact(&team, "Timestamped").await?;
    update!(timestamped {
        do_not_contact_at: Some(laravel::now().timestamp())
    })
    .await?;
    recipient(&campaign, &timestamped).await?;

    // A soft-deleted contact is gone everywhere else, so it is not counted.
    let mut deleted = contact(&team, "Deleted").await?;
    update!(deleted {
        status: ContactStatus::DoNotContact
    })
    .await?;
    recipient(&campaign, &deleted).await?;
    update!(deleted {
        deleted_at: laravel::now()
    })
    .await?;

    for name in ["Fine", "Also fine"] {
        recipient(&campaign, &contact(&team, name).await?).await?;
    }

    // A do-not-contact contact on another campaign of the same team must not count.
    let other = campaign_with(&team, CampaignStatus::Draft).await?;
    let mut elsewhere = contact(&team, "Elsewhere").await?;
    update!(elsewhere {
        status: ContactStatus::DoNotContact
    })
    .await?;
    recipient(&other, &elsewhere).await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("start.blocked", true)
        .has_count("start.reasons", 3)
        .equals("start.reasons.0.message", "Step 2 (Day 3) has an empty subject")
        .equals("start.reasons.0.step_id", empty.id)
        .equals("start.reasons.0.blocking", true)
        .equals(
            "start.reasons.1.message",
            "The sending connection \"Mailgun relay\" failed verification",
        )
        .equals("start.reasons.1.type", "connection")
        .equals(
            "start.reasons.2.message",
            "2 recipients are marked Do not contact and will be skipped",
        )
        .equals("start.reasons.2.blocking", false);

    Ok(())
}

#[laravel::test]
async fn start_stays_enabled_when_nothing_blocks_the_campaign(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let connection = mailer(&team, "Primary", MailerConnectionStatus::Active, None).await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        mailer_connection_id: Some(connection.id),
    })
    .await?;
    step(&campaign, 1, "Ready").await?;
    recipient_of(&team, &campaign).await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("start.blocked", false)
        .has_count("start.reasons", 0);

    Ok(())
}

#[laravel::test]
async fn a_campaign_without_steps_or_a_connection_lists_both_blockers(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let draft = campaign(&team, "Draft").await?;
    let stopped = campaign_with(&team, CampaignStatus::Stopped).await?;

    for campaign in [&draft, &stopped] {
        app.get(campaign_url(&team, campaign, ""))
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("start.blocked", true)
            .has_count("start.reasons", 2)
            .equals("start.reasons.0.message", "This campaign has no steps yet.")
            .equals("start.reasons.1.message", "This campaign has no sending connection.");
    }

    Ok(())
}

#[laravel::test]
async fn an_empty_recipient_list_is_not_a_blocker(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let connection = mailer(&team, "Primary", MailerConnectionStatus::Active, None).await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        mailer_connection_id: Some(connection.id),
    })
    .await?;
    step(&campaign, 1, "Ready").await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("stats.recipients_count", 0)
        .equals("start.blocked", false)
        .has_count("start.reasons", 0);

    Ok(())
}

#[laravel::test]
async fn a_campaign_that_cannot_be_started_reports_no_blockers(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let connection = mailer(
        &team,
        "Mailgun relay",
        MailerConnectionStatus::Active,
        Some("SmtpAuthenticationFailed"),
    )
    .await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(connection.id),
    })
    .await?;
    step(&campaign, 1, "").await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("campaign.status", "Active")
        .equals("start.blocked", false)
        .has_count("start.reasons", 0);

    Ok(())
}

#[laravel::test]
async fn a_connection_that_is_not_verified_names_its_state_in_the_start_blockers(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    for (status, label) in [
        (MailerConnectionStatus::Pending, "pending"),
        (MailerConnectionStatus::Deactivated, "deactivated"),
        (MailerConnectionStatus::Disconnected, "disconnected"),
    ] {
        let connection = mailer(&team, "Navy relay", status, None).await?;
        let campaign = create!(Campaign {
            team_id: team.id,
            name: "Campaign",
            mailer_connection_id: Some(connection.id),
        })
        .await?;
        step(&campaign, 1, "Hello").await?;

        app.get(campaign_url(&team, &campaign, ""))
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("start.blocked", true)
            .has_count("start.reasons", 1)
            .equals("start.reasons.0.type", "connection")
            .equals(
                "start.reasons.0.message",
                format!("The sending connection \"Navy relay\" is {label}"),
            );
    }

    Ok(())
}

#[laravel::test]
async fn a_recipient_whose_contact_was_deleted_still_renders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let mut gone = contact(&team, "Gone Person").await?;
    recipient(&campaign, &gone).await?;

    update!(gone {
        deleted_at: laravel::now()
    })
    .await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("recipients.data", 1)
        .equals("recipients.data.0.name", "Gone Person")
        .equals("recipients.data.0.email", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_recipients_tab_can_be_searched_by_name_or_email(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    let ada = support::contact(&team, "Ada Lovelace", Some("ada@analytical.engine")).await?;
    let grace = support::contact(&team, "Grace Hopper", Some("grace@navy.mil")).await?;
    recipient(&campaign, &ada).await?;
    recipient(&campaign, &grace).await?;

    // Same name, different campaign: the search must stay inside this campaign.
    let other = self::campaign(&team, "Other").await?;
    let other_ada = contact(&team, "Ada Lovelace").await?;
    recipient(&other, &other_ada).await?;

    app.get(campaign_url(&team, &campaign, "").to_owned() + "?recipients_q=Ada")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("recipientsSearch", "Ada")
        .has_count("recipients.data", 1)
        .equals("recipients.data.0.name", "Ada Lovelace");

    app.get(campaign_url(&team, &campaign, "").to_owned() + "?recipients_q=grace@navy")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("recipients.data", 1)
        .equals("recipients.data.0.name", "Grace Hopper");

    Ok(())
}

#[laravel::test]
async fn the_recipients_search_stays_inside_the_team_and_the_campaign(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let base = at("2026-03-01T10:00:00Z");

    let ours = support::contact(&team, "Ada Lovelace", Some("ada@analytical.engine")).await?;
    create!(Recipient {
        campaign_id: campaign.id,
        contact_id: ours.id,
        created_at: Some(base.checked_sub(1.minute())?),
    })
    .await?;

    // Same name and address shape, another team: neither branch of the search may reach it, and
    // the page's contact lookup must not hand its name and address over either.
    let stranger = Team::factory().create().await?;
    let theirs = support::contact(&stranger, "Ada Lovelace", Some("ada@theirs.example")).await?;
    create!(Recipient {
        campaign_id: campaign.id,
        contact_id: theirs.id,
        created_at: Some(base),
    })
    .await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("recipients.data", 2)
        .equals("recipients.data.0.name", "Deleted contact")
        .equals("recipients.data.0.email", Value::Null)
        .equals("recipients.data.1.name", "Ada Lovelace")
        .equals("recipients.data.1.email", "ada@analytical.engine");

    app.get(campaign_url(&team, &campaign, "").to_owned() + "?recipients_q=Ada")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("recipients.data", 1)
        .equals("recipients.data.0.name", "Ada Lovelace")
        .equals("recipients.data.0.email", "ada@analytical.engine");

    Ok(())
}

#[laravel::test]
async fn the_show_page_exposes_the_sending_connection_without_its_credentials(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let settings: BTreeMap<String, Value> = serde_json::from_value(json!({
        "from_email": "sam@northwind.io",
        "password": "super-secret",
        "host": "smtp.northwind.io",
    }))?;
    let connection = create!(MailerConnection {
        team_id: team.id,
        name: "Primary",
        mailer_type: MailerType::Smtp,
        status: MailerConnectionStatus::Active,
        smtp_setting: settings,
    })
    .await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        mailer_connection_id: Some(connection.id),
        timezone: "Asia/Kuala_Lumpur",
    })
    .await?;

    let response = app.get(campaign_url(&team, &campaign, "")).acting_as(&user).await;

    response
        .assert_ok()
        .assert_inertia()
        .equals("connection.name", "Primary")
        .equals("connection.from_email", "sam@northwind.io")
        .equals("connection.status", "Active")
        .missing("connection.smtp_setting")
        .missing("connection.password");

    Ok(())
}

#[laravel::test]
async fn the_show_page_lists_recipients_available_contacts_and_lists(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    let ada = support::contact(&team, "Ada Lovelace", Some("ada@example.com")).await?;
    recipient(&campaign, &ada).await?;
    let alan = support::contact(&team, "Alan Turing", Some("alan@example.com")).await?;

    let list = create!(ContactList {
        team_id: team.id,
        name: "Pioneers"
    })
    .await?;
    alan.lists().attach(&list).await?;

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("recipients.data", 1)
        .equals("recipients.data.0.contact_id", ada.id)
        .equals("recipients.data.0.name", "Ada Lovelace")
        .equals("recipients.data.0.email", "ada@example.com")
        .equals("recipients.data.0.status", "Active")
        .equals("recipients.data.0.status_label", "Active")
        .has_count("availableContacts", 1)
        .equals("availableContacts.0.id", alan.id)
        .equals("availableContacts.0.name", "Alan Turing")
        .equals("availableContacts.0.email", "alan@example.com")
        .has_count("lists", 1)
        .equals("lists.0.id", list.id)
        .equals("lists.0.contacts_count", 1);

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Archived campaigns
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn archived_campaigns_refuse_changes_to_settings_recipients_and_steps(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Archived).await?;
    let first = step(&campaign, 1, "First").await?;
    let second = step(&campaign, 2, "Second").await?;
    let existing = recipient_of(&team, &campaign).await?;
    let outsider = contact(&team, "Outsider").await?;

    let contact_id = outsider.id.to_string();
    let recipient_id = existing.id.to_string();
    let step_form = [("subject", "Changed"), ("body", "<p>Changed</p>"), ("day", "1")];

    let responses = vec![
        app.patch(campaign_url(&team, &campaign, ""))
            .acting_as(&user)
            .form([("name", "Changed"), ("timezone", "UTC")])
            .await,
        app.post(campaign_url(&team, &campaign, "recipients"))
            .acting_as(&user)
            .form([("contacts[]", contact_id.as_str())])
            .await,
        app.delete(campaign_url(&team, &campaign, &format!("recipients/{}", existing.id)))
            .acting_as(&user)
            .await,
        app.post(campaign_url(&team, &campaign, "recipients/bulk-destroy"))
            .acting_as(&user)
            .form([("recipients[]", recipient_id.as_str())])
            .await,
        app.post(campaign_url(&team, &campaign, "steps"))
            .acting_as(&user)
            .form(step_form)
            .await,
        app.patch(campaign_url(&team, &campaign, &format!("steps/{}", first.id)))
            .acting_as(&user)
            .form(step_form)
            .await,
        app.delete(campaign_url(&team, &campaign, &format!("steps/{}", first.id)))
            .acting_as(&user)
            .await,
        app.post(campaign_url(&team, &campaign, "steps/reorder"))
            .acting_as(&user)
            .form(ids("steps", &[second.id, first.id]))
            .await,
    ];

    for response in &responses {
        response.assert_forbidden();
    }

    assert_eq!(fresh_campaign(&campaign).await?.name, "Campaign");
    assert_eq!(recipient_count(&campaign).await?, 1);
    assert_eq!(
        subjects(&campaign).await?,
        vec![(1, "First".to_owned()), (2, "Second".to_owned())]
    );
    assert_eq!(Contact::query().count().await?, 2);

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Switching a campaign's connection
// ---------------------------------------------------------------------------------------------

struct Switch {
    user: User,
    team: Team,
    campaign: Campaign,
    old: MailerConnection,
    new: MailerConnection,
}

async fn switch_fixture() -> laravel::Result<Switch> {
    let (user, team) = support::member().await?;
    let old = mailer(&team, "Old", MailerConnectionStatus::Deactivated, None).await?;
    let new = mailer(&team, "New", MailerConnectionStatus::Active, None).await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
        timezone: "UTC",
        started_at: Some(laravel::now().timestamp()),
        mailer_connection_id: Some(old.id),
    })
    .await?;

    Ok(Switch {
        user,
        team,
        campaign,
        old,
        new,
    })
}

async fn switch_connection(app: &Application, fixture: &Switch, connection: Option<i64>) {
    let mut form = vec![
        ("name".to_owned(), fixture.campaign.name.clone()),
        ("timezone".to_owned(), fixture.campaign.timezone.clone()),
    ];

    if let Some(id) = connection {
        form.push(("mailer_connection_id".to_owned(), id.to_string()));
    } else {
        form.push(("mailer_connection_id".to_owned(), String::new()));
    }

    app.patch(campaign_url(&fixture.team, &fixture.campaign, ""))
        .acting_as(&fixture.user)
        .form(form)
        .await
        .assert_redirect();
}

async fn scheduled_email(
    fixture: &Switch,
    connection: &MailerConnection,
    scheduled_at: Timestamp,
    data: Option<Value>,
) -> laravel::Result<CampaignEmail> {
    let first = step(&fixture.campaign, 1, "Step").await?;
    let recipient = recipient_of(&fixture.team, &fixture.campaign).await?;

    create!(CampaignEmail {
        campaign_id: fixture.campaign.id,
        campaign_step_id: first.id,
        recipient_id: recipient.id,
        mailer_connection_id: Some(connection.id),
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Scheduled,
        scheduled_at: Some(scheduled_at),
        data: data,
    })
    .await
}

#[laravel::test]
async fn switching_a_campaign_connection_moves_its_unsent_emails_to_the_new_one(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(at("2026-02-02T12:00:00Z"));

    let fixture = switch_fixture().await?;
    let now = at("2026-02-02T12:00:00Z");

    let deferred = scheduled_email(
        &fixture,
        &fixture.old,
        now.checked_add(45.minutes())?,
        Some(json!({ DEFERRED_FOR_CONNECTION: fixture.old.id, "send_attempts": 1 })),
    )
    .await?;
    let later = scheduled_email(&fixture, &fixture.old, now.checked_add(72.hours())?, None).await?;

    let sent_step = step(&fixture.campaign, 2, "Sent").await?;
    let sent_recipient = recipient_of(&fixture.team, &fixture.campaign).await?;
    let mut sent = email(&fixture.campaign, &sent_step, &sent_recipient, EmailStatus::Sent).await?;
    update!(sent {
        mailer_connection_id: Some(fixture.old.id)
    })
    .await?;

    let other = create!(Campaign {
        team_id: fixture.team.id,
        name: "Other",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(fixture.old.id),
    })
    .await?;
    let other_step = step(&other, 1, "Other").await?;
    let other_recipient = recipient_of(&fixture.team, &other).await?;
    let other_email = create!(CampaignEmail {
        campaign_id: other.id,
        campaign_step_id: other_step.id,
        recipient_id: other_recipient.id,
        mailer_connection_id: Some(fixture.old.id),
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Scheduled,
        scheduled_at: Some(now.checked_add(24.hours())?),
    })
    .await?;

    switch_connection(&app, &fixture, Some(fixture.new.id)).await;

    let deferred = CampaignEmail::find_or_fail(deferred.id).await?;
    let later = CampaignEmail::find_or_fail(later.id).await?;

    assert_eq!(deferred.mailer_connection_id, Some(fixture.new.id));
    assert_eq!(deferred.data, Some(json!({ "send_attempts": 1 })));
    assert_eq!(deferred.scheduled_at, Some(now));
    assert_eq!(later.mailer_connection_id, Some(fixture.new.id));
    assert_eq!(later.scheduled_at, Some(at("2026-02-05T12:00:00Z")));
    assert_eq!(
        CampaignEmail::find_or_fail(sent.id).await?.mailer_connection_id,
        Some(fixture.old.id)
    );
    assert_eq!(
        CampaignEmail::find_or_fail(other_email.id).await?.mailer_connection_id,
        Some(fixture.old.id)
    );

    Ok(())
}

#[laravel::test]
async fn clearing_a_campaign_connection_leaves_its_unsent_emails_where_they_are(
    app: Application,
) -> laravel::Result<()> {
    let fixture = switch_fixture().await?;
    let data = json!({ DEFERRED_FOR_CONNECTION: fixture.old.id });
    let pending = scheduled_email(
        &fixture,
        &fixture.old,
        laravel::now().timestamp().checked_add(1.hour())?,
        Some(data.clone()),
    )
    .await?;

    switch_connection(&app, &fixture, None).await;

    let pending = CampaignEmail::find_or_fail(pending.id).await?;

    assert_eq!(fresh_campaign(&fixture.campaign).await?.mailer_connection_id, None);
    assert_eq!(pending.mailer_connection_id, Some(fixture.old.id));
    assert_eq!(pending.data, Some(data));

    Ok(())
}

#[laravel::test]
async fn the_next_step_is_scheduled_on_the_campaign_connection_after_a_switch(app: Application) -> laravel::Result<()> {
    let fixture = switch_fixture().await?;
    let first = step(&fixture.campaign, 1, "First").await?;
    let second = create!(CampaignStep {
        campaign_id: fixture.campaign.id,
        sequence: 2,
        subject: "Second",
        body: "<p>Body</p>",
        day: Some(2),
    })
    .await?;
    let recipient = recipient_of(&fixture.team, &fixture.campaign).await?;

    // Sent through the old connection just before the campaign was moved.
    let mut sent = email(&fixture.campaign, &first, &recipient, EmailStatus::Sent).await?;
    update!(sent {
        mailer_connection_id: Some(fixture.old.id)
    })
    .await?;

    switch_connection(&app, &fixture, Some(fixture.new.id)).await;

    CampaignStepScheduler::schedule_next_step(&CampaignEmail::find_or_fail(sent.id).await?).await?;

    let next = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(recipient.id) & CampaignEmail::campaign_step_id.eq(second.id))
        .sole()
        .await?;

    assert_eq!(next.mailer_connection_id, Some(fixture.new.id));

    Ok(())
}

#[laravel::test]
async fn first_steps_are_seeded_on_the_connection_the_campaign_has_when_they_are_inserted(
    app: Application,
) -> laravel::Result<()> {
    let fixture = switch_fixture().await?;

    // The seeding run loaded the campaign before the switch committed.
    let stale = fresh_campaign(&fixture.campaign).await?;

    step(&stale, 1, "First").await?;
    recipient_of(&fixture.team, &stale).await?;
    recipient_of(&fixture.team, &stale).await?;

    switch_connection(&app, &fixture, Some(fixture.new.id)).await;

    assert_eq!(stale.mailer_connection_id, Some(fixture.old.id));
    assert_eq!(CampaignStepScheduler::schedule_first_steps(&stale).await?, 2);

    let connections: Vec<Option<i64>> = CampaignEmail::query()
        .filter(CampaignEmail::campaign_id.eq(stale.id))
        .get()
        .await?
        .into_iter()
        .map(|email| email.mailer_connection_id)
        .collect();

    assert_eq!(connections, vec![Some(fixture.new.id), Some(fixture.new.id)]);

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Recipients
// ---------------------------------------------------------------------------------------------

async fn post_recipients(
    app: &Application,
    user: &User,
    team: &Team,
    campaign: &Campaign,
    form: Vec<(String, String)>,
) -> TestResponse {
    app.post(campaign_url(team, campaign, "recipients"))
        .acting_as(user)
        .from(&campaign_url(team, campaign, ""))
        .form(form)
        .await
}

async fn post_recipients_following(
    app: &Application,
    user: &User,
    team: &Team,
    campaign: &Campaign,
    form: Vec<(String, String)>,
) -> TestResponse {
    app.post(campaign_url(team, campaign, "recipients"))
        .acting_as(user)
        .from(&campaign_url(team, campaign, ""))
        .form(form)
        .follow_redirects()
        .await
}

#[laravel::test]
async fn members_add_explicit_contacts_as_recipients(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = contact(&team, "First").await?;
    let second = contact(&team, "Second").await?;

    post_recipients(&app, &user, &team, &campaign, ids("contacts", &[first.id, second.id]))
        .await
        .assert_redirect();

    let sources: Vec<Option<String>> = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .get()
        .await?
        .into_iter()
        .map(|recipient| recipient.source)
        .collect();

    assert_eq!(sources, vec![Some("manual".to_owned()), Some("manual".to_owned())]);

    Ok(())
}

#[laravel::test]
async fn adding_recipients_flashes_how_many_were_added(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = contact(&team, "First").await?;
    let second = contact(&team, "Second").await?;

    post_recipients_following(&app, &user, &team, &campaign, ids("contacts", &[first.id, second.id]))
        .await
        .assert_inertia()
        .flash("toast", ok("2 recipients added."));

    Ok(())
}

#[laravel::test]
async fn the_contacts_grid_dialog_cannot_add_to_a_campaign_that_has_started(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Active).await?;
    let contact = contact(&team, "Contact").await?;
    let _queue = queue::fake();

    // The dialog refreshed its Draft/Stopped list, then another member started the campaign.
    let mut form = ids("contacts", &[contact.id]);
    form.push(("idle_only".to_owned(), "1".to_owned()));

    post_recipients(&app, &user, &team, &campaign, form)
        .await
        .assert_invalid(&["campaign"]);

    assert_eq!(recipient_count(&campaign).await?, 0);

    // The campaign detail's own dialog omits the flag: running campaigns accept recipients.
    post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
        .await
        .assert_redirect();

    assert_eq!(recipient_count(&campaign).await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_contacts_grid_dialog_refuses_a_campaign_that_has_completed_or_been_archived(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let contact = contact(&team, "Contact").await?;

    for status in [CampaignStatus::Completed, CampaignStatus::Archived] {
        let campaign = campaign_with(&team, status).await?;
        let mut form = ids("contacts", &[contact.id]);
        form.push(("idle_only".to_owned(), "1".to_owned()));

        post_recipients(&app, &user, &team, &campaign, form)
            .await
            .assert_invalid(&["campaign"]);

        assert_eq!(recipient_count(&campaign).await?, 0);
    }

    Ok(())
}

#[laravel::test]
async fn adding_the_same_contact_twice_is_idempotent(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let contact = contact(&team, "Contact").await?;

    for _ in 0..2 {
        post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
            .await
            .assert_redirect();
    }

    assert_eq!(recipient_count(&campaign).await?, 1);

    Ok(())
}

#[laravel::test]
async fn adding_only_suppressed_contacts_reports_that_no_recipients_were_added(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let mut blocked = contact(&team, "Blocked").await?;
    update!(blocked {
        do_not_contact_at: Some(laravel::now().timestamp())
    })
    .await?;

    post_recipients_following(&app, &user, &team, &campaign, ids("contacts", &[blocked.id]))
        .await
        .assert_inertia()
        .flash(
            "toast",
            toast(
                "info",
                "No new recipients added. 1 skipped (unsubscribed, bounced, do-not-contact, on the suppression list or already in the campaign).",
            ),
        );

    assert_eq!(recipient_count(&campaign).await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_enrollment_toast_counts_unique_skipped_contacts_across_lists_and_explicit_contacts(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    let allowed = contact(&team, "Allowed").await?;
    let mut existing = contact(&team, "Existing").await?;
    update!(existing {
        status: ContactStatus::Bounced
    })
    .await?;
    let mut bounced = contact(&team, "Bounced").await?;
    update!(bounced {
        status: ContactStatus::Bounced
    })
    .await?;
    let mut unsubscribed = contact(&team, "Unsubscribed").await?;
    update!(unsubscribed {
        status: ContactStatus::Unsubscribed
    })
    .await?;
    let mut flagged = contact(&team, "Flagged").await?;
    update!(flagged {
        do_not_contact_at: Some(laravel::now().timestamp())
    })
    .await?;
    let listed = support::contact(&team, "Listed", Some("listed@blocked.test")).await?;
    create!(Unsubscribe {
        team_id: team.id,
        email: "@blocked.test",
    })
    .await?;
    recipient(&campaign, &existing).await?;

    let first_list = create!(ContactList {
        team_id: team.id,
        name: "First"
    })
    .await?;
    let second_list = create!(ContactList {
        team_id: team.id,
        name: "Second"
    })
    .await?;

    for member in [&allowed, &existing, &bounced, &unsubscribed] {
        member.lists().attach(&first_list).await?;
    }

    for member in [&allowed, &bounced, &flagged, &listed] {
        member.lists().attach(&second_list).await?;
    }

    let mut deleted = contact(&team, "Deleted").await?;
    deleted.lists().attach(&second_list).await?;
    update!(deleted {
        deleted_at: laravel::now()
    })
    .await?;

    let mut form = ids("contacts", &[allowed.id, allowed.id, bounced.id]);
    form.extend(ids("lists", &[first_list.id, second_list.id, first_list.id]));

    post_recipients_following(&app, &user, &team, &campaign, form)
        .await
        .assert_inertia()
        .flash(
            "toast",
            ok("1 recipient added. 5 skipped (unsubscribed, bounced, do-not-contact, on the suppression list or already in the campaign)."),
        );

    let mut enrolled: Vec<i64> = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .get()
        .await?
        .into_iter()
        .map(|recipient| recipient.contact_id)
        .collect();
    enrolled.sort_unstable();

    let mut expected = vec![allowed.id, existing.id];
    expected.sort_unstable();

    assert_eq!(enrolled, expected);

    Ok(())
}

#[laravel::test]
async fn adding_an_empty_list_reports_no_additions_without_a_skipped_count(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let list = create!(ContactList {
        team_id: team.id,
        name: "Empty"
    })
    .await?;

    post_recipients_following(&app, &user, &team, &campaign, ids("lists", &[list.id]))
        .await
        .assert_inertia()
        .flash("toast", toast("info", "No new recipients added."));

    assert_eq!(recipient_count(&campaign).await?, 0);

    Ok(())
}

#[laravel::test]
async fn members_add_all_contacts_from_a_list_as_recipients(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let list = create!(ContactList {
        team_id: team.id,
        name: "List"
    })
    .await?;

    for name in ["First", "Second"] {
        contact(&team, name).await?.lists().attach(&list).await?;
    }

    post_recipients(&app, &user, &team, &campaign, ids("lists", &[list.id]))
        .await
        .assert_redirect();

    let sources: Vec<Option<String>> = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .get()
        .await?
        .into_iter()
        .map(|recipient| recipient.source)
        .collect();

    assert_eq!(sources, vec![Some("list".to_owned()), Some("list".to_owned())]);

    Ok(())
}

#[laravel::test]
async fn a_list_larger_than_the_chunk_size_is_added_in_full(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let list = create!(ContactList {
        team_id: team.id,
        name: "Big"
    })
    .await?;

    let mut contacts = Vec::new();

    for number in 0..1100 {
        let member = contact(&team, &format!("Contact {number}")).await?;
        member.lists().attach(&list).await?;
        contacts.push(member);
    }

    // An existing recipient past the first chunk must still be skipped.
    recipient(&campaign, &contacts[1021]).await?;

    post_recipients_following(&app, &user, &team, &campaign, ids("lists", &[list.id]))
        .await
        .assert_inertia()
        .flash(
            "toast",
            ok("1099 recipients added. 1 skipped (unsubscribed, bounced, do-not-contact, on the suppression list or already in the campaign)."),
        );

    assert_eq!(recipient_count(&campaign).await?, 1100);

    Ok(())
}

#[laravel::test]
async fn contacts_from_another_team_cannot_be_added_as_recipients(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let foreign = contact(&Team::factory().create().await?, "Foreign").await?;

    post_recipients(&app, &user, &team, &campaign, ids("contacts", &[foreign.id]))
        .await
        .assert_invalid(&["contacts.0"]);

    assert_eq!(recipient_count(&campaign).await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_the_invalid_explicit_contacts_are_rejected(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let valid = contact(&team, "Valid").await?;
    let mut trashed = contact(&team, "Trashed").await?;
    update!(trashed {
        deleted_at: laravel::now()
    })
    .await?;
    let foreign = contact(&Team::factory().create().await?, "Foreign").await?;

    let mut form = ids("contacts", &[valid.id, trashed.id, foreign.id, 987_654]);
    form.push(("contacts[]".to_owned(), "abc".to_owned()));

    post_recipients(&app, &user, &team, &campaign, form)
        .await
        .assert_invalid(&["contacts.1", "contacts.2", "contacts.3", "contacts.4"])
        .assert_valid(&["contacts.0"]);

    assert_eq!(recipient_count(&campaign).await?, 0);

    Ok(())
}

#[laravel::test]
async fn adding_recipients_requires_at_least_one_contact_or_list(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    post_recipients(&app, &user, &team, &campaign, Vec::new())
        .await
        .assert_invalid_messages(&[("contacts", "Select at least one contact or list.")]);

    Ok(())
}

#[laravel::test]
async fn members_remove_a_recipient(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let existing = recipient_of(&team, &campaign).await?;

    app.delete(campaign_url(&team, &campaign, &format!("recipients/{}", existing.id)))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Recipient removed."));

    assert_eq!(recipient_count(&campaign).await?, 0);

    Ok(())
}

#[laravel::test]
async fn members_bulk_remove_recipients(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = recipient_of(&team, &campaign).await?;
    let second = recipient_of(&team, &campaign).await?;
    let kept = recipient_of(&team, &campaign).await?;

    app.post(campaign_url(&team, &campaign, "recipients/bulk-destroy"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form(ids("recipients", &[first.id, second.id]))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Recipients removed."));

    let remaining: Vec<i64> = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .get()
        .await?
        .into_iter()
        .map(|recipient| recipient.id)
        .collect();

    assert_eq!(remaining, vec![kept.id]);

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_add_recipients(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let contact = contact(&team, "Contact").await?;

    post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_campaign_from_another_team_is_not_found_when_adding_recipients(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = campaign(&other, "Foreign").await?;
    let contact = contact(&team, "Contact").await?;

    post_recipients(&app, &user, &team, &foreign, ids("contacts", &[contact.id]))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn another_teams_campaign_answers_exactly_like_a_missing_one(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let active = campaign_with(&other, CampaignStatus::Active).await?;
    let draft = campaign(&other, "Draft").await?;
    let contact = contact(&team, "Contact").await?;

    // A running campaign used to answer with a validation error and a draft one with a 404, so the
    // difference told a member of another team whether the campaign was running.
    let mut form = ids("contacts", &[contact.id]);
    form.push(("idle_only".to_owned(), "1".to_owned()));

    for campaign in [&active, &draft] {
        post_recipients(&app, &user, &team, campaign, form.clone())
            .await
            .assert_not_found()
            .assert_valid(&["campaign"]);
    }

    app.post(url(&team, "campaigns/987654/recipients"))
        .acting_as(&user)
        .form(form)
        .await
        .assert_not_found();

    assert_eq!(recipient_count(&active).await?, 0);
    assert_eq!(recipient_count(&draft).await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_recipient_from_another_campaign_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let other = self::campaign(&team, "Other").await?;
    let foreign = recipient_of(&team, &other).await?;

    app.delete(campaign_url(&team, &campaign, &format!("recipients/{}", foreign.id)))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(recipient_count(&other).await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_bulk_remove_rejects_recipients_from_another_campaign_or_team(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let kept = recipient_of(&team, &campaign).await?;
    let other = self::campaign(&team, "Other").await?;
    let foreign = recipient_of(&team, &other).await?;
    let path = campaign_url(&team, &campaign, "recipients/bulk-destroy");
    let back = campaign_url(&team, &campaign, "");

    app.post(&path)
        .acting_as(&user)
        .from(&back)
        .form(ids("recipients", &[kept.id, foreign.id]))
        .await
        .assert_invalid(&["recipients.1"]);

    // The request fails whole; it does not half-apply.
    assert_eq!(recipient_count(&campaign).await?, 1);
    assert_eq!(recipient_count(&other).await?, 1);

    app.post(&path)
        .acting_as(&user)
        .from(&back)
        .form(Vec::<(String, String)>::new())
        .await
        .assert_invalid(&["recipients"]);

    // Another team's campaign answers as a missing one.
    let foreign_campaign = self::campaign(&Team::factory().create().await?, "Foreign").await?;

    app.post(campaign_url(&team, &foreign_campaign, "recipients/bulk-destroy"))
        .acting_as(&user)
        .form(ids("recipients", &[kept.id]))
        .await
        .assert_not_found();

    assert_eq!(recipient_count(&campaign).await?, 1);

    Ok(())
}

async fn seeding_fixture(status: CampaignStatus) -> laravel::Result<(User, Team, Campaign, CampaignStep, Contact)> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, status).await?;
    let first = timed_step(&campaign, 1, 0).await?;
    let contact = contact(&team, "Contact").await?;

    Ok((user, team, campaign, first, contact))
}

#[laravel::test]
async fn adding_recipients_to_an_active_campaign_schedules_their_first_step(app: Application) -> laravel::Result<()> {
    let (user, team, campaign, first, contact) = seeding_fixture(CampaignStatus::Active).await?;
    let queue = queue::fake();

    post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
        .await
        .assert_redirect();

    queue.assert_pushed_where::<SeedCampaignEmails>(|job| job.campaign.id == campaign.id);

    // The queued job seeds the first step of every eligible recipient.
    CampaignStepScheduler::schedule_first_steps(&campaign).await?;

    let recipient = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .sole()
        .await?;
    let email = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(recipient.id))
        .sole()
        .await?;

    assert_eq!(email.campaign_step_id, first.id);
    assert_eq!(email.status, EmailStatus::Scheduled);

    Ok(())
}

#[laravel::test]
async fn adding_recipients_to_a_draft_or_stopped_campaign_schedules_nothing(app: Application) -> laravel::Result<()> {
    for status in [CampaignStatus::Draft, CampaignStatus::Stopped] {
        let (user, team, campaign, _, contact) = seeding_fixture(status).await?;
        let queue = queue::fake();

        post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
            .await
            .assert_redirect();

        queue.assert_nothing_pushed();
        assert_eq!(recipient_count(&campaign).await?, 1);
        assert_eq!(email_count().await?, 0);
    }

    Ok(())
}

#[laravel::test]
async fn two_enrollments_each_schedule_exactly_one_first_step_per_recipient(app: Application) -> laravel::Result<()> {
    let (user, team, campaign, _, first) = seeding_fixture(CampaignStatus::Active).await?;
    let second = contact(&team, "Second").await?;
    let _queue = queue::fake();

    for contact in [&first, &second] {
        post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
            .await
            .assert_redirect();

        // Each seed job scans every eligible recipient, so it must leave the others' emails alone.
        CampaignStepScheduler::schedule_first_steps(&campaign).await?;
    }

    assert_eq!(recipient_count(&campaign).await?, 2);
    assert_eq!(email_count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn re_adding_an_existing_recipient_does_not_schedule_a_second_first_step(
    app: Application,
) -> laravel::Result<()> {
    let (user, team, campaign, _, contact) = seeding_fixture(CampaignStatus::Active).await?;
    let _queue = queue::fake();

    for _ in 0..2 {
        post_recipients(&app, &user, &team, &campaign, ids("contacts", &[contact.id]))
            .await
            .assert_redirect();
        CampaignStepScheduler::schedule_first_steps(&campaign).await?;
    }

    assert_eq!(recipient_count(&campaign).await?, 1);
    assert_eq!(email_count().await?, 1);

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Steps
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn non_members_cannot_manage_campaign_steps(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;
    let campaign = campaign(&team, "Campaign").await?;

    app.post(campaign_url(&team, &campaign, "steps"))
        .acting_as(&user)
        .form([("subject", "Hello"), ("body", "<p>Hi</p>"), ("day", "0")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn creating_a_step_appends_it_to_the_campaign_sequence(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    step(&campaign, 1, "First").await?;

    app.post(campaign_url(&team, &campaign, "steps"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form([
            ("subject", "Second"),
            ("body", "<p>Second body</p>"),
            ("day", "2"),
            ("time", "10:30"),
            ("is_threaded", "1"),
        ])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Step created."));

    let steps = campaign.ordered_steps().await?;

    assert_eq!(steps.len(), 2);
    assert_eq!(steps[1].sequence, 2);
    assert_eq!(steps[1].subject, "Second");
    assert_eq!(steps[1].day, Some(2));
    assert!(steps[1].is_threaded);
    assert_eq!(steps[1].time.map(|time| (time.hour(), time.minute())), Some((10, 30)));

    Ok(())
}

#[laravel::test]
async fn members_update_a_step(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let old = step(&campaign, 1, "Old").await?;

    app.patch(campaign_url(&team, &campaign, &format!("steps/{}", old.id)))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form([("subject", "New"), ("body", "<p>New body</p>"), ("day", "5")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Step updated."));

    let updated = CampaignStep::find_or_fail(old.id).await?;

    assert_eq!(updated.subject, "New");
    assert_eq!(updated.day, Some(5));
    assert_eq!(updated.sequence, 1);

    Ok(())
}

#[laravel::test]
async fn a_step_needs_a_subject_a_body_and_a_day_in_range(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    app.post(campaign_url(&team, &campaign, "steps"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form([("subject", ""), ("body", ""), ("day", "366"), ("time", "25:00")])
        .await
        .assert_invalid(&["subject", "body", "day", "time"]);

    assert_eq!(campaign.ordered_steps().await?.len(), 0);

    Ok(())
}

#[laravel::test]
async fn deleting_a_step_normalises_the_remaining_sequence(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = step(&campaign, 1, "A").await?;
    step(&campaign, 2, "B").await?;
    step(&campaign, 3, "C").await?;

    app.delete(campaign_url(&team, &campaign, &format!("steps/{}", first.id)))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Step deleted."));

    assert_eq!(
        subjects(&campaign).await?,
        vec![(1, "B".to_owned()), (2, "C".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn deleting_a_step_moves_recipients_waiting_on_it_on_to_the_following_step(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(at("2026-01-01T00:00:00Z"));

    let (user, team) = support::member().await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
        timezone: "UTC",
        started_at: Some(at("2026-01-01T00:00:00Z")),
    })
    .await?;
    let first = timed_step(&campaign, 1, 0).await?;
    let second = timed_step(&campaign, 2, 3).await?;
    let third = timed_step(&campaign, 3, 7).await?;

    // Step 1 went out; step 2 is the next email waiting to send.
    let waiting = recipient_of(&team, &campaign).await?;
    email(&campaign, &first, &waiting, EmailStatus::Sent).await?;
    email(&campaign, &second, &waiting, EmailStatus::Scheduled).await?;

    // A recipient that replied is out of the sequence and stays out.
    let replied = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact(&team, "Replied").await?.id,
        status: RecipientStatus::Replied,
    })
    .await?;
    email(&campaign, &second, &replied, EmailStatus::Scheduled).await?;

    app.delete(campaign_url(&team, &campaign, &format!("steps/{}", second.id)))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .await
        .assert_redirect()
        .assert_valid(&["campaign"]);

    assert!(CampaignStep::find(second.id).await?.is_none());

    let next = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(waiting.id) & CampaignEmail::campaign_step_id.eq(third.id))
        .sole()
        .await?;

    assert_eq!(next.status, EmailStatus::Scheduled);
    assert_eq!(next.scheduled_at, Some(at("2026-01-08T09:00:00Z")));
    assert!(
        !CampaignEmail::query()
            .filter(CampaignEmail::recipient_id.eq(replied.id))
            .exists()
            .await?
    );
    assert_eq!(
        Recipient::find_or_fail(replied.id).await?.status,
        RecipientStatus::Replied
    );

    Ok(())
}

#[laravel::test]
async fn deleting_the_last_step_completes_recipients_waiting_on_it(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Active).await?;
    let first = step(&campaign, 1, "First").await?;
    let last = step(&campaign, 2, "Last").await?;

    let recipient = recipient_of(&team, &campaign).await?;
    email(&campaign, &first, &recipient, EmailStatus::Sent).await?;
    email(&campaign, &last, &recipient, EmailStatus::Scheduled).await?;

    app.delete(campaign_url(&team, &campaign, &format!("steps/{}", last.id)))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .await
        .assert_redirect()
        .assert_valid(&["campaign"]);

    assert_eq!(
        Recipient::find_or_fail(recipient.id).await?.status,
        RecipientStatus::Completed
    );

    Ok(())
}

#[laravel::test]
async fn step_deletion_eligibility_matches_the_server_guard_for_every_email_status(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    let cases = [
        (EmailStatus::Pending, true),
        (EmailStatus::Scheduled, true),
        (EmailStatus::Sent, false),
        (EmailStatus::Delivered, false),
        (EmailStatus::Opened, false),
        (EmailStatus::Replied, false),
        (EmailStatus::Bounced, false),
        (EmailStatus::Failed, false),
    ];

    for (status, can_delete) in cases {
        let campaign = campaign_with(&team, CampaignStatus::Active).await?;
        let target = step(&campaign, 1, "Target").await?;
        let empty = step(&campaign, 2, "Empty").await?;
        let recipient = recipient_of(&team, &campaign).await?;
        email(&campaign, &target, &recipient, status).await?;

        app.get(campaign_url(&team, &campaign, ""))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("steps.0.id", target.id)
            .equals("steps.0.can_delete", can_delete)
            .equals("steps.1.id", empty.id)
            .equals("steps.1.can_delete", true);

        let response = app
            .delete(campaign_url(&team, &campaign, &format!("steps/{}", target.id)))
            .acting_as(&user)
            .from(&campaign_url(&team, &campaign, ""))
            .await;

        response.assert_redirect();

        if can_delete {
            response.assert_valid(&["campaign"]);
            assert!(CampaignStep::find(target.id).await?.is_none(), "{status:?}");
        } else {
            response.assert_invalid(&["campaign"]);
            assert!(CampaignStep::find(target.id).await?.is_some(), "{status:?}");
        }
    }

    Ok(())
}

#[laravel::test]
async fn a_step_whose_emails_have_gone_out_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Active).await?;
    let first = step(&campaign, 1, "First").await?;
    step(&campaign, 2, "Second").await?;
    let recipient = recipient_of(&team, &campaign).await?;
    email(&campaign, &first, &recipient, EmailStatus::Sent).await?;

    app.delete(campaign_url(&team, &campaign, &format!("steps/{}", first.id)))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .await
        .assert_invalid_messages(&[(
            "campaign",
            "This step cannot be deleted because emails have already gone out for it.",
        )]);

    assert_eq!(CampaignStep::find_or_fail(first.id).await?.sequence, 1);
    assert_eq!(email_count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_send_that_finishes_after_a_later_step_is_deleted_queues_the_step_after_it(
    _app: Application,
) -> laravel::Result<()> {
    let (_, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Active).await?;
    let first = step(&campaign, 1, "First").await?;
    let second = step(&campaign, 2, "Second").await?;
    let third = step(&campaign, 3, "Third").await?;
    let recipient = recipient_of(&team, &campaign).await?;
    let sent = email(&campaign, &first, &recipient, EmailStatus::Sent).await?;

    // The worker loaded the step-1 email before step 2 was deleted.
    delete_step(&second).await?;
    CampaignStepScheduler::schedule_next_step(&sent).await?;

    let next = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(recipient.id) & CampaignEmail::campaign_step_id.eq(third.id))
        .sole()
        .await?;

    assert_eq!(next.status, EmailStatus::Scheduled);
    assert_eq!(
        Recipient::find_or_fail(recipient.id).await?.status,
        RecipientStatus::Active
    );

    Ok(())
}

#[laravel::test]
async fn a_send_that_finishes_for_a_deleted_step_leaves_the_recipient_on_the_following_step(
    _app: Application,
) -> laravel::Result<()> {
    let (_, team) = support::member().await?;
    let campaign = campaign_with(&team, CampaignStatus::Active).await?;
    step(&campaign, 1, "First").await?;
    let second = step(&campaign, 2, "Second").await?;
    let third = step(&campaign, 3, "Third").await?;
    let recipient = recipient_of(&team, &campaign).await?;
    let mid_send = email(&campaign, &second, &recipient, EmailStatus::Scheduled).await?;

    // The worker was mid-send when step 2 was deleted: the deletion moves the recipient on to
    // step 3, and step 3 is renumbered to the sequence step 2 had.
    delete_step(&second).await?;
    CampaignStepScheduler::schedule_next_step(&mid_send).await?;

    let steps: Vec<i64> = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(recipient.id))
        .get()
        .await?
        .into_iter()
        .map(|email| email.campaign_step_id)
        .collect();

    assert_eq!(
        Recipient::find_or_fail(recipient.id).await?.status,
        RecipientStatus::Active
    );
    assert_eq!(steps, vec![third.id]);

    Ok(())
}

#[laravel::test]
async fn members_reorder_campaign_steps(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let a = step(&campaign, 1, "A").await?;
    let b = step(&campaign, 2, "B").await?;
    let c = step(&campaign, 3, "C").await?;

    app.post(campaign_url(&team, &campaign, "steps/reorder"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form(ids("steps", &[c.id, a.id, b.id]))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", ok("Steps reordered."));

    assert_eq!(
        subjects(&campaign).await?,
        vec![(1, "C".to_owned()), (2, "A".to_owned()), (3, "B".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn reordering_rejects_steps_from_another_campaign(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let own = step(&campaign, 1, "Own").await?;
    let other = self::campaign(&team, "Other").await?;
    let foreign = step(&other, 1, "Foreign").await?;

    app.post(campaign_url(&team, &campaign, "steps/reorder"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form(ids("steps", &[own.id, foreign.id]))
        .await
        .assert_invalid(&["steps.1"]);

    Ok(())
}

#[laravel::test]
async fn reordering_rejects_a_subset_of_the_campaign_steps(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    step(&campaign, 1, "A").await?;
    step(&campaign, 2, "B").await?;
    let c = step(&campaign, 3, "C").await?;

    app.post(campaign_url(&team, &campaign, "steps/reorder"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form(ids("steps", &[c.id]))
        .await
        .assert_invalid_messages(&[(
            "steps",
            "The steps must include every step of the campaign exactly once.",
        )]);

    assert_eq!(
        subjects(&campaign).await?,
        vec![(1, "A".to_owned()), (2, "B".to_owned()), (3, "C".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn reordering_rejects_duplicate_step_ids(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let a = step(&campaign, 1, "A").await?;
    let b = step(&campaign, 2, "B").await?;

    app.post(campaign_url(&team, &campaign, "steps/reorder"))
        .acting_as(&user)
        .from(&campaign_url(&team, &campaign, ""))
        .form(ids("steps", &[b.id, b.id, a.id]))
        .await
        .assert_invalid(&["steps.0"]);

    assert_eq!(
        subjects(&campaign).await?,
        vec![(1, "A".to_owned()), (2, "B".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn reordering_a_started_campaign_is_rejected_and_its_recipient_can_finish_the_sequence(
    app: Application,
) -> laravel::Result<()> {
    for status in [CampaignStatus::Active, CampaignStatus::Stopped] {
        let (user, team) = support::member().await?;
        let campaign = create!(Campaign {
            team_id: team.id,
            name: "Campaign",
            status: status,
            timezone: "UTC",
            started_at: Some(laravel::now().timestamp()),
        })
        .await?;
        let first = timed_step(&campaign, 1, 0).await?;
        let second = timed_step(&campaign, 2, 3).await?;
        let third = timed_step(&campaign, 3, 10).await?;
        let recipient = recipient_of(&team, &campaign).await?;
        let sent = email(&campaign, &first, &recipient, EmailStatus::Sent).await?;

        CampaignStepScheduler::schedule_next_step(&sent).await?;

        let waiting = CampaignEmail::query()
            .filter(CampaignEmail::recipient_id.eq(recipient.id) & CampaignEmail::campaign_step_id.eq(second.id))
            .sole()
            .await?;

        app.post(campaign_url(&team, &campaign, "steps/reorder"))
            .acting_as(&user)
            .from(&campaign_url(&team, &campaign, ""))
            .form(ids("steps", &[second.id, first.id, third.id]))
            .await
            .assert_invalid_messages(&[("steps", "Steps cannot be reordered after the campaign has started.")]);

        let order: Vec<i64> = campaign.ordered_steps().await?.iter().map(|step| step.id).collect();

        assert_eq!(order, vec![first.id, second.id, third.id]);
        assert_eq!(
            CampaignEmail::find_or_fail(waiting.id).await?.status,
            EmailStatus::Scheduled
        );

        let mut waiting = waiting;
        update!(waiting {
            status: EmailStatus::Sent
        })
        .await?;
        CampaignStepScheduler::schedule_next_step(&waiting).await?;

        let last = CampaignEmail::query()
            .filter(CampaignEmail::recipient_id.eq(recipient.id) & CampaignEmail::campaign_step_id.eq(third.id))
            .sole()
            .await?;

        assert_eq!(last.status, EmailStatus::Scheduled);
        assert_eq!(
            Recipient::find_or_fail(recipient.id).await?.status,
            RecipientStatus::Active
        );

        let mut last = last;
        update!(last {
            status: EmailStatus::Sent
        })
        .await?;
        CampaignStepScheduler::schedule_next_step(&last).await?;

        assert_eq!(
            Recipient::find_or_fail(recipient.id).await?.status,
            RecipientStatus::Completed
        );
        assert_eq!(
            CampaignEmail::query()
                .filter(CampaignEmail::recipient_id.eq(recipient.id))
                .count()
                .await?,
            3
        );
    }

    Ok(())
}

#[laravel::test]
async fn reordering_uses_the_persisted_start_time_even_before_the_first_email_is_seeded(
    _app: Application,
) -> laravel::Result<()> {
    let (_, team) = support::member().await?;
    let stale = campaign(&team, "Campaign").await?;
    let first = step(&stale, 1, "First").await?;
    let second = step(&stale, 2, "Second").await?;

    // The reorder request loaded the campaign before another request started it.
    Campaign::query()
        .filter(Campaign::id.eq(stale.id))
        .update()
        .status(CampaignStatus::Active)
        .started_at(Some(laravel::now().timestamp()))
        .await?;

    let error = reorder_steps(&stale, &[second.id, first.id])
        .await
        .expect_err("a started campaign cannot be reordered");

    assert!(
        error
            .to_string()
            .contains("Steps cannot be reordered after the campaign has started."),
        "{error}"
    );

    let order: Vec<i64> = stale.ordered_steps().await?.iter().map(|step| step.id).collect();

    assert_eq!(order, vec![first.id, second.id]);
    assert!(
        !CampaignEmail::query()
            .filter(CampaignEmail::campaign_id.eq(stale.id))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn a_step_from_another_campaign_or_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let other = self::campaign(&team, "Other").await?;
    let foreign = step(&other, 1, "Foreign").await?;

    app.patch(campaign_url(&team, &campaign, &format!("steps/{}", foreign.id)))
        .acting_as(&user)
        .form([("subject", "Nope"), ("body", "Nope"), ("day", "0")])
        .await
        .assert_not_found();

    let cross_team = self::campaign(&Team::factory().create().await?, "Cross").await?;
    let cross_step = step(&cross_team, 1, "Cross").await?;

    app.delete(campaign_url(&team, &campaign, &format!("steps/{}", cross_step.id)))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(CampaignStep::find_or_fail(foreign.id).await?.subject, "Foreign");
    assert!(CampaignStep::find(cross_step.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn campaign_steps_sharing_a_sequence_are_ordered_by_id(_app: Application) -> laravel::Result<()> {
    let (_, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let first = step(&campaign, 1, "First").await?;
    let second = step(&campaign, 1, "Second").await?;

    let order: Vec<i64> = campaign.ordered_steps().await?.iter().map(|step| step.id).collect();

    assert_eq!(order, vec![first.id, second.id]);

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Known placeholders in steps
// ---------------------------------------------------------------------------------------------

struct Placeholders {
    user: User,
    team: Team,
    campaign: Campaign,
    step: CampaignStep,
}

impl Placeholders {
    async fn new() -> laravel::Result<Self> {
        let (user, team) = support::member().await?;
        let campaign = campaign(&team, "Campaign").await?;
        let step = step(&campaign, 1, "Original").await?;

        Ok(Self {
            user,
            team,
            campaign,
            step,
        })
    }

    /// Saves the form as a new step and as an update of the existing one.
    async fn saves(&self, app: &Application, subject: &str, body: &str) -> Vec<TestResponse> {
        let back = campaign_url(&self.team, &self.campaign, "");
        let form = [("subject", subject), ("body", body), ("day", "0")];

        vec![
            app.post(campaign_url(&self.team, &self.campaign, "steps"))
                .acting_as(&self.user)
                .from(&back)
                .form(form)
                .await,
            app.patch(campaign_url(
                &self.team,
                &self.campaign,
                &format!("steps/{}", self.step.id),
            ))
            .acting_as(&self.user)
            .from(&back)
            .form(form)
            .await,
        ]
    }
}

#[laravel::test]
async fn step_saves_reject_and_name_unknown_placeholders_without_changing_content(
    app: Application,
) -> laravel::Result<()> {
    let fixture = Placeholders::new().await?;

    // Neither another team's contact field nor a template definition is renderable here.
    create!(ContactField {
        team_id: Team::factory().create().await?.id,
        name: "foreign_field"
    })
    .await?;

    for response in fixture
        .saves(
            &app,
            "Quick intro, {{first_name}}",
            "<p>Hi {{foreign_field}}, {{typo}} {{typo}}</p>",
        )
        .await
    {
        response.assert_invalid_messages(&[
            (
                "subject",
                "Unknown placeholders: {{first_name}}. Use the available contact fields.",
            ),
            (
                "body",
                "Unknown placeholders: {{foreign_field}}, {{typo}}. Use the available contact fields.",
            ),
        ]);
    }

    assert_eq!(fixture.campaign.ordered_steps().await?.len(), 1);
    assert_eq!(CampaignStep::find_or_fail(fixture.step.id).await?.body, "<p>Body</p>");

    Ok(())
}

#[laravel::test]
async fn step_saves_accept_built_in_and_team_fields_with_case_and_whitespace(app: Application) -> laravel::Result<()> {
    let fixture = Placeholders::new().await?;

    for name in ["Company", "custom.key-1"] {
        create!(ContactField {
            team_id: fixture.team.id,
            name: name
        })
        .await?;
    }

    for response in fixture
        .saves(
            &app,
            "Hello {{ NAME }} at {{company}}",
            "<p>{{email}} {{ phone }} {{custom.key-1}} {{ Signature }}</p>",
        )
        .await
    {
        response.assert_redirect().assert_valid(&["subject", "body"]);
    }

    Ok(())
}

#[laravel::test]
async fn the_signature_is_not_accepted_in_a_step_subject(app: Application) -> laravel::Result<()> {
    let fixture = Placeholders::new().await?;

    for response in fixture.saves(&app, "{{signature}}", "<p>Hi {{name}}</p>").await {
        response.assert_invalid(&["subject"]);
    }

    Ok(())
}

#[laravel::test]
async fn step_saves_reject_tags_that_match_no_field_while_accepting_names_with_spaces(
    app: Application,
) -> laravel::Result<()> {
    let fixture = Placeholders::new().await?;

    create!(ContactField {
        team_id: fixture.team.id,
        name: "Job Title"
    })
    .await?;

    for response in fixture
        .saves(&app, "Hi {{first name}}", "<p>{{Job Title}} {{name!}}</p>")
        .await
    {
        response.assert_invalid_messages(&[
            (
                "subject",
                "Unknown placeholders: {{first name}}. Use the available contact fields.",
            ),
            (
                "body",
                "Unknown placeholders: {{name!}}. Use the available contact fields.",
            ),
        ]);
    }

    Ok(())
}

#[laravel::test]
async fn step_saves_accept_a_body_placeholder_for_a_field_with_special_characters_stored_html_escaped(
    app: Application,
) -> laravel::Result<()> {
    let fixture = Placeholders::new().await?;

    for name in ["R&D", "P&L Owner", "Price <USD>", "a>b"] {
        create!(ContactField {
            team_id: fixture.team.id,
            name: name
        })
        .await?;
    }

    for response in fixture
        .saves(
            &app,
            "Hi {{R&D}}",
            "<p>{{R&amp;D}} {{ p&amp;l owner }} {{Price &lt;USD&gt;}} {{A&gt;B}}</p>",
        )
        .await
    {
        response.assert_redirect().assert_valid(&["subject", "body"]);
    }

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Enrollment and resuming
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn suppressed_contacts_are_skipped_at_enrollment(_app: Application) -> laravel::Result<()> {
    let (_, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;

    let allowed = support::contact(&team, "Grace", Some("grace@allowed.test")).await?;
    let listed_address = support::contact(&team, "Listed", Some("listed@allowed.test")).await?;
    let listed_domain = support::contact(&team, "Ada", Some("ada@BLOCKED.test")).await?;
    let mut flagged = support::contact(&team, "Flagged", Some("dnc@allowed.test")).await?;
    update!(flagged {
        do_not_contact_at: Some(laravel::now().timestamp())
    })
    .await?;
    let mut bounced = support::contact(&team, "Bounced", Some("bounced@allowed.test")).await?;
    update!(bounced {
        status: ContactStatus::Bounced
    })
    .await?;
    let mut unsubscribed = support::contact(&team, "Unsubscribed", Some("unsub@allowed.test")).await?;
    update!(unsubscribed {
        status: ContactStatus::Unsubscribed
    })
    .await?;
    let without_email = contact(&team, "Without email").await?;

    // Unsubscribe addresses are stored lowercased by the unsubscribe flow that writes them.
    for address in ["listed@allowed.test", "@blocked.test"] {
        create!(Unsubscribe {
            team_id: team.id,
            email: address,
        })
        .await?;
    }

    let list = create!(ContactList {
        team_id: team.id,
        name: "List"
    })
    .await?;
    listed_address.lists().attach(&list).await?;
    bounced.lists().attach(&list).await?;

    let (created, skipped) = add_recipients(
        &campaign,
        &[
            allowed.id,
            listed_domain.id,
            flagged.id,
            unsubscribed.id,
            without_email.id,
        ],
        &[list.id],
    )
    .await?;

    let mut enrolled: Vec<i64> = Recipient::query()
        .filter(Recipient::campaign_id.eq(campaign.id))
        .get()
        .await?
        .into_iter()
        .map(|recipient| recipient.contact_id)
        .collect();
    enrolled.sort_unstable();

    let mut expected = vec![allowed.id, without_email.id];
    expected.sort_unstable();

    assert_eq!((created, skipped), (2, 5));
    assert_eq!(enrolled, expected);

    Ok(())
}

#[laravel::test]
async fn enrollment_adds_nothing_when_every_contact_is_suppressed(_app: Application) -> laravel::Result<()> {
    let (_, team) = support::member().await?;
    let campaign = campaign(&team, "Campaign").await?;
    let mut bounced = support::contact(&team, "Ada", Some("ada@example.com")).await?;
    update!(bounced {
        status: ContactStatus::Bounced
    })
    .await?;

    assert_eq!(add_recipients(&campaign, &[bounced.id], &[]).await?, (0, 1));
    assert_eq!(recipient_count(&campaign).await?, 0);

    Ok(())
}

/// A deactivated connection with one email deferred for it and one ordinary future email.
async fn deferred_fixture(
    settings: Option<Value>,
) -> laravel::Result<(MailerConnection, CampaignEmail, CampaignEmail)> {
    let (_, team) = support::member().await?;
    let connection = mailer(&team, "Deactivated", MailerConnectionStatus::Deactivated, None).await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
        timezone: "UTC",
        mailer_connection_id: Some(connection.id),
        settings: settings,
    })
    .await?;
    let first = step(&campaign, 1, "First").await?;
    let now = laravel::now().timestamp();

    let email_for = |scheduled_at: Timestamp, data: Option<Value>| {
        let team = team.clone();
        let campaign = campaign.clone();
        let first = first.clone();
        let connection = connection.clone();

        async move {
            let recipient = recipient_of(&team, &campaign).await?;

            create!(CampaignEmail {
                campaign_id: campaign.id,
                campaign_step_id: first.id,
                recipient_id: recipient.id,
                mailer_connection_id: Some(connection.id),
                tracker: CampaignEmail::new_tracker(),
                status: EmailStatus::Scheduled,
                scheduled_at: Some(scheduled_at),
                data: data,
            })
            .await
        }
    };

    let deferred = email_for(
        now.checked_add(1.hour())?,
        Some(json!({ DEFERRED_FOR_CONNECTION: connection.id, "send_attempts": 1 })),
    )
    .await?;
    let untouched = email_for(now.checked_add(72.hours())?, None).await?;

    Ok((connection, deferred, untouched))
}

#[laravel::test]
async fn resuming_a_connection_brings_its_deferred_emails_forward(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-02-02T12:00:00Z"));

    let (connection, deferred, untouched) = deferred_fixture(None).await?;

    assert_eq!(resume_deferred_emails(&connection).await?, 1);

    let deferred = CampaignEmail::find_or_fail(deferred.id).await?;

    assert_eq!(deferred.scheduled_at, Some(at("2026-02-02T12:00:00Z")));
    assert_eq!(deferred.data, Some(json!({ "send_attempts": 1 })));
    assert_eq!(
        CampaignEmail::find_or_fail(untouched.id).await?.scheduled_at,
        Some(at("2026-02-05T12:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn resumed_emails_wait_for_the_campaign_sending_window(app: Application) -> laravel::Result<()> {
    // A Saturday; the campaign sends on weekdays from 09:00.
    app.travel_to(at("2026-02-07T12:00:00Z"));

    let (connection, deferred, _) = deferred_fixture(Some(json!({
        "sending_days": [1, 2, 3, 4, 5],
        "sending_hour_from": 9,
        "sending_hour_to": 17,
    })))
    .await?;

    resume_deferred_emails(&connection).await?;

    assert_eq!(
        CampaignEmail::find_or_fail(deferred.id).await?.scheduled_at,
        Some(at("2026-02-09T09:00:00Z"))
    );

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Connection warnings
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn campaign_connection_warnings_use_the_same_verification_status_as_connections(
    app: Application,
) -> laravel::Result<()> {
    let cases = [
        (MailerConnectionStatus::Active, None, "Verified", "Active"),
        (MailerConnectionStatus::Pending, None, "Pending", "Pending"),
        (MailerConnectionStatus::Deactivated, None, "Deactivated", "Deactivated"),
        (
            MailerConnectionStatus::Disconnected,
            None,
            "Disconnected",
            "Disconnected",
        ),
        (
            MailerConnectionStatus::Deactivated,
            Some("AuthenticationException"),
            "Failed",
            "Deactivated",
        ),
        (
            MailerConnectionStatus::Active,
            Some("AuthenticationException"),
            "Failed",
            "Active",
        ),
    ];

    for (status, exception, display, stored) in cases {
        let (user, team) = support::member().await?;
        let connection = mailer(&team, "Connection", status, exception).await?;
        mailer(
            &Team::factory().create().await?,
            "Hidden",
            MailerConnectionStatus::Active,
            None,
        )
        .await?;
        let campaign = create!(Campaign {
            team_id: team.id,
            name: "Campaign",
            status: CampaignStatus::Active,
            mailer_connection_id: Some(connection.id),
        })
        .await?;

        app.get(campaign_url(&team, &campaign, ""))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("campaign.status", "Active")
            .equals("connection.id", connection.id)
            .equals("connection.status", stored)
            .equals("connection.display_status", display)
            .equals("connection.display_status_label", display)
            .missing("connection.smtp_setting")
            .missing("connection.exception_data")
            .has_count("mailerConnections", 1)
            .equals("mailerConnections.0.id", connection.id)
            .equals("mailerConnections.0.display_status", display)
            .equals("mailerConnections.0.display_status_label", display)
            .missing("mailerConnections.0.smtp_setting")
            .missing("mailerConnections.0.exception_data");
    }

    Ok(())
}

#[laravel::test]
async fn an_active_campaign_can_still_switch_to_an_inactive_connection_and_expose_its_warning_status(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let verified = mailer(&team, "Verified", MailerConnectionStatus::Active, None).await?;
    let inactive = mailer(&team, "Inactive", MailerConnectionStatus::Deactivated, None).await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(verified.id),
    })
    .await?;
    let inactive_id = inactive.id.to_string();

    app.patch(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .form([
            ("name", "Campaign"),
            ("timezone", campaign.timezone.as_str()),
            ("mailer_connection_id", inactive_id.as_str()),
        ])
        .await
        .assert_redirect_to(campaign_url(&team, &campaign, ""))
        .assert_valid(&["mailer_connection_id"]);

    let campaign = fresh_campaign(&campaign).await?;

    assert_eq!(campaign.mailer_connection_id, Some(inactive.id));
    assert_eq!(campaign.status, CampaignStatus::Active);

    app.get(campaign_url(&team, &campaign, ""))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("connection.id", inactive.id)
        .equals("connection.display_status", "Deactivated");

    Ok(())
}
