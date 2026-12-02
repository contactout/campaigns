use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;

use crate::models::{Campaign, Contact, ContactStatus, Recipient, RecipientStatus};
use crate::support::suppression;

/// The form field mail providers send for an RFC 8058 one-click unsubscribe.
#[laravel::input]
pub struct UnsubscribeInput {
    #[serde(rename = "List-Unsubscribe", default)]
    list_unsubscribe: Option<String>,
}

/// Show the unsubscribe confirmation page for the recipient.
pub async fn show(recipient: Recipient) -> laravel::Result<Page> {
    let contact = Contact::find_or_fail(recipient.contact_id).await?;

    Ok(inertia::render(
        "unsubscribe",
        props! {
            email => contact.email().await?,
            action => url::signed_route(store, &recipient)?,
        },
    ))
}

/// The page shown once the recipient has unsubscribed.
pub async fn done() -> Page {
    inertia::render("unsubscribed", ())
}

/// Record the unsubscribe and stop contacting the recipient.
pub async fn store(mut recipient: Recipient, request: Request) -> laravel::Result<Response> {
    let campaign = Campaign::find_or_fail(recipient.campaign_id).await?;
    let mut contact = Contact::find_or_fail(recipient.contact_id).await?;

    suppression::add(
        campaign.team_id,
        &contact.email().await?.unwrap_or_default(),
        "recipient",
        Some(recipient.campaign_id),
        Some(recipient.id),
    )
    .await?;

    update!(recipient {
        status: RecipientStatus::Unsubscribed
    })
    .await?;

    update!(contact {
        status: ContactStatus::Unsubscribed,
        do_not_contact_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let input: UnsubscribeInput = request.parse()?;

    if input.list_unsubscribe.as_deref() == Some("One-Click") {
        return Ok("".into_response());
    }

    Ok(redirect!(done).into_response())
}
