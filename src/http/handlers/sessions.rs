use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{dashboard, invitations};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
    /// The invitation code when the login form was opened from an invitation link.
    pub invitation: Option<String>,
}

#[laravel::query]
pub struct InvitationQuery {
    pub invitation: Option<String>,
}

#[laravel::auth::page(login)]
pub async fn create(session: Session, Query(query): Query<InvitationQuery>) -> laravel::Result<Page> {
    let status = session.get::<String>("status");

    Ok(inertia::render(
        "auth/login",
        props! {
            canResetPassword => true,
            status => status,
            teamInvitation => invitations::context(query.invitation.as_deref()).await?,
        },
    ))
}

pub async fn store(auth: Auth<User>, input: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", input.email, input.request().ip());

    rate_limit::check(&key, limit).await??;

    // An invitation link locks the email: a valid invitation may only be used by its own address.
    if let Some(invited) = invitations::invited_email(input.invitation.as_deref()).await?
        && !invited.eq_ignore_ascii_case(&input.email)
    {
        invalid!(email => invitations::EMAIL_MISMATCH);
    }

    if let Err(error) = auth
        .attempt(&input.email, &input.password)
        .remember(input.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    dashboard::redirect_intended(&auth).await
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
