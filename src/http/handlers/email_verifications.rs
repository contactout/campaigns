use laravel::auth::{Auth, EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::url::InvalidSignature;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice(
    auth: Auth<User>,
    session: Session,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Response> {
    if user.has_verified_email() {
        return Ok(dashboard::redirect_intended(&auth).await?.into_response());
    }

    let status = session.get::<String>("status");

    Ok(inertia::render("auth/verify-email", props! { status => status }).into_response())
}

pub async fn store(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    verification: EmailVerification<User>,
) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return dashboard::redirect_intended(&auth).await;
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", "verification-link-sent"))
}

#[laravel::auth::page(verify_email)]
pub async fn verify(auth: Auth<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(notice).with(
                "status",
                "That verification link has expired or is invalid. Please request a new one.",
            ));
        }

        return Err(error);
    }

    dashboard::redirect_intended(&auth).await
}
