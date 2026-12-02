use std::collections::HashSet;

use laravel::model::row;

use crate::models::{Contact, ContactIdentity, ContactIdentityType, ContactStatus, Unsubscribe};

/// Contact statuses that rule out any further email.
const SUPPRESSED_STATUSES: [ContactStatus; 3] = [
    ContactStatus::Bounced,
    ContactStatus::Unsubscribed,
    ContactStatus::DoNotContact,
];

/// Addresses looked up per query, keeping bindings under driver limits.
const LOOKUP_CHUNK: usize = 500;

/// Decides which contacts and addresses a team must never email.
///
/// The team's `unsubscribes` table is the suppression list. It holds exact addresses and whole
/// domains written as `@example.com`, stored lowercased and so matched case-insensitively. A contact
/// is also suppressed when it is flagged do-not-contact or carries a bounced or unsubscribed
/// status, so a contact that bounced in one campaign is never emailed from another.
pub struct SuppressionList;

impl SuppressionList {
    /// Add an address to the team's suppression list.
    ///
    /// An address already on the list keeps its original entry.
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

        Unsubscribe::upsert(
            row!([Unsubscribe {
                team_id,
                campaign_id,
                recipient_id,
                email,
                reason: Some(reason.to_owned()),
            }]),
            (Unsubscribe::team_id, Unsubscribe::email),
            [Unsubscribe::updated_at],
        )
        .await?;

        Ok(())
    }

    /// Whether the contact must not be emailed at the given address.
    ///
    /// As at enrollment, the contact is suppressed when any of its email addresses is listed, not
    /// only the one being sent to.
    pub async fn is_suppressed(contact: &Contact, email: &str) -> laravel::Result<bool> {
        if Self::is_blocked(contact) {
            return Ok(true);
        }

        let mut emails = vec![email.to_owned()];

        emails.extend(
            ContactIdentity::query()
                .filter(
                    ContactIdentity::contact_id.eq(contact.id)
                        & ContactIdentity::identity_type.eq(ContactIdentityType::Email),
                )
                .pluck(ContactIdentity::normalized_value)
                .await?,
        );

        Ok(!Self::listed_emails(contact.team_id, &emails).await?.is_empty())
    }

    /// Filter the given contacts down to the ones that must not be emailed.
    ///
    /// A contact is suppressed when any of its email addresses is listed.
    pub async fn suppressed_contact_ids(team_id: i64, contact_ids: &[i64]) -> laravel::Result<Vec<i64>> {
        if contact_ids.is_empty() {
            return Ok(Vec::new());
        }

        let blocked: Vec<i64> = Contact::query()
            .filter(
                Contact::id.is_in(contact_ids.iter().copied())
                    & (Contact::do_not_contact_at.is_not_null() | Contact::status.is_in(SUPPRESSED_STATUSES)),
            )
            .pluck(Contact::id)
            .await?;

        let remaining: Vec<i64> = contact_ids.iter().copied().filter(|id| !blocked.contains(id)).collect();

        let identities = ContactIdentity::query()
            .filter(
                ContactIdentity::contact_id.is_in(remaining)
                    & ContactIdentity::identity_type.eq(ContactIdentityType::Email),
            )
            .get()
            .await?;

        let values: Vec<String> = identities.iter().map(|identity| identity.normalized_value.clone()).collect();
        let listed: HashSet<String> = Self::listed_emails(team_id, &values).await?.into_iter().collect();

        let mut suppressed = blocked;

        for identity in &identities {
            if listed.contains(&ContactIdentityType::Email.normalize(&identity.normalized_value))
                && !suppressed.contains(&identity.contact_id)
            {
                suppressed.push(identity.contact_id);
            }
        }

        Ok(suppressed)
    }

    /// The lowercased addresses that the team's list suppresses, either directly or through their
    /// domain.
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
            entries.extend(
                Unsubscribe::query()
                    .filter(Unsubscribe::for_team(team_id) & Unsubscribe::email.is_in(chunk.iter().cloned()))
                    .pluck(Unsubscribe::email)
                    .await?,
            );
        }

        if entries.is_empty() {
            return Ok(Vec::new());
        }

        Ok(normalized
            .into_iter()
            .filter(|email| entries.contains(email) || domain_entry(email).is_some_and(|domain| entries.contains(&domain)))
            .collect())
    }

    /// Whether the contact itself rules out any further email.
    fn is_blocked(contact: &Contact) -> bool {
        contact.do_not_contact_at.is_some() || SUPPRESSED_STATUSES.contains(&contact.status)
    }
}

/// The `@domain` list entry covering the address, if it has a domain.
fn domain_entry(email: &str) -> Option<String> {
    let at = email.rfind('@')?;
    let domain = &email[at..];

    (domain != "@").then(|| domain.to_owned())
}
