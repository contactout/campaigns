use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};

use crate::actions;
use crate::http::handlers::{dashboard, invitations};
use crate::models::{Team, TeamInvitation, User};
use crate::support::toast;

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

    // Logging in from an invitation link joins the inviting team at once and lands on it, the same
    // as signing up from one: there is no separate Accept step. The email was checked against the
    // invitation above, so a valid invitation here is this user's own.
    if let Some(code) = input.invitation.as_deref().filter(|code| !code.is_empty())
        && let Some(mut invitation) = TeamInvitation::query()
            .filter(TeamInvitation::code.eq(code) & TeamInvitation::is_valid())
            .first()
            .await?
        && invitation.email.eq_ignore_ascii_case(&input.email)
        && let Some(mut user) = auth.user().await?
        && let Some(team) = Team::find(invitation.team_id).await?
    {
        actions::teams::accept_invitation(&mut user, &mut invitation).await?;

        toast::success(format!("You joined the \"{}\" team.", team.name))?;

        return Ok(Redirect::route(dashboard::show, team.slug.as_str()));
    }

    dashboard::redirect_intended(&auth).await
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
