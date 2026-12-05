use laravel::auth::MustVerifyEmail;
use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::User;

/// Mark a user's email address as verified (for installs without system mail)
#[command("campaigns:verify-user")]
pub async fn verify_user_email(
    /// Email address of the user to verify
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut user) = User::query().filter(User::email.eq(&email)).first().await? else {
        console.error(format!("No user found with email {email}."));

        return Ok(1);
    };

    if user.has_verified_email() {
        console.info(format!("{email} is already verified."));

        return Ok(0);
    }

    update!(user {
        email_verified_at: Some(laravel::now().timestamp())
    })
    .await?;

    console.info(format!("Marked {email} as verified."));

    Ok(0)
}
