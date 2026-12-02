mod support;

use app::models::User;
use laravel::auth::MustVerifyEmail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_marks_an_unverified_user_as_verified(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.command(&format!("campaigns:verify-user {}", user.email))
        .await
        .assert_successful()
        .assert_error_output_contains("Marked");

    assert!(User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn it_succeeds_for_an_already_verified_user(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command(&format!("campaigns:verify-user {}", user.email))
        .await
        .assert_successful()
        .assert_error_output_contains("already verified");

    Ok(())
}

#[laravel::test]
async fn it_fails_for_an_unknown_email(app: Application) {
    app.command("campaigns:verify-user missing@example.com")
        .await
        .assert_failed()
        .assert_error_output_contains("No user found");
}
