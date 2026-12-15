use laravel::auth::{Auth, EmailVerification};
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions;
use crate::http::handlers::{dashboard, invitations, sessions::InvitationQuery};
use crate::models::{TeamInvitation, User};
use crate::support::{passwords, registration};

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
    pub invitation: Option<String>,
}

pub async fn create(Query(query): Query<InvitationQuery>) -> laravel::Result<Page> {
    laravel::abort_unless(registration::allows(query.invitation.as_deref(), None).await?, 404)?;

    Ok(inertia::render(
        "auth/register",
        props! {
            passwordRules => passwords::rules_attribute(),
            teamInvitation => invitations::context(query.invitation.as_deref()).await?,
        },
    ))
}

pub async fn store(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(input): Valid<Register>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        registration::allows(input.invitation.as_deref(), Some(&input.email)).await?,
        403,
    )?;

    // An invitation link locks the email: a valid invitation may only be used by its own address.
    if let Some(invited) = invitations::invited_email(input.invitation.as_deref()).await?
        && !invited.eq_ignore_ascii_case(&input.email)
    {
        invalid!(email => invitations::EMAIL_MISMATCH);
    }

    let user = db::transaction(async |_| {
        let mut user = create!(User {
            name: &input.name,
            email: &input.email,
            password: &input.password,
        })
        .await?;

        // Registering from an invitation link for this email joins the inviting team, makes it the
        // current team and creates no personal team: the person came to work in that team. Anyone
        // else gets a personal team as before. A user who later loses every team gets a personal
        // team when they next land (see `dashboard::redirect_intended`).
        let invitation = match input.invitation.as_deref().filter(|code| !code.is_empty()) {
            Some(code) => TeamInvitation::query()
                .filter(TeamInvitation::code.eq(code) & TeamInvitation::is_valid())
                .first()
                .await?
                .filter(|invitation| invitation.email.eq_ignore_ascii_case(&user.email)),
            None => None,
        };

        match invitation {
            Some(mut invitation) => {
                actions::teams::accept_invitation(&mut user, &mut invitation).await?;
            }
            None => {
                let team_name = format!("{}'s Team", user.name);
                actions::teams::create(&mut user, &team_name, true).await?;
            }
        }

        Ok(user)
    })
    .await?;

    auth.login(&user).await?;
    verification.send_link(&user).await?;

    dashboard::redirect_intended(&auth).await
}
