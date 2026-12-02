use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::model::create;
use laravel::prelude::*;

use crate::actions::tracking::record_email_open;
use crate::models::{CampaignEmail, LinkClick, TrackedLink};
use crate::support::tracking_user_agent;

/// A 1x1 transparent GIF, base64 encoded.
const TRANSPARENT_GIF: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

/// Record an email open and return a 1x1 transparent GIF.
///
/// Repeats are tolerated and recorded as additional open events. Proxy fetches are ignored, but
/// the pixel is still served so the mail client has nothing to report.
pub async fn open(mut campaign_email: CampaignEmail, request: Request) -> laravel::Result<Response> {
    record_email_open(&mut campaign_email, request.header("user-agent"), true).await?;

    let gif = STANDARD.decode(TRANSPARENT_GIF).expect("the pixel is valid base64");

    Ok(gif
        .with_headers([
            ("content-type", "image/gif"),
            ("cache-control", "no-store, no-cache, must-revalidate, max-age=0"),
            ("pragma", "no-cache"),
        ])
        .into_response())
}

/// Record a link click and redirect to the original destination.
pub async fn click(tracked_link: TrackedLink, request: Request) -> laravel::Result<Redirect> {
    let mut campaign_email = CampaignEmail::find_or_fail(tracked_link.campaign_email_id).await?;
    let user_agent = request.header("user-agent");

    create!(LinkClick {
        tracked_link_id: tracked_link.id,
        campaign_email_id: tracked_link.campaign_email_id,
        recipient_id: campaign_email.recipient_id,
        clicked_at: laravel::now().timestamp(),
        user_agent: tracking_user_agent::normalize(user_agent),
    })
    .await?;

    // A click can indicate an open even when the client blocked the pixel (link scanners follow
    // URLs too), so infer a single open from it.
    record_email_open(&mut campaign_email, user_agent, false).await?;

    Ok(Redirect::to(tracked_link.url))
}
