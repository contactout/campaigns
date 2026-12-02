use laravel::model::{create, update};

use crate::models::{CampaignEmail, EmailOpen, EmailStatus};
use crate::support::tracking_user_agent;

/// User agents that fetch the pixel on behalf of a mailbox provider, matched as case-insensitive
/// substrings.
const PROXY_USER_AGENT_SIGNATURES: [&str; 4] = [
    "googleimageproxy",
    "yahoomailproxy",
    "superhumanproxy",
    "headlesschrome",
];

/// Several proxies send a bare "Mozilla/5.0" instead of a full user agent.
const BARE_USER_AGENT: &str = "Mozilla/5.0";

/// The statuses an email must have reached before an open counts.
const OPENABLE_STATUSES: [EmailStatus; 4] = [
    EmailStatus::Sent,
    EmailStatus::Delivered,
    EmailStatus::Opened,
    EmailStatus::Replied,
];

/// Record an open for the email unless the request looks like a proxy fetch.
///
/// Mail clients and their image proxies fetch the pixel whether or not a human reads the message,
/// so the proxy check is a heuristic on the user agent. With `multiple` every open is recorded,
/// otherwise only the first.
pub async fn record_email_open(
    email: &mut CampaignEmail,
    user_agent: Option<&str>,
    multiple: bool,
) -> laravel::Result<()> {
    if is_proxy_fetch(user_agent) || !OPENABLE_STATUSES.contains(&email.status) {
        return Ok(());
    }

    let opened_at = laravel::now().timestamp();
    let user_agent = tracking_user_agent::normalize(user_agent);

    if multiple {
        create!(EmailOpen {
            campaign_email_id: email.id,
            recipient_id: email.recipient_id,
            opened_at,
            user_agent,
        })
        .await?;
    } else {
        EmailOpen::first_or_create(
            EmailOpen::campaign_email_id.eq(email.id) & EmailOpen::recipient_id.eq(email.recipient_id),
            create!(EmailOpen {
                opened_at,
                user_agent,
                ..
            }),
        )
        .await?;
    }

    if email.opened_at.is_none() {
        update!(email {
            opened_at: Some(opened_at)
        })
        .await?;
    }

    Ok(())
}

fn is_proxy_fetch(user_agent: Option<&str>) -> bool {
    let user_agent = user_agent
        .unwrap_or_default()
        .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);

    if user_agent.is_empty() {
        return false;
    }

    if user_agent == BARE_USER_AGENT {
        return true;
    }

    let lowered = user_agent.to_ascii_lowercase();

    PROXY_USER_AGENT_SIGNATURES
        .iter()
        .any(|signature| lowered.contains(signature))
}
