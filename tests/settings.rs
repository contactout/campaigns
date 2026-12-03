//! The settings pages an account owner uses: their profile, deleting the account, and the
//! password behind a fresh confirmation.
mod support;

use app::models::User;
use laravel::hash::{self, Password};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn confirmed_now() -> Value {
    json!({ "auth.password_confirmed_at": laravel::now().timestamp().as_second() })
}

#[laravel::test]
async fn the_profile_page_is_displayed(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/profile")
        .equals("mustVerifyEmail", true)
        .equals("status", Value::Null);

    Ok(())
}

#[laravel::test]
async fn profile_information_can_be_updated(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([("name", "Test User"), ("email", "test@example.com")])
        .await
        .assert_valid(&["name", "email"])
        .assert_redirect_to("/settings/profile");

    let user = User::find_or_fail(user.id).await?;

    assert_eq!(user.name, "Test User");
    assert_eq!(user.email, "test@example.com");
    assert!(
        user.email_verified_at.is_none(),
        "a new address has to be verified again"
    );

    Ok(())
}

#[laravel::test]
async fn the_verification_status_is_unchanged_when_the_email_is_unchanged(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([("name", "Test User"), ("email", user.email.as_str())])
        .await
        .assert_valid(&["name", "email"])
        .assert_redirect_to("/settings/profile");

    let user = User::find_or_fail(user.id).await?;

    assert!(user.email_verified_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_user_can_delete_their_account(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.delete("/settings/profile")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_valid(&["password"])
        .assert_redirect_to("/")
        .assert_guest();

    assert!(User::find(user.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_right_password_is_needed_to_delete_the_account(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.delete("/settings/profile")
        .acting_as(&user)
        .from("/settings/profile")
        .form([("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["password"]);

    assert!(User::find(user.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn the_security_page_requires_a_recent_password_confirmation(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.get("/settings/security")
        .acting_as(&user)
        .await
        .assert_redirect_to("/user/confirm-password");

    Ok(())
}

#[laravel::test]
async fn the_security_page_shows_the_password_rules_once_confirmed(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.get("/settings/security")
        .acting_as(&user)
        .with_session(confirmed_now())
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/security")
        .has("passwordRules");

    Ok(())
}

#[laravel::test]
async fn the_password_can_be_updated(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.put("/settings/password")
        .acting_as(&user)
        .from("/settings/security")
        .with_session(confirmed_now())
        .form([
            ("current_password", "password"),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_valid(&["current_password", "password"])
        .assert_redirect_to("/settings/security");

    let user = User::find_or_fail(user.id).await?;

    assert!(hash::check(&Password::from("new-password"), &user.password).await);

    Ok(())
}

#[laravel::test]
async fn the_current_password_must_be_right_to_update_it(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.put("/settings/password")
        .acting_as(&user)
        .from("/settings/security")
        .with_session(confirmed_now())
        .form([
            ("current_password", "wrong-password"),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_redirect_back_with_errors(&["current_password"]);

    let user = User::find_or_fail(user.id).await?;

    assert!(hash::check(&Password::from("password"), &user.password).await);

    Ok(())
}

#[laravel::test]
async fn an_unverified_user_cannot_delete_their_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.delete("/settings/profile")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/email/verify");

    assert!(User::find(user.id).await?.is_some());

    Ok(())
}
