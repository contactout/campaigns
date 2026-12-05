use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::session::Session;

use crate::http::handlers::sessions;
use crate::models::User;
use crate::support::passwords;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[validate(required, email)]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    pub token: String,
    #[validate(required, email)]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    pub email: String,
}

pub async fn create(session: Session) -> Page {
    let status = session.get::<String>("status");

    inertia::render("auth/forgot-password", props! { status => status })
}

pub async fn store(passwords: Passwords<User>, Valid(input): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&input.email).await?;

    Ok(Redirect::back().with("status", "If that email has an account, we've sent it a reset link."))
}

#[laravel::auth::page(reset_password)]
pub async fn edit(Params(token): Params<String>, Query(link): Query<ResetLink>) -> Page {
    inertia::render(
        "auth/reset-password",
        props! {
            token => token,
            email => link.email,
            passwordRules => passwords::rules_attribute(),
        },
    )
}

pub async fn update(passwords: Passwords<User>, Valid(input): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&input.email, &input.token, &input.password).await?;

    Ok(redirect!(sessions::create).with("status", "Your password has been reset."))
}
