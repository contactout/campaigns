use laravel::console::{Console, command};

use crate::jobs::CheckConnectionMailbox;
use crate::models::{MailerConnection, MailerConnectionStatus, MailerType};

/// Dispatch mailbox checks for active mailer connections
#[command("campaigns:check-mailboxes")]
pub async fn check_campaign_mailboxes(console: &mut Console) -> laravel::Result<()> {
    let connections = MailerConnection::query()
        .filter(MailerConnection::status.eq(MailerConnectionStatus::Active))
        .get()
        .await?;

    let mut dispatched = 0;

    for connection in connections.into_iter().filter(is_eligible) {
        CheckConnectionMailbox {
            mailer_connection: connection,
        }
        .dispatch()
        .await?;

        dispatched += 1;
    }

    console.info(format!("Dispatched {dispatched} mailbox check(s)."));

    Ok(())
}

/// Gmail and Outlook are read through their APIs, anything else through the connection's IMAP host.
fn is_eligible(connection: &MailerConnection) -> bool {
    matches!(connection.mailer_type, MailerType::Gmail | MailerType::Outlook)
        || !connection.setting("imap_host").unwrap_or_default().trim().is_empty()
}
