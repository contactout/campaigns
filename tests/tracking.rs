mod support;

use app::http::handlers::{tracking, unsubscribe};
use app::models::{CampaignEmail, EmailOpen, EmailStatus, LinkClick, TrackedLink};
use app::services::mail::build_body;
use app::support::tracking_user_agent;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::url;
use serde_json::json;
use support::mail::{Fixture, fixture, path_of};

async fn build(fixture: &Fixture, html: &str) -> laravel::Result<String> {
    build_body(&fixture.email, &fixture.campaign.campaign_settings(), html).await
}

async fn tracked_links() -> laravel::Result<Vec<TrackedLink>> {
    TrackedLink::query().get().await
}

async fn link_for(fixture: &Fixture, destination: &str) -> laravel::Result<TrackedLink> {
    create!(TrackedLink {
        campaign_email_id: fixture.email.id,
        url: destination,
        hash: laravel::str::random(32),
    })
    .await
}

#[laravel::test]
async fn rewrites_absolute_links_to_tracked_urls(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    let html = build(
        &fixture,
        r#"<p>Hi there</p><a href="https://example.com/page?x=1">Visit us</a>"#,
    )
    .await?;

    let links = tracked_links().await?;

    assert_eq!(links.len(), 1);
    assert_eq!(links[0].campaign_email_id, fixture.email.id);
    assert_eq!(links[0].url, "https://example.com/page?x=1");
    assert!(html.contains(&url::route(tracking::click, &links[0])?));
    assert!(!html.contains(r#"href="https://example.com/page?x=1""#));

    Ok(())
}

#[laravel::test]
async fn reuses_a_tracked_link_when_the_same_url_is_built_again(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;
    let body = r#"<a href="https://example.com/promo">Promo</a>"#;

    let first = build(&fixture, body).await?;
    let second = build(&fixture, body).await?;

    assert_eq!(tracked_links().await?.len(), 1);
    assert_eq!(first, second);
    assert_eq!(second.matches("t/c/").count(), 1);

    Ok(())
}

#[laravel::test]
async fn decodes_html_entities_in_the_tracked_url(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    build(
        &fixture,
        r#"<a href="https://example.com/page?a=1&amp;b=2">One</a><a href="https://example.com/page?a=1&b=2">Two</a>"#,
    )
    .await?;

    let links = tracked_links().await?;

    assert_eq!(links.len(), 1);
    assert_eq!(links[0].url, "https://example.com/page?a=1&b=2");

    Ok(())
}

#[laravel::test]
async fn leaves_mailto_and_relative_links_untouched(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    let html = build(
        &fixture,
        r#"<a href="mailto:ada@example.com">Mail</a><a href="/local-page">Local</a>"#,
    )
    .await?;

    assert!(html.contains(r#"href="mailto:ada@example.com""#));
    assert!(html.contains(r#"href="/local-page""#));
    assert!(tracked_links().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn single_quoted_hrefs_and_uppercase_anchors_are_tracked(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    let html = build(&fixture, "<A class=x HREF='https://example.com/a'>A</A>").await?;
    let links = tracked_links().await?;

    assert_eq!(links.len(), 1);
    assert!(html.contains(&format!("HREF='{}'", url::route(tracking::click, &links[0])?)));

    Ok(())
}

#[laravel::test]
async fn appends_the_tracking_pixel_when_there_is_no_body_tag(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    let html = build(&fixture, "<p>Hi there</p>").await?;

    assert!(html.contains(&format!(
        r#"<img src="{}" width="1" height="1" alt="" style="display:none" />"#,
        url::route(tracking::open, &fixture.email)?
    )));

    Ok(())
}

#[laravel::test]
async fn inserts_the_tracking_pixel_before_the_closing_body_tag(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    let html = build(&fixture, "<html><body><p>Hi there</p></BODY></html>").await?;

    let pixel = format!(
        r#"<img src="{}" width="1" height="1" alt="" style="display:none" />"#,
        url::route(tracking::open, &fixture.email)?
    );

    assert!(html.contains(&format!("{pixel}</body>")), "{html}");
    assert!(html.ends_with("</body></html>"));

    Ok(())
}

#[laravel::test]
async fn adds_an_unsubscribe_link_to_the_signed_confirmation_page(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;

    let html = build(&fixture, "<p>Hi there</p>").await?;
    let link = url::signed_route(unsubscribe::show, fixture.email.recipient_id)?;

    assert!(html.contains(&link.replace('&', "&amp;")), "{html}");
    assert!(html.contains("No longer want these emails? <a href=\""));
    assert!(tracked_links().await?.is_empty());
    assert!(!html.contains("t/c/"));

    Ok(())
}

#[laravel::test]
async fn skips_link_rewriting_when_link_tracking_is_off(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, Some(json!({ "link_tracking": false }))).await?;

    let html = build(&fixture, r#"<a href="https://example.com/page">Visit us</a>"#).await?;

    assert!(tracked_links().await?.is_empty());
    assert!(html.contains(r#"href="https://example.com/page""#));

    Ok(())
}

#[laravel::test]
async fn skips_the_open_pixel_when_open_tracking_is_off(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, Some(json!({ "open_tracking": false }))).await?;

    let html = build(&fixture, "<p>Hi there</p>").await?;

    assert!(!html.contains(&url::route(tracking::open, &fixture.email)?));

    Ok(())
}

#[laravel::test]
async fn still_adds_the_unsubscribe_link_when_both_kinds_of_tracking_are_off(_app: Application) -> laravel::Result<()> {
    let fixture = fixture(
        EmailStatus::Scheduled,
        Some(json!({ "open_tracking": false, "link_tracking": false })),
    )
    .await?;

    let html = build(&fixture, r#"<a href="https://example.com/page">Visit us</a>"#).await?;

    assert!(html.contains("No longer want these emails?"));
    assert!(html.contains(r#"href="https://example.com/page""#));
    assert!(!html.contains("t/c/") && !html.contains("t/o/"));

    Ok(())
}

#[laravel::test]
async fn an_open_records_an_email_open_and_returns_a_transparent_gif(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let path = path_of(&url::route(tracking::open, &fixture.email)?);

    let response = app.get(&path).await;

    response.assert_ok().assert_header("content-type", "image/gif");
    response.assert_header("pragma", "no-cache");
    response.assert_header_contains("cache-control", "no-store");
    assert!(response.text().starts_with("GIF89a"));

    let opens = EmailOpen::query().get().await?;

    assert_eq!(opens.len(), 1);
    assert_eq!(opens[0].campaign_email_id, fixture.email.id);
    assert_eq!(opens[0].recipient_id, fixture.email.recipient_id);
    assert!(CampaignEmail::find_or_fail(fixture.email.id).await?.opened_at.is_some());

    Ok(())
}

#[laravel::test]
async fn repeated_opens_are_recorded_each_time(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let path = path_of(&url::route(tracking::open, &fixture.email)?);

    app.get(&path).await.assert_ok();
    app.get(&path).await.assert_ok();

    assert_eq!(EmailOpen::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn a_proxy_fetch_is_not_recorded_but_still_returns_the_gif(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let path = path_of(&url::route(tracking::open, &fixture.email)?);

    for agent in [
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) GoogleImageProxy",
        "Mozilla/5.0",
        "something yahoomailproxy something",
    ] {
        app.get(&path)
            .header("user-agent", agent)
            .await
            .assert_ok()
            .assert_header("content-type", "image/gif");
    }

    assert_eq!(EmailOpen::query().count().await?, 0);
    assert!(CampaignEmail::find_or_fail(fixture.email.id).await?.opened_at.is_none());

    Ok(())
}

#[laravel::test]
async fn an_open_is_ignored_for_an_email_that_was_not_sent(app: Application) -> laravel::Result<()> {
    for status in [EmailStatus::Scheduled, EmailStatus::Bounced, EmailStatus::Failed] {
        let fixture = fixture(status, None).await?;
        let path = path_of(&url::route(tracking::open, &fixture.email)?);

        app.get(&path)
            .await
            .assert_ok()
            .assert_header("content-type", "image/gif");

        assert!(CampaignEmail::find_or_fail(fixture.email.id).await?.opened_at.is_none());
    }

    assert_eq!(EmailOpen::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_long_user_agent_is_cut_to_the_length_the_column_accepts(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let path = path_of(&url::route(tracking::open, &fixture.email)?);

    app.get(&path).header("user-agent", "a".repeat(600)).await.assert_ok();

    let opens = EmailOpen::query().get().await?;

    assert_eq!(
        opens[0].user_agent.as_deref().map(str::len),
        Some(tracking_user_agent::MAX_LENGTH)
    );

    Ok(())
}

#[laravel::test]
async fn the_first_open_timestamp_is_kept_when_the_email_is_opened_again(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let link = link_for(&fixture, "https://example.com/landing").await?;
    let open = path_of(&url::route(tracking::open, &fixture.email)?);
    let click = path_of(&url::route(tracking::click, &link)?);

    app.get(&open).await.assert_ok();

    let first = CampaignEmail::find_or_fail(fixture.email.id).await?.opened_at;

    app.travel(2.hours());

    app.get(&open).await.assert_ok();
    app.get(&click).await.assert_redirect();

    assert_eq!(EmailOpen::query().count().await?, 2);
    assert!(first.is_some());
    assert_eq!(CampaignEmail::find_or_fail(fixture.email.id).await?.opened_at, first);

    Ok(())
}

#[laravel::test]
async fn a_click_records_a_link_click_and_redirects_to_the_original_url(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let link = link_for(&fixture, "https://example.com/landing").await?;

    app.get(path_of(&url::route(tracking::click, &link)?))
        .header("user-agent", "MailClient/1.0")
        .await
        .assert_redirect_to("https://example.com/landing");

    let clicks = LinkClick::query().get().await?;

    assert_eq!(clicks.len(), 1);
    assert_eq!(clicks[0].tracked_link_id, link.id);
    assert_eq!(clicks[0].campaign_email_id, fixture.email.id);
    assert_eq!(clicks[0].recipient_id, fixture.email.recipient_id);
    assert_eq!(clicks[0].user_agent.as_deref(), Some("MailClient/1.0"));

    Ok(())
}

#[laravel::test]
async fn a_click_infers_one_open_when_the_pixel_was_blocked(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let link = link_for(&fixture, "https://example.com/landing").await?;
    let path = path_of(&url::route(tracking::click, &link)?);

    app.get(&path).await.assert_redirect();
    app.get(&path).await.assert_redirect();

    assert_eq!(LinkClick::query().count().await?, 2);
    assert_eq!(EmailOpen::query().count().await?, 1);
    assert!(CampaignEmail::find_or_fail(fixture.email.id).await?.opened_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_click_records_a_trimmed_user_agent(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;
    let link = link_for(&fixture, "https://example.com/landing").await?;

    app.get(path_of(&url::route(tracking::click, &link)?))
        .header("user-agent", "b".repeat(600))
        .await
        .assert_redirect();

    let clicks = LinkClick::query().get().await?;

    assert_eq!(
        clicks[0].user_agent.as_deref().map(str::len),
        Some(tracking_user_agent::MAX_LENGTH)
    );

    Ok(())
}

#[laravel::test]
async fn a_click_on_an_unsent_email_still_records_the_click(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Scheduled, None).await?;
    let link = link_for(&fixture, "https://example.com/landing").await?;

    app.get(path_of(&url::route(tracking::click, &link)?))
        .await
        .assert_redirect();

    assert_eq!(LinkClick::query().count().await?, 1);
    assert_eq!(EmailOpen::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_unknown_tracking_hash_returns_not_found(app: Application) {
    app.get(format!("/t/c/{}", "a".repeat(32))).await.assert_not_found();
}

#[laravel::test]
async fn the_open_pixel_cannot_be_reached_by_numeric_email_id(app: Application) -> laravel::Result<()> {
    let fixture = fixture(EmailStatus::Sent, None).await?;

    app.get(format!("/t/o/{}", fixture.email.id)).await.assert_not_found();

    assert_eq!(EmailOpen::query().count().await?, 0);

    Ok(())
}
