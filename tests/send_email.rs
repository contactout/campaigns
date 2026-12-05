mod support;

use std::sync::Arc;

use app::http::handlers::unsubscribe;
use app::jobs::SendEmail;
use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, ContactField, ContactIdentity, ContactIdentityType,
    ContactProperty, ContactStatus, EmailStatus, MailerConnection, MailerConnectionStatus, MailerType, Recipient,
    RecipientStatus, Signature, Team, Unsubscribe,
};
use app::services::mail::{
    EmailThread, InboundMessage, InboundProcessor, MailError, ProcessInboundMessage, SendResult, reserve_send,
    send_email,
};
use app::support::suppression;
use laravel::db::values;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::url;
use serde_json::{Value, json};
use support::mail::{RecordingMailer, connection, path_of, smtp_settings};

fn time(text: &str) -> Timestamp {
    text.parse().expect("a timestamp")
}

struct Fixture {
    team: Team,
    connection: MailerConnection,
    campaign: Campaign,
    step: CampaignStep,
    contact: Contact,
    recipient: Recipient,
    email: CampaignEmail,
}

/// An active campaign with a connection, a contact, a recipient and a scheduled email that is due.
async fn fixture(active_connection: bool) -> laravel::Result<Fixture> {
    let team = Team::factory().create().await?;
    let mut connection = connection(&team, MailerType::Smtp, smtp_settings()).await?;

    if !active_connection {
        update!(connection {
            status: MailerConnectionStatus::Deactivated
        })
        .await?;
    }

    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        timezone: "UTC",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(connection.id),
        started_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let step = create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        subject: "Hello {{name}}",
        body: "<p>{{email}} / {{company}} / {{unknown}}</p>",
        day: Some(0),
    })
    .await?;

    let contact = create!(Contact {
        team_id: team.id,
        name: "Ada Lovelace",
    })
    .await?;

    create!(ContactIdentity {
        team_id: team.id,
        contact_id: contact.id,
        identity_type: ContactIdentityType::Email,
        normalized_value: "ada@example.com",
    })
    .await?;

    let field = create!(ContactField {
        team_id: team.id,
        name: "company",
    })
    .await?;

    create!(ContactProperty {
        contact_id: contact.id,
        contact_field_id: field.id,
        value: Some("Analytical Engines"),
    })
    .await?;

    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
        status: RecipientStatus::Active,
    })
    .await?;

    let email = scheduled_email(&campaign, &step, &recipient, &connection).await?;

    Ok(Fixture {
        team,
        connection,
        campaign,
        step,
        contact,
        recipient,
        email,
    })
}

async fn scheduled_email(
    campaign: &Campaign,
    step: &CampaignStep,
    recipient: &Recipient,
    connection: &MailerConnection,
) -> laravel::Result<CampaignEmail> {
    create!(CampaignEmail {
        campaign_id: campaign.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        mailer_connection_id: Some(connection.id),
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Scheduled,
        scheduled_at: Some(laravel::now().timestamp()),
    })
    .await
}

/// Sends weekdays from 09:00 to 17:00.
fn weekday_window() -> Option<Value> {
    Some(json!({
        "sending_days": [1, 2, 3, 4, 5],
        "sending_hour_from": 9,
        "sending_hour_to": 17,
    }))
}

async fn run(mailer: &RecordingMailer, email: &CampaignEmail) -> laravel::Result<()> {
    send_email(email.id, mailer).await
}

async fn reload(email: &CampaignEmail) -> laravel::Result<CampaignEmail> {
    CampaignEmail::find_or_fail(email.id).await
}

async fn connection_of(fixture: &Fixture) -> laravel::Result<MailerConnection> {
    MailerConnection::find_or_fail(fixture.connection.id).await
}

/// Another due email on the fixture's campaign, to a new recipient.
async fn another_email(fixture: &Fixture, address: &str) -> laravel::Result<CampaignEmail> {
    let contact = create!(Contact {
        team_id: fixture.team.id,
        name: "Grace Hopper",
    })
    .await?;

    create!(ContactIdentity {
        team_id: fixture.team.id,
        contact_id: contact.id,
        identity_type: ContactIdentityType::Email,
        normalized_value: address,
    })
    .await?;

    let recipient = create!(Recipient {
        campaign_id: fixture.campaign.id,
        contact_id: contact.id,
        status: RecipientStatus::Active,
    })
    .await?;

    scheduled_email(&fixture.campaign, &fixture.step, &recipient, &fixture.connection).await
}

/// A follow-up step and its due email for the fixture's recipient.
async fn follow_up(fixture: &Fixture, threaded: bool) -> laravel::Result<CampaignEmail> {
    let step = create!(CampaignStep {
        campaign_id: fixture.campaign.id,
        sequence: 2,
        subject: "Following up",
        body: "<p>Hi</p>",
        day: Some(1),
        is_threaded: threaded,
    })
    .await?;

    scheduled_email(&fixture.campaign, &step, &fixture.recipient, &fixture.connection).await
}

fn timed_out() -> MailError {
    MailError::smtp("Connection to \"smtp.example.com:587\" timed out.", 0)
}

#[laravel::test]
async fn sends_the_rendered_email_and_schedules_the_next_step(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    let second = create!(CampaignStep {
        campaign_id: fixture.campaign.id,
        sequence: 2,
        subject: "Second",
        body: "<p>Second</p>",
        day: Some(1),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Sent);
    assert!(email.dispatched_at.is_some());
    assert_eq!(connection_of(&fixture).await?.sent_count, 1);

    assert_eq!(mailer.count(), 1);

    let mail = mailer.mail(0);

    assert_eq!(mail.to, "ada@example.com");
    assert_eq!(mail.to_name.as_deref(), Some("Ada Lovelace"));
    assert_eq!(mail.subject, "Hello Ada Lovelace");
    assert!(
        mail.html.starts_with("<p>ada@example.com / Analytical Engines / </p>"),
        "{}",
        mail.html
    );
    assert!(mail.html.contains(r#"width="1" height="1""#), "{}", mail.html);

    let next = CampaignEmail::query()
        .filter(CampaignEmail::recipient_id.eq(fixture.recipient.id) & CampaignEmail::campaign_step_id.eq(second.id))
        .first()
        .await?
        .expect("the next step is queued");

    assert_eq!(next.status, EmailStatus::Scheduled);

    Ok(())
}

#[laravel::test]
async fn the_job_sends_through_the_mailer_in_the_container(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    app.job(SendEmail {
        email: fixture.email.clone(),
    })
    .await
    .assert_succeeded();

    assert_eq!(mailer.count(), 1);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn omits_the_display_name_when_the_contact_name_is_blank_or_an_email_address(
    app: Application,
) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    for name in ["", "  ", "ada@example.com"] {
        let mut fixture = fixture(true).await?;

        update!(fixture.contact { name: name }).await?;

        run(&mailer, &fixture.email).await?;
    }

    assert_eq!(mailer.count(), 3);

    for index in 0..3 {
        assert_eq!(mailer.mail(index).to, "ada@example.com");
        assert_eq!(mailer.mail(index).to_name, None);
    }

    Ok(())
}

#[laravel::test]
async fn sends_the_connection_signature_as_escaped_text_with_line_breaks(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    let signature = create!(Signature {
        team_id: fixture.team.id,
        name: "Signature",
        body: "Best regards\nAda Lovelace\nTom & Jerry <ada@example.com>",
    })
    .await?;

    update!(fixture.connection {
        signature_id: Some(signature.id)
    })
    .await?;
    update!(fixture.step {
        subject: "Hi {{signature}}",
        body: "<p>Hello</p><p>{{signature}}</p>",
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 1);
    assert_eq!(mailer.mail(0).subject, "Hi ");
    assert!(
        mailer.mail(0).html.starts_with(
            "<p>Hello</p><p>Best regards<br />\nAda Lovelace<br />\nTom &amp; Jerry &lt;ada@example.com&gt;</p>"
        ),
        "{}",
        mailer.mail(0).html
    );

    Ok(())
}

#[laravel::test]
async fn escapes_contact_values_in_the_body_but_not_in_the_subject(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.contact {
        name: "Tom <Ops> & Co"
    })
    .await?;
    update!(fixture.step { body: "<p>Hi {{name}}</p>" }).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.mail(0).subject, "Hello Tom <Ops> & Co");
    assert!(
        mailer.mail(0).html.starts_with("<p>Hi Tom &lt;Ops&gt; &amp; Co</p>"),
        "{}",
        mailer.mail(0).html
    );

    Ok(())
}

#[laravel::test]
async fn marks_the_recipient_completed_after_the_last_step(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;

    let recipient = Recipient::find_or_fail(fixture.recipient.id).await?;

    assert_eq!(recipient.status, RecipientStatus::Completed);
    assert!(recipient.last_delivered_at.is_some());
    assert_eq!(CampaignEmail::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn does_nothing_when_the_campaign_is_not_active(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.campaign {
        status: CampaignStatus::Stopped
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Scheduled);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn defers_the_email_while_its_mailer_connection_is_not_active(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(false).await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-02T13:00:00Z")));
    assert_eq!(
        email.data.as_ref().unwrap()["deferred_for_connection"],
        json!(fixture.connection.id)
    );
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn defers_the_email_for_an_inactive_connection_inside_the_sending_window(
    app: Application,
) -> laravel::Result<()> {
    // Friday 16:30; an hour later is past the 09:00-17:00 weekday window.
    app.travel_to(time("2026-02-06T16:30:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(false).await?;

    update!(fixture.campaign { settings: weekday_window() }).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(
        reload(&fixture.email).await?.scheduled_at,
        Some(time("2026-02-09T09:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn fails_the_email_when_no_mailer_connection_is_set_at_all(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.campaign {
        mailer_connection_id: None
    })
    .await?;
    update!(fixture.email {
        mailer_connection_id: None
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn records_the_campaign_connection_on_an_email_that_was_seeded_without_one(
    app: Application,
) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.email {
        mailer_connection_id: None
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Sent);
    assert_eq!(email.mailer_connection_id, Some(fixture.connection.id));
    assert_eq!(mailer.mail(0).connection.id, fixture.connection.id);

    Ok(())
}

#[laravel::test]
async fn reschedules_the_email_when_the_connection_is_rate_limited(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-01T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    // Inside today's window, so the counter is not reset first.
    update!(fixture.connection {
        sending_limit: Some(1),
        sent_count: 1,
        sending_limit_refreshed_at: Some(time("2026-02-02T12:00:00Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-02T12:00:00Z")));
    assert_eq!(connection_of(&fixture).await?.rate_limit_expired_at, email.scheduled_at);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn reschedules_the_email_within_the_sending_window_when_the_connection_is_rate_limited(
    app: Application,
) -> laravel::Result<()> {
    // Friday 16:50; the cap lifts at midnight, after the 17:00 close.
    app.travel_to(time("2026-02-06T16:50:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.campaign { settings: weekday_window() }).await?;
    update!(fixture.connection {
        sending_limit: Some(1),
        sent_count: 1,
        sending_limit_refreshed_at: Some(time("2026-02-07T00:00:00Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(
        reload(&fixture.email).await?.scheduled_at,
        Some(time("2026-02-09T09:00:00Z"))
    );
    assert_eq!(
        connection_of(&fixture).await?.rate_limit_expired_at,
        Some(time("2026-02-07T00:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn reschedules_an_overdue_email_instead_of_sending_it_outside_the_sending_window(
    app: Application,
) -> laravel::Result<()> {
    // Saturday just after the UTC rollover; the email came due on Friday.
    app.travel_to(time("2026-02-07T00:05:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.campaign { settings: weekday_window() }).await?;
    update!(fixture.email {
        scheduled_at: Some(time("2026-02-06T16:00:00Z"))
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-09T09:00:00Z")));
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn holds_a_capped_email_until_the_daily_sending_limit_refreshes(app: Application) -> laravel::Result<()> {
    // Mid-morning: the cap does not lift until the next UTC midnight, so a short retry would only push
    // the same email back again and again.
    app.travel_to(time("2026-02-03T10:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.connection {
        sending_limit: Some(50),
        sent_count: 50,
        sending_limit_refreshed_at: Some(time("2026-02-04T00:00:00Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-04T00:00:00Z")));
    assert_eq!(
        connection_of(&fixture).await?.rate_limit_expired_at,
        Some(time("2026-02-04T00:00:00Z"))
    );
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn defers_the_email_within_the_sending_window_while_the_connection_is_spacing_out_sends(
    app: Application,
) -> laravel::Result<()> {
    // Friday 16:59; the interval ends after the 17:00 close.
    app.travel_to(time("2026-02-06T16:59:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.campaign { settings: weekday_window() }).await?;
    update!(fixture.connection {
        min_seconds_between_sends: Some(120),
        last_sent_at: Some(time("2026-02-06T16:58:30Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-09T09:00:00Z")));
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn records_the_send_time_once_the_connection_interval_has_passed(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.connection {
        min_seconds_between_sends: Some(120),
        last_sent_at: Some(time("2026-02-02T11:58:00Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 1);
    assert_eq!(
        connection_of(&fixture).await?.last_sent_at,
        Some(time("2026-02-02T12:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn bounces_only_the_email_when_the_provider_rejects_the_recipient(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.fail_with(MailError::smtp(
        "Expected response code \"250/251/252\" but got code \"550\", with message \"550 5.1.1 User unknown\".",
        550,
    ));

    let fixture = fixture(true).await?;

    create!(CampaignStep {
        campaign_id: fixture.campaign.id,
        sequence: 2,
        subject: "Second",
        body: "<p>Second</p>",
        day: Some(1),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;
    let error = &email.data.as_ref().unwrap()["last_error"];

    assert_eq!(email.status, EmailStatus::Bounced);
    assert_eq!(error["type"], "recipient");
    assert!(error["message"].as_str().unwrap().contains("User unknown"));
    assert_eq!(
        Recipient::find_or_fail(fixture.recipient.id).await?.status,
        RecipientStatus::Bounced
    );
    assert_eq!(
        Contact::find_or_fail(fixture.contact.id).await?.status,
        ContactStatus::Bounced
    );
    assert_eq!(connection_of(&fixture).await?.status, MailerConnectionStatus::Active);
    assert_eq!(CampaignEmail::query().count().await?, 1);

    let suppressed = Unsubscribe::query().get().await?;

    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].email, "ada@example.com");
    assert_eq!(suppressed[0].reason.as_deref(), Some("bounce"));

    Ok(())
}

#[laravel::test]
async fn retries_a_transient_failure_with_backoff_and_keeps_the_connection_active(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);

    mailer.fail_with(MailError::smtp(
        "Expected response code \"250\" but got code \"451\".",
        451,
    ));

    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;
    let data = email.data.as_ref().unwrap();

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-02T12:15:00Z")));
    assert_eq!(data["send_attempts"], 1);
    assert_eq!(data["last_error"]["type"], "transient");
    assert_eq!(connection_of(&fixture).await?.status, MailerConnectionStatus::Active);

    app.travel_to(time("2026-02-02T12:15:00Z"));

    run(&mailer, &email).await?;

    let email = reload(&email).await?;

    assert_eq!(email.scheduled_at, Some(time("2026-02-02T12:45:00Z")));
    assert_eq!(email.data.as_ref().unwrap()["send_attempts"], 2);

    Ok(())
}

#[laravel::test]
async fn retries_a_transient_failure_inside_the_sending_window(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-06T16:50:00Z"));

    let mailer = RecordingMailer::install(&app);

    mailer.fail_with(timed_out());

    let mut fixture = fixture(true).await?;

    update!(fixture.campaign { settings: weekday_window() }).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(
        reload(&fixture.email).await?.scheduled_at,
        Some(time("2026-02-09T09:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn fails_the_email_once_transient_failures_use_up_the_attempts(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.fail_with(MailError::runtime("Something unexpected"));

    let mut fixture = fixture(true).await?;

    update!(fixture.email {
        data: Some(json!({ "send_attempts": 4 }))
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Failed);
    assert_eq!(email.data.as_ref().unwrap()["send_attempts"], 5);
    assert_eq!(connection_of(&fixture).await?.status, MailerConnectionStatus::Active);

    Ok(())
}

#[laravel::test]
async fn deactivates_the_connection_and_defers_the_email_when_authentication_fails(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let error = MailError::smtp(
        "Failed to authenticate on SMTP server with username \"mailer-user\".",
        535,
    );

    mailer.fail_with(error.clone());

    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;
    let data = email.data.as_ref().unwrap();

    assert_eq!(email.status, EmailStatus::Scheduled);
    assert_eq!(email.scheduled_at, Some(time("2026-02-02T13:00:00Z")));
    assert_eq!(data["deferred_for_connection"], json!(fixture.connection.id));
    assert_eq!(data["last_error"]["type"], "connection");

    let connection = connection_of(&fixture).await?;

    assert_eq!(connection.status, MailerConnectionStatus::Deactivated);
    assert_eq!(connection.exception_type.as_deref(), Some(error.class_name()));
    assert!(
        connection.exception_data.as_ref().unwrap()["message"]
            .as_str()
            .unwrap()
            .contains("Failed to authenticate")
    );
    assert!(connection.threw_at.is_some());
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn clears_the_deferral_flag_once_the_email_is_sent(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.email {
        data: Some(json!({ "deferred_for_connection": fixture.connection.id }))
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Sent);
    assert!(email.data.as_ref().unwrap().get("deferred_for_connection").is_none());

    Ok(())
}

#[laravel::test]
async fn persists_message_id_and_thread_id_when_the_mailer_returns_them(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.answer_with(SendResult {
        message_id: Some("<msg-123@example.com>".to_owned()),
        thread_id: Some("thread-abc".to_owned()),
        reply_to_id: None,
    });

    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Sent);
    assert_eq!(email.message_id, "<msg-123@example.com>");
    assert_eq!(email.thread_id, "thread-abc");

    Ok(())
}

#[laravel::test]
async fn does_not_send_again_while_the_same_email_is_already_being_sent(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    // Stand in for a second worker picking up a duplicate job for this email while this send is
    // still in flight.
    let (other_mailer, email_id) = (Arc::clone(&mailer), fixture.email.id);

    mailer.while_sending(Arc::new(move |_| {
        let mailer = Arc::clone(&other_mailer);

        Box::pin(async move {
            send_email(email_id, mailer.as_ref())
                .await
                .map_err(|error| MailError::runtime(error.to_string()))
        })
    }));

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 1);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Sent);
    assert_eq!(connection_of(&fixture).await?.sent_count, 1);

    Ok(())
}

#[laravel::test]
async fn starts_a_new_sending_window_when_the_utc_day_rolls_over(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-01T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    // Yesterday's window, and the limit was already reached in it.
    update!(fixture.connection {
        sending_limit: Some(1),
        sent_count: 1,
        sending_limit_refreshed_at: Some(time("2026-02-01T00:00:00Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    let connection = connection_of(&fixture).await?;

    assert_eq!(mailer.count(), 1);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Sent);
    assert_eq!(connection.sent_count, 1);
    assert_eq!(
        connection.sending_limit_refreshed_at,
        Some(time("2026-02-02T00:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn does_not_let_concurrent_workers_send_past_the_connection_sending_limit(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.connection {
        sending_limit: Some(2),
        sent_count: 1,
        sending_limit_refreshed_at: Some(time("2026-02-03T00:00:00Z")),
    })
    .await?;

    let other = another_email(&fixture, "grace@example.com").await?;

    // Stand in for a second worker sending another email through the same connection while this send
    // is still in flight. Both read the counter below the limit before either send completes.
    let (other_mailer, other_id) = (Arc::clone(&mailer), other.id);

    mailer.while_sending(Arc::new(move |sent| {
        let mailer = Arc::clone(&other_mailer);

        Box::pin(async move {
            if sent == 1 {
                send_email(other_id, mailer.as_ref())
                    .await
                    .map_err(|error| MailError::runtime(error.to_string()))?;
            }

            Ok(())
        })
    }));

    run(&mailer, &fixture.email).await?;

    let other = reload(&other).await?;

    assert_eq!(mailer.recipients(), ["ada@example.com"]);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Sent);
    assert_eq!(other.status, EmailStatus::Scheduled);
    assert_eq!(other.scheduled_at, Some(time("2026-02-03T00:00:00Z")));
    assert_eq!(connection_of(&fixture).await?.sent_count, 2);

    Ok(())
}

#[laravel::test]
async fn releases_the_reserved_send_when_the_send_fails(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);

    mailer.fail_with(MailError::smtp("Connection timed out", 0));

    let mut fixture = fixture(true).await?;

    update!(fixture.connection {
        sending_limit: Some(5),
        sent_count: 3,
        sending_limit_refreshed_at: Some(time("2026-02-03T00:00:00Z")),
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Scheduled);
    assert_eq!(connection_of(&fixture).await?.sent_count, 3);

    Ok(())
}

#[laravel::test]
async fn a_worker_holding_a_stale_copy_cannot_reserve_the_last_slot_another_took(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mut fixture = fixture(true).await?;

    // One slot left, and both workers read it.
    update!(fixture.connection {
        sending_limit: Some(2),
        sent_count: 1,
        sending_limit_refreshed_at: Some(time("2026-02-03T00:00:00Z")),
    })
    .await?;

    let mut stale = connection_of(&fixture).await?;
    let mut other_worker = connection_of(&fixture).await?;

    assert!(reserve_send(&mut other_worker).await?);
    assert!(!reserve_send(&mut stale).await?);

    assert_eq!(connection_of(&fixture).await?.sent_count, 2);

    Ok(())
}

#[laravel::test]
async fn does_not_give_back_a_slot_in_the_next_sending_window_when_a_send_fails_after_the_rollover(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T23:59:59Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.connection {
        sending_limit: Some(1),
        sent_count: 0,
        sending_limit_refreshed_at: Some(time("2026-02-03T00:00:00Z")),
    })
    .await?;

    let other = another_email(&fixture, "grace@example.com").await?;
    let third = another_email(&fixture, "alan@example.com").await?;

    // While the first send waits on the server, the UTC day rolls over and a second worker opens the
    // new window and sends; then the first fails.
    let (other_mailer, other_id, clock) = (Arc::clone(&mailer), other.id, app.clone());

    mailer.while_sending(Arc::new(move |sent| {
        let (mailer, clock) = (Arc::clone(&other_mailer), clock.clone());

        Box::pin(async move {
            if sent == 1 {
                clock.travel_to(time("2026-02-03T00:00:30Z"));

                send_email(other_id, mailer.as_ref())
                    .await
                    .map_err(|error| MailError::runtime(error.to_string()))?;

                return Err(MailError::smtp("Connection timed out", 0));
            }

            Ok(())
        })
    }));

    run(&mailer, &fixture.email).await?;

    let connection = connection_of(&fixture).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Scheduled);
    assert_eq!(reload(&other).await?.status, EmailStatus::Sent);
    assert_eq!(connection.sent_count, 1);
    assert_eq!(
        connection.sending_limit_refreshed_at,
        Some(time("2026-02-04T00:00:00Z"))
    );

    // The new day's one slot is used, so a third email is held.
    run(&mailer, &third).await?;

    assert_eq!(mailer.recipients(), ["ada@example.com", "grace@example.com"]);
    assert_eq!(reload(&third).await?.scheduled_at, Some(time("2026-02-04T00:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn does_not_reset_sends_another_worker_counted_in_the_new_sending_window(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-02-02T12:00:00Z"));

    let mut fixture = fixture(true).await?;

    // Yesterday's window, already capped.
    update!(fixture.connection {
        sending_limit: Some(5),
        sent_count: 5,
        sending_limit_refreshed_at: Some(time("2026-02-02T00:00:00Z")),
    })
    .await?;

    let mut stale = connection_of(&fixture).await?;
    let mut other_worker = connection_of(&fixture).await?;

    // The second worker opens the new window and sends before the first one continues.
    assert!(reserve_send(&mut other_worker).await?);
    assert_eq!(connection_of(&fixture).await?.sent_count, 1);

    assert!(reserve_send(&mut stale).await?);

    let connection = connection_of(&fixture).await?;

    assert_eq!(connection.sent_count, 2);
    assert_eq!(
        connection.sending_limit_refreshed_at,
        Some(time("2026-02-03T00:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn opens_a_sending_window_on_the_first_send_for_a_connection(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-01T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.connection {
        sending_limit: Some(5)
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(
        connection_of(&fixture).await?.sending_limit_refreshed_at,
        Some(time("2026-02-02T00:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn does_not_send_an_email_that_has_already_been_sent(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;
    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 1);
    assert_eq!(connection_of(&fixture).await?.sent_count, 1);

    Ok(())
}

#[laravel::test]
async fn does_not_send_an_email_that_was_pushed_back_to_a_future_time(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-02-01T12:00:00Z"));

    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.email {
        scheduled_at: Some(time("2026-02-01T12:15:00Z"))
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Scheduled);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn does_not_send_an_email_that_is_still_pending(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.email {
        status: EmailStatus::Pending
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Pending);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn queues_only_one_job_per_campaign_email(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let fixture = fixture(true).await?;
    let other = another_email(&fixture, "grace@example.com").await?;

    assert!(SendEmail::dispatch_once(fixture.email.clone()).await?);
    assert!(!SendEmail::dispatch_once(fixture.email.clone()).await?);
    assert!(!SendEmail::dispatch_once(reload(&fixture.email).await?).await?);
    assert!(SendEmail::dispatch_once(other).await?);

    queue.assert_pushed_times::<SendEmail>(2);

    Ok(())
}

#[laravel::test]
async fn a_send_that_has_run_lets_the_email_be_queued_again(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let queue = queue::fake();
    let mut fixture = fixture(true).await?;

    mailer.fail_with(timed_out());

    assert!(SendEmail::dispatch_once(fixture.email.clone()).await?);

    app.job(SendEmail {
        email: fixture.email.clone(),
    })
    .await
    .assert_succeeded();

    update!(fixture.email {
        scheduled_at: Some(laravel::now().timestamp())
    })
    .await?;

    assert!(SendEmail::dispatch_once(fixture.email.clone()).await?);

    queue.assert_pushed_times::<SendEmail>(2);

    Ok(())
}

#[laravel::test]
async fn drops_a_queued_job_whose_email_was_deleted_before_it_ran(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;
    let email = fixture.email.clone();

    CampaignEmail::query()
        .filter(CampaignEmail::id.eq(email.id))
        .delete()
        .await?;

    app.job(SendEmail { email }).await.assert_deleted();

    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn a_threaded_follow_up_replies_to_the_previous_sent_step(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.answer_with(SendResult {
        message_id: Some("<first@example.com>".to_owned()),
        thread_id: Some("thread-1".to_owned()),
        reply_to_id: Some("provider-reply-1".to_owned()),
    });

    let fixture = fixture(true).await?;
    let follow_up = follow_up(&fixture, true).await?;

    run(&mailer, &fixture.email).await?;

    mailer.answer_with(SendResult {
        message_id: Some("<second@example.com>".to_owned()),
        thread_id: Some("thread-1".to_owned()),
        reply_to_id: None,
    });

    run(&mailer, &follow_up).await?;

    assert_eq!(mailer.count(), 2);
    assert_eq!(
        mailer.mail(1).thread,
        Some(EmailThread {
            message_id: Some("<first@example.com>".to_owned()),
            thread_id: Some("thread-1".to_owned()),
            reply_to_id: Some("provider-reply-1".to_owned()),
        })
    );

    let sent = reload(&follow_up).await?;

    assert_eq!(sent.status, EmailStatus::Sent);
    assert_eq!(sent.message_id, "<second@example.com>");
    assert_eq!(sent.thread_id, "thread-1");

    Ok(())
}

#[laravel::test]
async fn records_the_connection_that_sent_even_when_a_switch_repoints_the_row_mid_send(
    app: Application,
) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;
    let other = connection(&fixture.team, MailerType::Smtp, smtp_settings()).await?;

    // Stand in for the campaign switching connection while the provider call is in flight: the
    // still-scheduled row is moved.
    let (email_id, other_id) = (fixture.email.id, other.id);

    mailer.while_sending(Arc::new(move |_| {
        Box::pin(async move {
            CampaignEmail::query()
                .filter(CampaignEmail::id.eq(email_id))
                .update_values(values! { mailer_connection_id: other_id })
                .await
                .map_err(|error| MailError::runtime(error.to_string()))?;

            Ok(())
        })
    }));

    run(&mailer, &fixture.email).await?;

    let email = reload(&fixture.email).await?;

    assert_eq!(email.status, EmailStatus::Sent);
    assert_eq!(email.mailer_connection_id, Some(fixture.connection.id));

    Ok(())
}

#[laravel::test]
async fn a_threaded_follow_up_on_a_new_connection_keeps_only_the_portable_message_id(
    app: Application,
) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.answer_with(SendResult {
        message_id: Some("<first@example.com>".to_owned()),
        thread_id: Some("thread-1".to_owned()),
        reply_to_id: Some("provider-reply-1".to_owned()),
    });

    let fixture = fixture(true).await?;
    let mut follow_up = follow_up(&fixture, true).await?;

    run(&mailer, &fixture.email).await?;

    // The campaign moved to another mailbox, which cannot see the first email's provider thread or
    // message.
    let other = connection(&fixture.team, MailerType::Smtp, smtp_settings()).await?;

    update!(follow_up {
        mailer_connection_id: Some(other.id)
    })
    .await?;

    run(&mailer, &follow_up).await?;

    assert_eq!(mailer.count(), 2);
    assert_eq!(mailer.mail(1).connection.id, other.id);
    assert_eq!(
        mailer.mail(1).thread,
        Some(EmailThread {
            message_id: Some("<first@example.com>".to_owned()),
            thread_id: None,
            reply_to_id: None,
        })
    );

    Ok(())
}

#[laravel::test]
async fn an_unthreaded_follow_up_starts_a_new_conversation(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.answer_with(SendResult {
        message_id: Some("<first@example.com>".to_owned()),
        thread_id: Some("thread-1".to_owned()),
        reply_to_id: None,
    });

    let fixture = fixture(true).await?;
    let follow_up = follow_up(&fixture, false).await?;

    run(&mailer, &fixture.email).await?;
    run(&mailer, &follow_up).await?;

    assert_eq!(mailer.count(), 2);
    assert_eq!(mailer.mail(1).thread, None);

    Ok(())
}

#[laravel::test]
async fn a_threaded_follow_up_with_no_previous_message_id_starts_a_new_conversation(
    app: Application,
) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;
    let follow_up = follow_up(&fixture, true).await?;

    run(&mailer, &fixture.email).await?;
    run(&mailer, &follow_up).await?;

    assert_eq!(mailer.count(), 2);
    assert_eq!(mailer.mail(1).thread, None);

    Ok(())
}

#[laravel::test]
async fn persists_the_provider_reply_target_returned_by_the_mailer(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);

    mailer.answer_with(SendResult {
        message_id: Some("<outlook@example.com>".to_owned()),
        thread_id: Some("conv-1".to_owned()),
        reply_to_id: Some("graph-message-1".to_owned()),
    });

    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.reply_to_id, "graph-message-1");

    Ok(())
}

#[laravel::test]
async fn a_subsequent_send_is_skipped_after_the_recipient_unsubscribes(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    app.post(path_of(&url::signed_route(unsubscribe::store, &fixture.recipient)?))
        .await
        .assert_redirect_to("/unsubscribe/done");

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn an_unsubscribed_recipient_status_fails_the_email_without_sending(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.recipient {
        status: RecipientStatus::Unsubscribed
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);
    assert_eq!(mailer.count(), 0);

    Ok(())
}

#[laravel::test]
async fn a_sent_email_carries_signed_one_click_unsubscribe_headers(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 1);

    let mail = mailer.mail(0);
    let header = mail.header("List-Unsubscribe").expect("the unsubscribe header");

    assert_eq!(mail.header("List-Unsubscribe-Post"), Some("List-Unsubscribe=One-Click"));
    assert!(header.starts_with('<') && header.ends_with('>'), "{header}");

    let link = header.trim_matches(|character| character == '<' || character == '>');

    assert!(
        link.starts_with(&url::route(unsubscribe::store, &fixture.recipient)?),
        "{link}"
    );

    app.post(path_of(link))
        .header("sec-fetch-site", "cross-site")
        .form([("List-Unsubscribe", "One-Click")])
        .await
        .assert_ok();

    assert_eq!(
        Recipient::find_or_fail(fixture.recipient.id).await?.status,
        RecipientStatus::Unsubscribed
    );

    Ok(())
}

#[laravel::test]
async fn a_contact_flagged_do_not_contact_is_not_emailed(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.contact {
        do_not_contact_at: Some(laravel::now().timestamp())
    })
    .await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 0);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);

    Ok(())
}

#[laravel::test]
async fn a_contact_carrying_a_suppressed_status_is_not_emailed(app: Application) -> laravel::Result<()> {
    for status in [
        ContactStatus::Bounced,
        ContactStatus::Unsubscribed,
        ContactStatus::DoNotContact,
    ] {
        let mailer = RecordingMailer::install(&app);
        let mut fixture = fixture(true).await?;

        update!(fixture.contact {
            status: status
        })
        .await?;

        run(&mailer, &fixture.email).await?;

        assert_eq!(mailer.count(), 0, "{status:?} must not be emailed");
        assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);
    }

    Ok(())
}

#[laravel::test]
async fn a_listed_domain_suppresses_every_address_in_it(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    suppression::add(fixture.team.id, "@Example.COM", "manual", None, None).await?;

    assert_eq!(
        Unsubscribe::query()
            .filter(Unsubscribe::team_id.eq(fixture.team.id))
            .value(Unsubscribe::email)
            .await?
            .as_deref(),
        Some("@example.com")
    );

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 0);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);

    Ok(())
}

#[laravel::test]
async fn a_listed_domain_leaves_other_domains_and_teams_alone(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;
    let other = Team::factory().create().await?;

    suppression::add(fixture.team.id, "@mail.example.com", "manual", None, None).await?;
    suppression::add(other.id, "@example.com", "manual", None, None).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 1);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn a_contact_that_bounced_once_is_not_emailed_again_even_after_its_status_is_cleared(
    app: Application,
) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let mut fixture = fixture(true).await?;

    update!(fixture.email {
        status: EmailStatus::Sent,
        dispatched_at: Some(laravel::now().timestamp()),
    })
    .await?;

    ProcessInboundMessage
        .handle(
            &fixture.connection,
            &InboundMessage {
                message_id: "bounce@example.com".to_owned(),
                from_email: Some("MAILER-DAEMON@example.com".to_owned()),
                subject: "Undelivered Mail Returned to Sender".to_owned(),
                text: Some("<ada@example.com>: host mx.example.com said: 550 5.1.1 User unknown".to_owned()),
                ..InboundMessage::default()
            },
        )
        .await?;

    // A different campaign of the same team, for the same contact.
    let campaign = create!(Campaign {
        team_id: fixture.team.id,
        name: "Second campaign",
        timezone: "UTC",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(fixture.connection.id),
        started_at: Some(laravel::now().timestamp()),
    })
    .await?;
    let step = create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        subject: "Hello",
        body: "<p>Hi</p>",
    })
    .await?;
    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: fixture.contact.id,
        status: RecipientStatus::Active,
    })
    .await?;
    let mut email = create!(CampaignEmail {
        campaign_id: campaign.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        mailer_connection_id: Some(fixture.connection.id),
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Scheduled,
        scheduled_at: Some(laravel::now().timestamp()),
    })
    .await?;

    run(&mailer, &email).await?;

    assert_eq!(mailer.count(), 0);
    assert_eq!(reload(&email).await?.status, EmailStatus::Failed);

    // The address stays on the list, so clearing the contact's status does not make it sendable.
    update!(fixture.contact {
        status: ContactStatus::Contacted
    })
    .await?;
    update!(email {
        status: EmailStatus::Scheduled
    })
    .await?;

    run(&mailer, &email).await?;

    assert_eq!(mailer.count(), 0);
    assert_eq!(reload(&email).await?.status, EmailStatus::Failed);

    Ok(())
}

#[laravel::test]
async fn a_contact_is_not_emailed_when_any_of_its_addresses_is_suppressed(app: Application) -> laravel::Result<()> {
    let mailer = RecordingMailer::install(&app);
    let fixture = fixture(true).await?;

    create!(ContactIdentity {
        team_id: fixture.team.id,
        contact_id: fixture.contact.id,
        identity_type: ContactIdentityType::Email,
        normalized_value: "ada@work.example.org",
    })
    .await?;
    suppression::add(fixture.team.id, "ada@work.example.org", "manual", None, None).await?;

    run(&mailer, &fixture.email).await?;

    assert_eq!(mailer.count(), 0);
    assert_eq!(reload(&fixture.email).await?.status, EmailStatus::Failed);

    Ok(())
}
