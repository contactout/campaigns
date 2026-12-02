use std::sync::LazyLock;

use fancy_regex::Regex;
use laravel::model::create;
use laravel::url;

use super::html;
use crate::http::handlers::{tracking, unsubscribe};
use crate::models::{CampaignEmail, CampaignSettings, TrackedLink};

/// Absolute http(s) anchors, with the quote that opens the href repeated to close it.
static ANCHOR_HREF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)(<a\b[^>]*?\bhref=)(["'])(https?://[^"']*)\2"#).expect("valid anchor pattern"));

/// Prepare rendered campaign HTML for delivery.
///
/// Every absolute http(s) anchor is rewritten to a tracked redirect URL backed by a `TrackedLink`
/// row, an unsubscribe link is added, and a 1x1 open-tracking pixel goes before the closing body
/// tag (or at the end of the document when there is none). Link rewriting and the pixel are each
/// skipped when the campaign has turned that kind of tracking off.
pub async fn build_body(email: &CampaignEmail, settings: &CampaignSettings, html: &str) -> laravel::Result<String> {
    let mut html = if settings.link_tracking {
        rewrite_links(email, html).await?
    } else {
        html.to_owned()
    };

    // Appended after link rewriting, so the unsubscribe link is not wrapped in click tracking.
    html = append_unsubscribe(email, &html)?;

    if settings.open_tracking {
        html = append_pixel(email, &html)?;
    }

    Ok(html)
}

/// Rewrite every absolute http(s) anchor href to a tracked redirect URL.
///
/// The captured href is attribute text, so entities such as `&amp;` are decoded to get the real
/// URL the recipient is redirected to.
async fn rewrite_links(email: &CampaignEmail, html: &str) -> laravel::Result<String> {
    let mut rewritten = String::with_capacity(html.len());
    let mut last = 0;

    for captures in ANCHOR_HREF.captures_iter(html) {
        let captures = captures?;
        let whole = captures.get(0).expect("the whole match exists");
        let href = html::decode(&captures[3]);
        let tracked = tracked_url(email, &href).await?;

        rewritten.push_str(&html[last..whole.start()]);
        rewritten.push_str(&captures[1]);
        rewritten.push_str(&captures[2]);
        rewritten.push_str(&tracked);
        rewritten.push_str(&captures[2]);

        last = whole.end();
    }

    rewritten.push_str(&html[last..]);

    Ok(rewritten)
}

/// Resolve, or create, the tracked link for the email and URL.
async fn tracked_url(email: &CampaignEmail, destination: &str) -> laravel::Result<String> {
    let existing = TrackedLink::query()
        .filter(TrackedLink::campaign_email_id.eq(email.id) & TrackedLink::url.eq(destination))
        .first()
        .await?;

    let link = match existing {
        Some(link) => link,
        None => {
            create!(TrackedLink {
                campaign_email_id: email.id,
                url: destination,
                hash: unique_hash().await?,
            })
            .await?
        }
    };

    url::route(tracking::click, &link)
}

/// Generate a hash that is not yet used by another tracked link.
async fn unique_hash() -> laravel::Result<String> {
    loop {
        let hash = laravel::str::random(32);

        if !TrackedLink::query()
            .filter(TrackedLink::hash.eq(&hash))
            .exists()
            .await?
        {
            return Ok(hash);
        }
    }
}

/// Append the unsubscribe link to the document.
///
/// It points at the signed confirmation page rather than unsubscribing on a GET, so a mail client
/// prefetching the link cannot unsubscribe the recipient.
fn append_unsubscribe(email: &CampaignEmail, html: &str) -> laravel::Result<String> {
    let link = url::signed_route(unsubscribe::show, email.recipient_id)?;

    let paragraph = format!(
        concat!(
            r#"<p style="margin:16px 0;font-family:arial,sans-serif;font-size:10pt;color:#666">"#,
            r#"No longer want these emails? <a href="{}">Unsubscribe</a>.</p>"#,
        ),
        html::escape(&link),
    );

    Ok(insert_before_body_end(html, &paragraph))
}

/// Append the 1x1 open-tracking pixel to the document.
fn append_pixel(email: &CampaignEmail, html: &str) -> laravel::Result<String> {
    let pixel = format!(
        r#"<img src="{}" width="1" height="1" alt="" style="display:none" />"#,
        url::route(tracking::open, email)?,
    );

    Ok(insert_before_body_end(html, &pixel))
}

/// Insert markup at the end of the document body.
fn insert_before_body_end(html: &str, markup: &str) -> String {
    match html.to_ascii_lowercase().find("</body>") {
        None => format!("{html}{markup}"),
        Some(position) => format!(
            "{}{markup}</body>{}",
            &html[..position],
            &html[position + "</body>".len()..]
        ),
    }
}
