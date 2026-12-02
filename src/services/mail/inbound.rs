use std::sync::LazyLock;

use async_trait::async_trait;
use fancy_regex::Regex;
use laravel::container::singleton;
use laravel::db::{self, Condition};
use laravel::model::update;

use super::{InboundMessage, SendFailureClassifier};
use crate::models::{
    Campaign, CampaignEmail, Contact, ContactIdentity, ContactIdentityType, ContactStatus, EmailStatus,
    MailerConnection, Recipient, RecipientStatus,
};
use crate::support::suppression;

/// What happens to a message read from a connection's mailbox.
#[async_trait]
pub trait InboundProcessor: Send + Sync {
    async fn handle(&self, connection: &MailerConnection, message: &InboundMessage) -> laravel::Result<()>;
}

/// Records replies and bounces on the campaign emails the connection sent.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessInboundMessage;

#[singleton(as = dyn InboundProcessor)]
async fn inbound_processor() -> laravel::Result<ProcessInboundMessage> {
    Ok(ProcessInboundMessage)
}

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("valid inbound pattern")
}

/// The subject of a reply or forward, which is never a bounce report.
static REPLY_SUBJECT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^\s*(re|fwd?|aw|sv)\s*:"));

static BOUNCE_SUBJECT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)undeliver|delivery status|returned to sender|failure notice|delivery has failed"));

/// A report that the delivery is only delayed.
static DELAYED_REPORT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?im)^\s*(?:Status:\s*4\.[0-9]{1,3}\.[0-9]{1,3}\b|Action:\s*delayed\b)"));

/// A permanent failure status, leaving out the 5.7.x policy refusals and 5.2.2 (a full mailbox).
const FAILURE_CODE: &str = r"5\.(?!7\.|2\.2(?![0-9]))[0-9]{1,3}\.[0-9]{1,3}(?![0-9]|\.[0-9])";

/// A bare SMTP reply line, other than 552 (a full mailbox).
const BARE_REPLY: &str = r"^\s*(?:(?:Diagnostic-Code:\s*)?smtp;\s*)?(?!552)55[0-9][ -](?![0-9])";

static FAILURE_LINES: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"(?im)^\s*Status:\s*{FAILURE_CODE}.*$|\b55[0-9][ -]{FAILURE_CODE}.*$|{BARE_REPLY}.*$"
    ))
});

static ENHANCED_CODE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?<![0-9.]){FAILURE_CODE}")));

/// Wording that says the sender, not the address, was refused.
static POLICY_WORDING: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\bspam\w*|\b(?:block|black|deny|ban)\s?-?list(?:ed)?\b|\bspf\b(?!\.[a-z])|\bdmarc\b(?!\.[a-z])|\b(?:dnsbl|rbl)\b|\bblocked using\b",
    )
});

/// Where a report stops describing the failure and starts quoting the original message.
static ORIGINAL_MESSAGE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?im)^\s*(?:-{2,}.*\b(?:original|copy of the|undelivered|returned)\b.*message|Original message headers:|Content-Type:\s*(?:message/rfc822|text/rfc822-headers))",
    )
});

static QUOTED_MESSAGE_ID: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?im)^\s*Message-ID:\s*(\S+)"));

static EMAIL_ADDRESS: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?i)[A-Z0-9._%+\-]+@[A-Z0-9.\-]+\.[A-Z]{2,}").expect("valid address pattern"));

#[async_trait]
impl InboundProcessor for ProcessInboundMessage {
    async fn handle(&self, connection: &MailerConnection, message: &InboundMessage) -> laravel::Result<()> {
        if is_own_message(connection, message) {
            return Ok(());
        }

        db::transaction(async |_| -> laravel::Result<()> {
            // Bounce reports usually carry In-Reply-To/References pointing at the original email, so
            // they must be checked before replies or they would be recorded as one.
            if looks_like_bounce(message) && mark_bounced(connection, message).await? {
                return Ok(());
            }

            if let Some(reply) = find_reply(connection, message).await? {
                mark_replied(reply).await?;
            }

            Ok(())
        })
        .await
    }
}

fn is_own_message(connection: &MailerConnection, message: &InboundMessage) -> bool {
    let from = message.from_email.as_deref().unwrap_or_default().trim().to_lowercase();

    if from.is_empty() {
        return false;
    }

    ["from_email", "email"]
        .into_iter()
        .any(|key| from == connection.setting(key).unwrap_or_default().trim().to_lowercase())
}

async fn find_reply(connection: &MailerConnection, message: &InboundMessage) -> laravel::Result<Option<CampaignEmail>> {
    let mut ids = message.references.clone();

    if let Some(in_reply_to) = message.in_reply_to.as_deref().filter(|id| !id.is_empty()) {
        ids.push(in_reply_to.to_owned());
    }

    let message_ids = message_id_variants(&ids);

    if message_ids.is_empty() {
        return Ok(None);
    }

    CampaignEmail::query()
        .filter(CampaignEmail::mailer_connection_id.eq(connection.id) & CampaignEmail::message_id.is_in(&message_ids))
        .order_by(CampaignEmail::id)
        .first()
        .await
}

async fn mark_replied(mut email: CampaignEmail) -> laravel::Result<()> {
    if email.status == EmailStatus::Replied {
        return Ok(());
    }

    let now = laravel::now().timestamp();

    update!(email {
        status: EmailStatus::Replied,
        replied_at: Some(now),
    })
    .await?;

    let mut recipient = Recipient::find_or_fail(email.recipient_id).await?;

    update!(recipient {
        status: RecipientStatus::Replied,
        last_responded_at: Some(now),
    })
    .await?;

    let mut contact = Contact::find_or_fail(recipient.contact_id).await?;

    update!(contact {
        status: ContactStatus::Replied,
        last_responded_at: Some(now),
    })
    .await?;

    Ok(())
}

fn looks_like_bounce(message: &InboundMessage) -> bool {
    let from = message.from_email.as_deref().unwrap_or_default().to_lowercase();

    if from.contains("mailer-daemon") || from.contains("postmaster") {
        return true;
    }

    // A person replying to a step whose subject contains these words would otherwise be bounced,
    // since bounces are checked before replies.
    if REPLY_SUBJECT.is_match(&message.subject).unwrap_or(false) {
        return false;
    }

    BOUNCE_SUBJECT.is_match(&message.subject).unwrap_or(false)
}

async fn mark_bounced(connection: &MailerConnection, message: &InboundMessage) -> laravel::Result<bool> {
    let Some(mut email) = find_bounced_email(connection, message).await? else {
        return Ok(false);
    };

    update!(email {
        status: EmailStatus::Bounced
    })
    .await?;

    let mut recipient = Recipient::find_or_fail(email.recipient_id).await?;

    update!(recipient {
        status: RecipientStatus::Bounced
    })
    .await?;

    if !is_permanent_failure(message) {
        return Ok(true);
    }

    let mut contact = Contact::find_or_fail(recipient.contact_id).await?;

    update!(contact {
        status: ContactStatus::Bounced
    })
    .await?;

    let campaign = Campaign::find_or_fail(email.campaign_id).await?;

    suppression::add(
        campaign.team_id,
        &contact.email().await?.unwrap_or_default(),
        "bounce",
        Some(email.campaign_id),
        Some(recipient.id),
    )
    .await?;

    Ok(true)
}

/// Whether the report says the address is gone, rather than that delivery is delayed or the sender
/// was refused.
fn is_permanent_failure(message: &InboundMessage) -> bool {
    let report = report_text(message);

    if DELAYED_REPORT.is_match(report).unwrap_or(false) {
        return false;
    }

    let replies: Vec<&str> = FAILURE_LINES
        .find_iter(report)
        .filter_map(Result::ok)
        .map(|found| found.as_str())
        .collect();

    if replies.is_empty() {
        return false;
    }

    if replies
        .iter()
        .any(|reply| ENHANCED_CODE.is_match(reply).unwrap_or(false))
    {
        return true;
    }

    !replies.iter().any(|reply| {
        SendFailureClassifier.is_smtp_policy_rejection(reply) || POLICY_WORDING.is_match(reply).unwrap_or(false)
    })
}

/// The part of the message that reports the failure, before it quotes the original.
fn report_text(message: &InboundMessage) -> &str {
    let text = message.text.as_deref().unwrap_or_default();

    match ORIGINAL_MESSAGE.find(text) {
        Ok(Some(found)) => &text[..found.start()],
        _ => text,
    }
}

async fn find_bounced_email(
    connection: &MailerConnection,
    message: &InboundMessage,
) -> laravel::Result<Option<CampaignEmail>> {
    let message_ids = referenced_message_ids(message);

    if !message_ids.is_empty()
        && let Some(email) = first_sent(connection, CampaignEmail::message_id.is_in(&message_ids)).await?
    {
        return Ok(Some(email));
    }

    let Some(failed) = extract_failed_address(connection, message) else {
        return Ok(None);
    };

    let contacts = ContactIdentity::query()
        .filter(
            ContactIdentity::identity_type.eq(ContactIdentityType::Email)
                & ContactIdentity::normalized_value.eq(&failed),
        )
        .select_column(ContactIdentity::contact_id);

    let recipients = Recipient::query()
        .filter(Recipient::contact_id.is_in(contacts))
        .select_column(Recipient::id);

    first_sent(connection, CampaignEmail::recipient_id.is_in(recipients)).await
}

/// The latest email the connection sent that also matches the condition.
async fn first_sent(connection: &MailerConnection, matching: Condition) -> laravel::Result<Option<CampaignEmail>> {
    CampaignEmail::query()
        .filter(
            CampaignEmail::mailer_connection_id.eq(connection.id)
                & CampaignEmail::dispatched_at.is_not_null()
                & matching,
        )
        .order_by(CampaignEmail::dispatched_at.desc())
        .order_by(CampaignEmail::id.desc())
        .first()
        .await
}

fn referenced_message_ids(message: &InboundMessage) -> Vec<String> {
    let mut ids = message.references.clone();

    if let Some(in_reply_to) = message.in_reply_to.as_deref().filter(|id| !id.is_empty()) {
        ids.push(in_reply_to.to_owned());
    }

    let text = message.text.as_deref().unwrap_or_default();

    ids.extend(
        QUOTED_MESSAGE_ID
            .captures_iter(text)
            .filter_map(Result::ok)
            .filter_map(|captures| captures.get(1).map(|id| id.as_str().to_owned())),
    );

    message_id_variants(&ids)
}

/// Each id with and without its angle brackets, since SMTP sends store it bracketed while mailbox
/// readers may strip the brackets from the threading headers.
fn message_id_variants(ids: &[String]) -> Vec<String> {
    let mut variants: Vec<String> = Vec::new();

    for id in ids {
        let bare = id.trim_matches(|character| matches!(character, '<' | '>' | ' '));

        if bare.is_empty() {
            continue;
        }

        for variant in [bare.to_owned(), format!("<{bare}>")] {
            if !variants.contains(&variant) {
                variants.push(variant);
            }
        }
    }

    variants
}

/// The first address in the report that is not the connection's own.
fn extract_failed_address(connection: &MailerConnection, message: &InboundMessage) -> Option<String> {
    let own = connection.setting("from_email").unwrap_or_default().to_lowercase();

    EMAIL_ADDRESS
        .find_iter(message.text.as_deref().unwrap_or_default())
        .map(|found| found.as_str().to_lowercase())
        .find(|candidate| *candidate != own)
}
