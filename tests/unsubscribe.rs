mod support;

use app::http::handlers::unsubscribe;
use app::models::{Contact, ContactIdentity, ContactStatus, EmailStatus, Recipient, RecipientStatus, Unsubscribe};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::url;
use support::mail::{Fixture, fixture, path_of};

async fn recipient() -> laravel::Result<Fixture> {
    fixture(EmailStatus::Scheduled, None).await
}

fn signed_show(fixture: &Fixture) -> laravel::Result<String> {
    Ok(path_of(&url::signed_route(unsubscribe::show, &fixture.recipient)?))
}

fn signed_store(fixture: &Fixture) -> laravel::Result<String> {
    Ok(path_of(&url::signed_route(unsubscribe::store, &fixture.recipient)?))
}

#[laravel::test]
async fn an_unsigned_unsubscribe_request_is_forbidden(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;
    let path = format!("/unsubscribe/{}", fixture.recipient.id);

    app.get(&path).await.assert_forbidden();
    app.post(&path).await.assert_forbidden();

    assert_eq!(Unsubscribe::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_signed_show_renders_the_unsubscribe_page(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;

    app.get(&signed_show(&fixture)?)
        .await
        .assert_ok()
        .assert_inertia()
        .component("unsubscribe")
        .equals("email", "ada@example.com")
        .has("action");

    Ok(())
}

#[laravel::test]
async fn the_unsubscribe_page_posts_to_a_signed_store_url(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;

    let response = app.get(&signed_show(&fixture)?).await;
    let action = response
        .assert_inertia()
        .prop("action")
        .and_then(|action| action.as_str().map(str::to_owned))
        .unwrap();

    assert!(action.contains(&format!("/unsubscribe/{}?", fixture.recipient.id)));
    assert!(action.contains("signature="));

    app.post(path_of(&action)).await.assert_redirect_to("/unsubscribe/done");

    Ok(())
}

#[laravel::test]
async fn the_done_page_renders(app: Application) {
    app.get("/unsubscribe/done")
        .await
        .assert_ok()
        .assert_inertia()
        .component("unsubscribed");
}

#[laravel::test]
async fn a_signed_store_records_the_unsubscribe_and_stops_the_recipient(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;

    app.post(&signed_store(&fixture)?)
        .await
        .assert_redirect_to("/unsubscribe/done");

    let entries = Unsubscribe::query().get().await?;

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].team_id, fixture.campaign.team_id);
    assert_eq!(entries[0].campaign_id, Some(fixture.campaign.id));
    assert_eq!(entries[0].recipient_id, Some(fixture.recipient.id));
    assert_eq!(entries[0].email, "ada@example.com");
    assert_eq!(entries[0].reason.as_deref(), Some("recipient"));

    let recipient = Recipient::find_or_fail(fixture.recipient.id).await?;
    let contact = Contact::find_or_fail(fixture.contact.id).await?;

    assert_eq!(recipient.status, RecipientStatus::Unsubscribed);
    assert_eq!(contact.status, ContactStatus::Unsubscribed);
    assert!(contact.do_not_contact_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_contact_without_an_email_adds_no_blank_suppression_entry(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;

    for identity in ContactIdentity::query().get().await? {
        identity.delete().await?;
    }

    app.post(&signed_store(&fixture)?)
        .await
        .assert_redirect_to("/unsubscribe/done");

    assert_eq!(Unsubscribe::query().count().await?, 0);
    assert_eq!(
        Recipient::find_or_fail(fixture.recipient.id).await?.status,
        RecipientStatus::Unsubscribed
    );
    assert_eq!(
        Contact::find_or_fail(fixture.contact.id).await?.status,
        ContactStatus::Unsubscribed
    );

    Ok(())
}

#[laravel::test]
async fn a_repeated_store_keeps_the_original_suppression_entry(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;
    let original = create!(Unsubscribe {
        team_id: fixture.campaign.team_id,
        email: "ada@example.com",
        reason: Some("manual".to_owned()),
    })
    .await?;

    app.post(&signed_store(&fixture)?)
        .await
        .assert_redirect_to("/unsubscribe/done");

    let entries = Unsubscribe::query().get().await?;

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, original.id);
    assert_eq!(entries[0].reason.as_deref(), Some("manual"));

    Ok(())
}

#[laravel::test]
async fn a_signed_one_click_post_without_a_csrf_token_unsubscribes_the_recipient(
    app: Application,
) -> laravel::Result<()> {
    let fixture = recipient().await?;

    app.post(&signed_store(&fixture)?)
        .header("sec-fetch-site", "cross-site")
        .form([("List-Unsubscribe", "One-Click")])
        .await
        .assert_ok();

    let entries = Unsubscribe::query().get().await?;

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].email, "ada@example.com");
    assert_eq!(
        Recipient::find_or_fail(fixture.recipient.id).await?.status,
        RecipientStatus::Unsubscribed
    );
    assert_eq!(
        Contact::find_or_fail(fixture.contact.id).await?.status,
        ContactStatus::Unsubscribed
    );

    Ok(())
}

#[laravel::test]
async fn other_post_routes_still_require_a_csrf_token(app: Application) {
    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .form([("email", "ada@example.com"), ("password", "secret")])
        .await
        .assert_status(419);
}

#[laravel::test]
async fn an_unsigned_one_click_post_is_rejected(app: Application) -> laravel::Result<()> {
    let fixture = recipient().await?;

    app.post(format!("/unsubscribe/{}", fixture.recipient.id))
        .header("sec-fetch-site", "cross-site")
        .form([("List-Unsubscribe", "One-Click")])
        .await
        .assert_forbidden();

    assert_eq!(Unsubscribe::query().count().await?, 0);
    assert_eq!(
        Recipient::find_or_fail(fixture.recipient.id).await?.status,
        RecipientStatus::Active
    );

    Ok(())
}
