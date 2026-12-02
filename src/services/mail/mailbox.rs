use laravel::cache;
use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};

use super::{InboundMessage, InboundProcessor, MailboxReader};
use crate::models::MailerConnection;

/// The most messages one mailbox check reads.
pub const MESSAGES_PER_RUN: usize = 100;

/// How long a drain keeps the ids it has already handled, in seconds.
const BOUNDARY_TTL_SECONDS: i64 = 86_400;

/// Read one batch of a connection's mailbox and hand each message to the processor.
///
/// The connection's cursor, `last_checked_at`, only moves when the whole window up to it has been
/// processed. A batch that stopped at the limit resumes from the second of its newest message. When
/// a single second holds more than a run's worth of mail, the ids already handled are kept in the
/// cache and the second is drained over several runs.
pub async fn check_mailbox(
    connection: &MailerConnection,
    reader: &dyn MailboxReader,
    processor: &dyn InboundProcessor,
) -> laravel::Result<()> {
    let started_at = start_of_second(laravel::now().timestamp());
    let since = connection
        .last_checked_at
        .or(connection.created_at)
        .map(start_of_second);

    if let Some(since) = since
        && cache::has(&boundary_key(connection, since)).await?
    {
        return drain_boundary(connection, reader, processor, since).await;
    }

    let batch = reader.fetch(connection, since, MESSAGES_PER_RUN, None, &[]).await?;

    process(connection, processor, &batch.messages).await?;

    if !batch.has_more {
        return advance(connection, started_at).await;
    }

    let Some(latest) = latest_second(&batch.messages) else {
        return Ok(());
    };

    match since {
        Some(since) if latest <= since => checkpoint_boundary(connection, since, &batch.messages, Vec::new()).await,
        _ => advance(connection, latest).await,
    }
}

async fn drain_boundary(
    connection: &MailerConnection,
    reader: &dyn MailboxReader,
    processor: &dyn InboundProcessor,
    since: Timestamp,
) -> laravel::Result<()> {
    let key = boundary_key(connection, since);
    let seen: Vec<String> = cache::get(&key).await?.unwrap_or_default();
    let next_second = plus_second(since);

    let batch = reader
        .fetch(connection, Some(since), MESSAGES_PER_RUN, Some(next_second), &seen)
        .await?;

    process(connection, processor, &batch.messages).await?;

    if batch.has_more {
        return checkpoint_boundary(connection, since, &batch.messages, seen).await;
    }

    cache::forget(&key).await?;

    advance(connection, next_second).await
}

async fn checkpoint_boundary(
    connection: &MailerConnection,
    since: Timestamp,
    messages: &[InboundMessage],
    mut seen: Vec<String>,
) -> laravel::Result<()> {
    for message in messages {
        let id = message.resume_id().to_owned();

        if !seen.contains(&id) {
            seen.push(id);
        }
    }

    cache::put(&boundary_key(connection, since), seen, BOUNDARY_TTL_SECONDS.seconds()).await?;

    Ok(())
}

fn boundary_key(connection: &MailerConnection, since: Timestamp) -> String {
    format!("mailbox-boundary:{}:{}", connection.id, since.as_second())
}

async fn process(
    connection: &MailerConnection,
    processor: &dyn InboundProcessor,
    messages: &[InboundMessage],
) -> laravel::Result<()> {
    for message in messages {
        processor.handle(connection, message).await?;
    }

    Ok(())
}

fn latest_second(messages: &[InboundMessage]) -> Option<Timestamp> {
    messages
        .iter()
        .filter_map(|message| message.received_at)
        .max()
        .map(start_of_second)
}

async fn advance(connection: &MailerConnection, cursor: Timestamp) -> laravel::Result<()> {
    let mut connection = connection.clone();

    update!(connection {
        last_checked_at: Some(cursor)
    })
    .await?;

    Ok(())
}

fn start_of_second(timestamp: Timestamp) -> Timestamp {
    Timestamp::from_second(timestamp.as_second()).unwrap_or(timestamp)
}

fn plus_second(timestamp: Timestamp) -> Timestamp {
    Timestamp::from_second(timestamp.as_second() + 1).unwrap_or(timestamp)
}
