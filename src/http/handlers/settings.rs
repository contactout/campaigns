use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::time::Timestamp;

use crate::models::User;
use crate::support::{passwords, toast};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = user))]
    pub email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteProfile {
    #[validate(required, current_password)]
    pub password: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    pub current_password: Password,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn edit_profile(session: Session) -> Page {
    let status = session.get::<String>("status");

    inertia::render(
        "settings/profile",
        props! {
            mustVerifyEmail => true,
            status => status,
        },
    )
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    let verified_at = if input.email == user.email {
        user.email_verified_at
    } else {
        None::<Timestamp>
    };

    update!(user {
        name: input.name,
        email: input.email,
        email_verified_at: verified_at,
    })
    .await?;

    toast::success("Profile updated.")?;

    Ok(redirect!(edit_profile))
}

pub async fn destroy_profile(
    auth: Auth<User>,
    inertia: Inertia,
    Authenticated(user): Authenticated<User>,
    Valid(_input): Valid<DeleteProfile>,
) -> laravel::Result<Redirect> {
    auth.logout().await?;
    user.delete().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}

pub async fn edit_security() -> Page {
    inertia::render(
        "settings/security",
        props! { passwordRules => passwords::rules_attribute() },
    )
}

pub async fn update_password(auth: Auth<User>, Valid(input): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&input.password).await?;

    toast::success("Password updated.")?;

    Ok(Redirect::back())
}

pub async fn edit_appearance() -> Page {
    inertia::render("settings/appearance", props! {})
}
