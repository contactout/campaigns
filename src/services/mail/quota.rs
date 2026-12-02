//! A connection's sending limits: a daily cap counted in UTC windows, and a minimum spacing between
//! sends. Every worker sending through a connection shares the counter, so a send is only made once
//! a slot is reserved in the database, never on the strength of a copy read earlier.

use laravel::db::{self, col};
use laravel::time::civil::Time;
use laravel::time::{Timestamp, ToSpan};

use crate::models::MailerConnection;

/// Start a new sending window once the previous one has ended.
///
/// Only the first worker past the rollover resets the counter. Saving this copy would overwrite
/// sends other workers have already counted in the new window with 0.
pub async fn refresh_sending_window(connection: &mut MailerConnection) -> laravel::Result<()> {
    if connection.sending_limit.is_none() {
        return Ok(());
    }

    let now = laravel::now().timestamp();

    if connection.sending_limit_refreshed_at.is_some_and(|at| at > now) {
        return Ok(());
    }

    MailerConnection::query()
        .filter(
            MailerConnection::id.eq(connection.id)
                & (MailerConnection::sending_limit_refreshed_at.is_null()
                    | MailerConnection::sending_limit_refreshed_at.le(now)),
        )
        .update_values(db::values! {
            sent_count: 0,
            sending_limit_refreshed_at: next_utc_midnight(),
        })
        .await?;

    *connection = MailerConnection::find_or_fail(connection.id).await?;

    Ok(())
}

/// The start of tomorrow in UTC, when a capped connection's counter starts again.
pub fn next_utc_midnight() -> Timestamp {
    let now = laravel::now().timestamp();

    now.in_tz("UTC")
        .ok()
        .and_then(|today| today.date().checked_add(1.day()).ok())
        .and_then(|tomorrow| tomorrow.to_datetime(Time::midnight()).in_tz("UTC").ok())
        .map_or_else(|| now, |tomorrow| tomorrow.timestamp())
}

pub fn is_rate_limited(connection: &MailerConnection) -> bool {
    connection
        .sending_limit
        .is_some_and(|limit| connection.sent_count >= limit)
}

/// Reserve one send in the connection's current window, starting the next window if this one ended.
pub async fn reserve_send(connection: &mut MailerConnection) -> laravel::Result<bool> {
    if increment_sent_count(connection).await? {
        return Ok(true);
    }

    // The window may have rolled over since this copy was loaded, so start or re-read the current
    // one and try once more in it.
    refresh_sending_window(connection).await?;

    increment_sent_count(connection).await
}

async fn increment_sent_count(connection: &MailerConnection) -> laravel::Result<bool> {
    let window = match connection.sending_limit_refreshed_at {
        Some(at) => MailerConnection::sending_limit_refreshed_at.eq(at),
        None => MailerConnection::sending_limit_refreshed_at.is_null(),
    };

    let rows = MailerConnection::query()
        .filter(
            MailerConnection::id.eq(connection.id)
                & (MailerConnection::sending_limit.is_null()
                    | (col("sent_count").lt(col("sending_limit"))
                        & window
                        & MailerConnection::sending_limit_refreshed_at.gt(laravel::now().timestamp()))),
        )
        .increment(MailerConnection::sent_count, 1)
        .await?;

    Ok(rows == 1)
}

/// Give a reserved send back to the window it was counted in.
pub async fn release_send(connection: &MailerConnection, window: Option<Timestamp>) -> laravel::Result<()> {
    let window = match window {
        Some(at) => MailerConnection::sending_limit_refreshed_at.eq(at),
        None => MailerConnection::sending_limit_refreshed_at.is_null(),
    };

    MailerConnection::query()
        .filter(MailerConnection::id.eq(connection.id) & window & MailerConnection::sent_count.gt(0))
        .decrement(MailerConnection::sent_count, 1)
        .await?;

    Ok(())
}

/// When the connection may send again, if its minimum spacing between sends has not yet passed.
pub fn spaced_until(connection: &MailerConnection) -> Option<Timestamp> {
    let seconds = connection.min_seconds_between_sends?;
    let next = connection.last_sent_at?.checked_add(seconds.seconds()).ok()?;

    (next > laravel::now().timestamp()).then_some(next)
}
