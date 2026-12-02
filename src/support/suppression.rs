//! Decides which contacts and addresses a team must never email. The team's `unsubscribes` table is the
//! suppression list: exact addresses and whole domains written as `@example.com`, stored lowercased. A
//! contact is also suppressed when it's flagged do-not-contact or has a bounced or unsubscribed status...
use std::collections::HashSet;

use laravel::db::{self, col};
use laravel::model::create;

use crate::models::{Contact, ContactIdentity, ContactIdentityType, ContactStatus, Unsubscribe};

/// Addresses looked up per query, keeping bindings under driver limits.
const LOOKUP_CHUNK: usize = 500;

const SUPPRESSED_STATUSES: [ContactStatus; 3] = [
    ContactStatus::Bounced,
    ContactStatus::Unsubscribed,
    ContactStatus::DoNotContact,
];

/// Adds an address to the team's list, leaving an address that's already on it as it was.
pub async fn add(
    team_id: i64,
    email: &str,
    reason: &str,
    campaign_id: Option<i64>,
    recipient_id: Option<i64>,
) -> laravel::Result<()> {
    let email = ContactIdentityType::Email.normalize(email);

    if email.is_empty() {
        return Ok(());
    }

    Unsubscribe::first_or_create(
        Unsubscribe::team_id.eq(team_id) & Unsubscribe::email.eq(&email),
        create!(Unsubscribe {
            campaign_id,
            recipient_id,
            reason: Some(reason.to_owned()),
            ..
        }),
    )
    .await?;

    Ok(())
}

fn is_blocked(contact: &Contact) -> bool {
    contact.do_not_contact_at.is_some() || SUPPRESSED_STATUSES.contains(&contact.status)
}

/// Whether the contact must not be emailed at `email`: it's blocked itself, or any of its email
/// addresses is listed.
pub async fn is_suppressed(contact: &Contact, email: &str) -> laravel::Result<bool> {
    if is_blocked(contact) {
        return Ok(true);
    }

    let mut emails: Vec<String> = ContactIdentity::query()
        .filter(
            ContactIdentity::contact_id.eq(contact.id) & ContactIdentity::identity_type.eq(ContactIdentityType::Email),
        )
        .pluck(ContactIdentity::normalized_value)
        .await?;

    emails.push(email.to_owned());

    Ok(!listed_emails(contact.team_id, &emails).await?.is_empty())
}

/// The given contacts that must not be emailed.
pub async fn suppressed_contact_ids(team_id: i64, contact_ids: &[i64]) -> laravel::Result<Vec<i64>> {
    if contact_ids.is_empty() {
        return Ok(Vec::new());
    }

    let blocked: Vec<i64> = Contact::query()
        .filter(
            Contact::id.is_in(contact_ids.to_vec())
                & (Contact::do_not_contact_at.is_not_null() | Contact::status.is_in(SUPPRESSED_STATUSES)),
        )
        .pluck(Contact::id)
        .await?;

    let rest: Vec<i64> = contact_ids.iter().copied().filter(|id| !blocked.contains(id)).collect();
    let identities = ContactIdentity::query()
        .filter(ContactIdentity::contact_id.is_in(rest) & ContactIdentity::identity_type.eq(ContactIdentityType::Email))
        .get()
        .await?;

    let emails: Vec<String> = identities
        .iter()
        .map(|identity| identity.normalized_value.clone())
        .collect();
    let listed: HashSet<String> = listed_emails(team_id, &emails).await?.into_iter().collect();

    let mut suppressed = blocked;

    for identity in &identities {
        let email = ContactIdentityType::Email.normalize(&identity.normalized_value);

        if listed.contains(&email) && !suppressed.contains(&identity.contact_id) {
            suppressed.push(identity.contact_id);
        }
    }

    Ok(suppressed)
}

/// The lowercased addresses the team's list suppresses, directly or through their domain.
pub async fn listed_emails(team_id: i64, emails: &[String]) -> laravel::Result<Vec<String>> {
    let mut normalized: Vec<String> = Vec::new();

    for email in emails {
        let email = ContactIdentityType::Email.normalize(email);

        if !email.is_empty() && !normalized.contains(&email) {
            normalized.push(email);
        }
    }

    if normalized.is_empty() {
        return Ok(Vec::new());
    }

    let mut candidates = normalized.clone();

    for email in &normalized {
        if let Some(domain) = domain_entry(email)
            && !candidates.contains(&domain)
        {
            candidates.push(domain);
        }
    }

    let mut entries: HashSet<String> = HashSet::new();

    for chunk in candidates.chunks(LOOKUP_CHUNK) {
        let found: Vec<String> = db::table("unsubscribes")
            .filter(col("team_id").eq(team_id) & col("email").is_in(chunk.to_vec()))
            .pluck("email")
            .await?;

        entries.extend(found);
    }

    if entries.is_empty() {
        return Ok(Vec::new());
    }

    Ok(normalized
        .into_iter()
        .filter(|email| entries.contains(email) || domain_entry(email).is_some_and(|domain| entries.contains(&domain)))
        .collect())
}

/// The `@domain` entry covering the address, when it has a domain.
fn domain_entry(email: &str) -> Option<String> {
    let (_, domain) = email.rsplit_once('@')?;

    (!domain.is_empty()).then(|| format!("@{domain}"))
}
