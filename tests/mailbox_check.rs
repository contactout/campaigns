mod support;

use std::sync::Arc;

use app::jobs::CheckConnectionMailbox;
use app::models::{
    CampaignEmail, ContactStatus, EmailStatus, MailerConnection, MailerConnectionStatus, MailerType, RecipientStatus,
};
use app::services::mail::{InboundMessage, InboundProcessor, MESSAGES_PER_RUN, MailboxReader, check_mailbox};
use laravel::cache;
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::mail::{SentEmail, sent_email};
use support::mailbox::{BrokenMailbox, FailingProcessor, FakeMailboxReader, RecordingProcessor, SimulatedMailbox};

fn time(text: &str) -> Timestamp {
    text.parse().expect("a timestamp")
}

fn reply() -> InboundMessage {
    InboundMessage {
        message_id: "reply-message-id@example.com".to_owned(),
        in_reply_to: Some("sent-message-id@example.com".to_owned()),
        references: vec!["sent-message-id@example.com".to_owned()],
        from_email: Some("ada@example.com".to_owned()),
        subject: "Re: Hello".to_owned(),
        text: Some("Sounds great.".to_owned()),
        ..InboundMessage::default()
    }
}

/// An unmatched message received at the given time.
fn message_at(id: &str, received_at: &str) -> InboundMessage {
    InboundMessage {
        message_id: format!("<{id}@example.com>"),
        from_email: Some("someone@example.com".to_owned()),
        subject: "Hello".to_owned(),
        received_at: Some(time(received_at)),
        ..InboundMessage::default()
    }
}

async fn checked_at(fixture: &SentEmail) -> laravel::Result<Option<Timestamp>> {
    Ok(MailerConnection::find_or_fail(fixture.connection.id)
        .await?
        .last_checked_at)
}

async fn set_checked_at(fixture: &mut SentEmail, at: &str) -> laravel::Result<()> {
    update!(fixture.connection {
        last_checked_at: Some(time(at))
    })
    .await?;

    Ok(())
}

async fn poll(
    fixture: &SentEmail,
    reader: &dyn MailboxReader,
    processor: &dyn InboundProcessor,
) -> laravel::Result<()> {
    let connection = MailerConnection::find_or_fail(fixture.connection.id).await?;

    check_mailbox(&connection, reader, processor).await
}

/// Poll until the cursor reaches the current time, returning how many messages each poll handled.
async fn poll_until_caught_up(
    fixture: &SentEmail,
    reader: &dyn MailboxReader,
    processor: &RecordingProcessor,
) -> laravel::Result<Vec<usize>> {
    let mut per_poll = Vec::new();

    for _ in 0..10 {
        let before = processor.count();

        poll(fixture, reader, processor).await?;

        per_poll.push(processor.count() - before);

        if checked_at(fixture).await? == Some(laravel::now().timestamp()) {
            break;
        }
    }

    Ok(per_poll)
}

fn unique(ids: Vec<String>) -> Vec<String> {
    let mut ids = ids;

    ids.sort();
    ids.dedup();

    ids
}

fn ids_of(mailbox: &[InboundMessage]) -> Vec<String> {
    unique(mailbox.iter().map(|message| message.message_id.clone()).collect())
}

#[laravel::test]
async fn the_job_processes_messages_and_records_the_last_checked_time(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let fixture = sent_email().await?;
    let reader = Arc::new(FakeMailboxReader::new(vec![reply()], false));

    app.swap_as(Arc::clone(&reader) as Arc<dyn MailboxReader>);

    app.job(CheckConnectionMailbox {
        mailer_connection: fixture.connection.clone(),
    })
    .await
    .assert_succeeded();

    assert_eq!(
        CampaignEmail::find_or_fail(fixture.email.id).await?.status,
        EmailStatus::Replied
    );

    let fetched = reader.fetched.lock().unwrap().clone();

    assert_eq!(fetched.len(), 1);
    assert_eq!(fetched[0].connection_id, fixture.connection.id);
    assert_eq!(fetched[0].limit, MESSAGES_PER_RUN);
    assert_eq!(checked_at(&fixture).await?, Some(time("2026-03-01T10:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn the_job_reads_messages_since_the_previously_checked_time(app: Application) -> laravel::Result<()> {
    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T09:00:00Z").await?;

    let reader = Arc::new(FakeMailboxReader::default());

    app.swap_as(Arc::clone(&reader) as Arc<dyn MailboxReader>);

    app.job(CheckConnectionMailbox {
        mailer_connection: fixture.connection.clone(),
    })
    .await
    .assert_succeeded();

    let fetched = reader.fetched.lock().unwrap().clone();

    assert_eq!(fetched.len(), 1);
    assert_eq!(fetched[0].since, Some(time("2026-03-01T09:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn a_connection_that_was_never_polled_reads_from_when_it_was_created(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    update!(fixture.connection {
        created_at: Some(time("2026-02-01T08:30:00Z"))
    })
    .await?;

    let reader = FakeMailboxReader::default();

    poll(&fixture, &reader, &RecordingProcessor::default()).await?;

    assert_eq!(
        reader.fetched.lock().unwrap()[0].since,
        Some(time("2026-02-01T08:30:00Z"))
    );

    Ok(())
}

/// Moves the clock on while it reads, as a slow poll would.
struct SlowMailbox(Application);

#[async_trait::async_trait]
impl MailboxReader for SlowMailbox {
    async fn fetch(
        &self,
        _connection: &MailerConnection,
        _since: Option<Timestamp>,
        _limit: usize,
        _before: Option<Timestamp>,
        _skip: &[String],
    ) -> Result<app::services::mail::MailboxBatch, app::services::mail::MailError> {
        self.0.travel_to(time("2026-03-01T10:07:00Z"));

        Ok(app::services::mail::MailboxBatch::empty())
    }
}

#[laravel::test]
async fn the_cursor_advances_to_when_the_fetch_started_not_when_it_finished(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let fixture = sent_email().await?;

    poll(&fixture, &SlowMailbox(app.clone()), &RecordingProcessor::default()).await?;

    assert_eq!(checked_at(&fixture).await?, Some(time("2026-03-01T10:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn the_job_keeps_the_cursor_when_the_mailbox_cannot_be_read(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T09:00:00Z").await?;

    app.swap_as(Arc::new(BrokenMailbox("Graph returned 503.")) as Arc<dyn MailboxReader>);

    app.job(CheckConnectionMailbox {
        mailer_connection: fixture.connection.clone(),
    })
    .await
    .assert_failed();

    assert_eq!(checked_at(&fixture).await?, Some(time("2026-03-01T09:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn a_truncated_batch_resumes_from_the_second_of_the_newest_message_processed(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T06:00:00Z").await?;

    let reader = FakeMailboxReader::new(
        vec![
            message_at("a", "2026-03-01T07:00:00Z"),
            message_at("b", "2026-03-01T07:15:30.750Z"),
        ],
        true,
    );

    poll(&fixture, &reader, &RecordingProcessor::default()).await?;

    // Whole seconds: what is stored is exactly what the next run reads from.
    assert_eq!(checked_at(&fixture).await?, Some(time("2026-03-01T07:15:30Z")));
    assert_eq!(reader.fetched.lock().unwrap().len(), 1);

    Ok(())
}

async fn drains_a_second_holding_more_than_a_run(app: &Application, tie_time: &str) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T06:00:00Z").await?;

    let mut mailbox: Vec<InboundMessage> = (1..=MESSAGES_PER_RUN + 50)
        .map(|i| message_at(&format!("tie-{i}"), tie_time))
        .collect();

    mailbox.push(message_at("later", "2026-03-01T07:00:05Z"));

    let processor = RecordingProcessor::default();

    poll_until_caught_up(
        &fixture,
        &SimulatedMailbox {
            mailbox: mailbox.clone(),
        },
        &processor,
    )
    .await?;

    assert_eq!(unique(processor.ids()), ids_of(&mailbox));
    assert_eq!(checked_at(&fixture).await?, Some(time("2026-03-01T10:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn more_mail_in_one_whole_second_than_a_run_takes_is_all_processed_across_polls(
    app: Application,
) -> laravel::Result<()> {
    drains_a_second_holding_more_than_a_run(&app, "2026-03-01T07:00:00Z").await
}

#[laravel::test]
async fn more_mail_in_one_millisecond_stamped_second_than_a_run_takes_is_all_processed_across_polls(
    app: Application,
) -> laravel::Result<()> {
    drains_a_second_holding_more_than_a_run(&app, "2026-03-01T07:00:00.500Z").await
}

#[laravel::test]
async fn a_large_backlog_spread_over_time_is_drained_in_order_across_polls(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T06:00:00Z").await?;

    let base = time("2026-03-01T07:00:00.250Z").as_millisecond();
    let mailbox: Vec<InboundMessage> = (1..=250)
        .map(|i| InboundMessage {
            received_at: Timestamp::from_millisecond(base + (i / 3) * 1000).ok(),
            ..message_at(&format!("m-{i}"), "2026-03-01T07:00:00Z")
        })
        .collect();

    let processor = RecordingProcessor::default();
    let per_poll = poll_until_caught_up(
        &fixture,
        &SimulatedMailbox {
            mailbox: mailbox.clone(),
        },
        &processor,
    )
    .await?;

    assert_eq!(unique(processor.ids()), ids_of(&mailbox));
    assert!(per_poll.len() <= 5, "{per_poll:?}");

    Ok(())
}

#[laravel::test]
async fn a_second_holding_several_runs_of_mail_drains_a_batch_at_a_time_skipping_nothing(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T07:00:00Z").await?;

    let mut mailbox: Vec<InboundMessage> = (1..=MESSAGES_PER_RUN * 2 + 50)
        .map(|i| message_at(&format!("tie-{i}"), "2026-03-01T07:00:00.500Z"))
        .collect();

    mailbox.push(message_at("later", "2026-03-01T07:00:05Z"));

    let processor = RecordingProcessor::default();
    let per_poll = poll_until_caught_up(
        &fixture,
        &SimulatedMailbox {
            mailbox: mailbox.clone(),
        },
        &processor,
    )
    .await?;

    // 100 from the first poll, then the checkpointed drain: 100, then the last 50, then the later mail.
    assert_eq!(per_poll, [100, 100, 50, 1]);
    assert_eq!(processor.count(), 251);
    assert_eq!(unique(processor.ids()), ids_of(&mailbox));

    let key = format!(
        "mailbox-boundary:{}:{}",
        fixture.connection.id,
        time("2026-03-01T07:00:00Z").as_second()
    );

    assert!(!cache::has(&key).await?);

    Ok(())
}

#[laravel::test]
async fn a_drain_interrupted_before_its_checkpoint_is_saved_redoes_only_that_batch(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T07:00:00Z").await?;

    let mailbox: Vec<InboundMessage> = (1..=MESSAGES_PER_RUN * 2 + 50)
        .map(|i| message_at(&format!("tie-{i}"), "2026-03-01T07:00:00Z"))
        .collect();
    let reader = SimulatedMailbox {
        mailbox: mailbox.clone(),
    };
    let processor = RecordingProcessor::default();

    // The first poll checkpoints the first 100. The second dies part-way, as a worker timeout would.
    poll(&fixture, &reader, &processor).await?;

    let error = poll(&fixture, &reader, &FailingProcessor::on(40)).await.unwrap_err();

    assert!(error.to_string().contains("Worker timed out."), "{error}");

    let per_poll = poll_until_caught_up(&fixture, &reader, &processor).await?;

    assert_eq!(per_poll, [100, 50, 0]);
    assert_eq!(unique(processor.ids()), ids_of(&mailbox));

    Ok(())
}

#[laravel::test]
async fn a_truncated_batch_without_received_times_leaves_the_cursor_for_the_next_run(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let mut fixture = sent_email().await?;

    set_checked_at(&mut fixture, "2026-03-01T07:00:00Z").await?;

    poll(
        &fixture,
        &FakeMailboxReader::new(vec![], true),
        &RecordingProcessor::default(),
    )
    .await?;

    assert_eq!(checked_at(&fixture).await?, Some(time("2026-03-01T07:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn reading_the_same_reply_again_keeps_the_original_reply_time(app: Application) -> laravel::Result<()> {
    app.travel_to(time("2026-03-01T10:00:00Z"));

    let fixture = sent_email().await?;

    app.swap_as(Arc::new(FakeMailboxReader::new(vec![reply()], false)) as Arc<dyn MailboxReader>);

    app.job(CheckConnectionMailbox {
        mailer_connection: fixture.connection.clone(),
    })
    .await
    .assert_succeeded();

    app.travel_to(time("2026-03-01T10:10:00Z"));

    app.job(CheckConnectionMailbox {
        mailer_connection: MailerConnection::find_or_fail(fixture.connection.id).await?,
    })
    .await
    .assert_succeeded();

    let email = CampaignEmail::find_or_fail(fixture.email.id).await?;
    let recipient = app::models::Recipient::find_or_fail(fixture.recipient.id).await?;

    assert_eq!(email.status, EmailStatus::Replied);
    assert_eq!(email.replied_at, Some(time("2026-03-01T10:00:00Z")));
    assert_eq!(recipient.status, RecipientStatus::Replied);
    assert_eq!(recipient.last_responded_at, Some(time("2026-03-01T10:00:00Z")));
    assert_eq!(
        app::models::Contact::find_or_fail(fixture.contact.id).await?.status,
        ContactStatus::Replied
    );

    Ok(())
}

fn imap_settings() -> serde_json::Value {
    json!({
        "host": "smtp.example.com",
        "port": 587,
        "encryption": "tls",
        "from_email": "sender@example.com",
        "imap_host": "imap.example.com",
    })
}

#[laravel::test]
async fn the_command_dispatches_a_check_for_each_eligible_connection(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = app::models::Team::factory().create().await?;

    let eligible = support::mail::connection(&team, MailerType::Smtp, imap_settings()).await?;

    // Active but without an IMAP host.
    support::mail::connection(&team, MailerType::Smtp, support::mail::smtp_settings()).await?;

    // Has an IMAP host but is not active.
    let mut inactive = support::mail::connection(&team, MailerType::Smtp, imap_settings()).await?;

    update!(inactive {
        status: MailerConnectionStatus::Deactivated
    })
    .await?;

    app.command("campaigns:check-mailboxes")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 1 mailbox check(s).");

    queue.assert_pushed_times::<CheckConnectionMailbox>(1);
    queue.assert_pushed_where::<CheckConnectionMailbox>(|job| job.mailer_connection.id == eligible.id);

    Ok(())
}

#[laravel::test]
async fn the_command_dispatches_active_gmail_connections_without_an_imap_host(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = app::models::Team::factory().create().await?;

    let gmail = support::mail::connection(
        &team,
        MailerType::Gmail,
        support::mail::oauth_settings("user@gmail.com"),
    )
    .await?;
    let outlook = support::mail::connection(
        &team,
        MailerType::Outlook,
        support::mail::oauth_settings("user@outlook.com"),
    )
    .await?;

    support::mail::connection(
        &team,
        MailerType::Smtp,
        json!({ "host": "smtp.example.com", "from_email": "smtp@example.com" }),
    )
    .await?;

    app.command("campaigns:check-mailboxes")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 2 mailbox check(s).");

    queue.assert_pushed_times::<CheckConnectionMailbox>(2);
    queue.assert_pushed_where::<CheckConnectionMailbox>(|job| job.mailer_connection.id == gmail.id);
    queue.assert_pushed_where::<CheckConnectionMailbox>(|job| job.mailer_connection.id == outlook.id);

    Ok(())
}

#[laravel::test]
async fn the_command_dispatches_nothing_when_no_connection_is_eligible(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let team = app::models::Team::factory().create().await?;

    support::mail::connection(&team, MailerType::Smtp, support::mail::smtp_settings()).await?;

    app.command("campaigns:check-mailboxes")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 0 mailbox check(s).");

    queue.assert_nothing_pushed();

    Ok(())
}
