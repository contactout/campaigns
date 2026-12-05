use laravel::prelude::*;
use laravel::routing::Bound;
use serde::{Deserialize, Serialize};

use crate::actions::mailer_connections::create_oauth_connection;
use crate::http::handlers::mailer_connections::index;
use crate::models::{CurrentTeam, Team, User};
use crate::services::gateway::{MailerGateway, OAuthProvider};
use crate::support::toast;

const SESSION_KEY: &str = "mailer_oauth";

/// What the redirect leg stores for the callback to check.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pending {
    team_id: i64,
    user_id: i64,
    provider: String,
    state: String,
}

#[derive(Deserialize)]
pub struct ProviderParams {
    provider: String,
}

#[laravel::query]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
}

/// Starts the OAuth authorization flow for Gmail or Outlook.
pub async fn redirect(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Params(params): Params<ProviderParams>,
    session: Session,
    gateway: Inject<dyn MailerGateway>,
) -> laravel::Result<Redirect> {
    let provider = OAuthProvider::from_slug(&params.provider).ok_or_else(|| laravel::abort(404))?;

    laravel::abort_unless(gateway.oauth_configured(provider), 404)?;

    let state = laravel::str::random(40);

    session.put(
        SESSION_KEY,
        Pending {
            team_id: team.id,
            user_id: user.id,
            provider: provider.slug().to_owned(),
            state: state.clone(),
        },
    );

    Ok(Redirect::to(gateway.authorization_url(provider, &state)))
}

pub async fn google(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<CallbackQuery>,
    session: Session,
    gateway: Inject<dyn MailerGateway>,
) -> laravel::Result<Redirect> {
    callback(&user, query, &session, &*gateway, OAuthProvider::Gmail).await
}

pub async fn microsoft(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<CallbackQuery>,
    session: Session,
    gateway: Inject<dyn MailerGateway>,
) -> laravel::Result<Redirect> {
    callback(&user, query, &session, &*gateway, OAuthProvider::Outlook).await
}

/// Validates the session state, exchanges the code and stores the connection.
async fn callback(
    user: &User,
    query: CallbackQuery,
    session: &Session,
    gateway: &dyn MailerGateway,
    provider: OAuthProvider,
) -> laravel::Result<Redirect> {
    let pending: Option<Pending> = session.pull(SESSION_KEY);

    let team = match &pending {
        Some(pending) => Team::find(pending.team_id).await?,
        None => None,
    };

    let valid = pending
        .as_ref()
        .is_some_and(|pending| pending.provider == provider.slug() && Some(&pending.state) == query.state.as_ref());

    let (Some(pending), Some(team), true) = (pending, team.clone(), valid) else {
        return error_redirect(team.as_ref(), "OAuth state validation failed.").await;
    };

    let Some(code) = query.code.filter(|code| !code.is_empty()) else {
        return error_redirect(Some(&team), "OAuth authorization was cancelled or incomplete.").await;
    };

    if pending.user_id != user.id {
        return error_redirect(Some(&team), "OAuth session did not match the signed-in user.").await;
    }

    let tokens = match gateway.exchange_code(provider, &code).await {
        Ok(tokens) => tokens,
        Err(failure) => return error_redirect(Some(&team), &failure.message).await,
    };

    create_oauth_connection(&team, user, provider.mailer_type(), tokens, gateway).await?;

    toast::success("Connected.")?;

    Ok(redirect!(index, team.slug.as_str()))
}

/// Flashes the error and returns to the team's connections, or home when the team is unknown.
async fn error_redirect(team: Option<&Team>, message: &str) -> laravel::Result<Redirect> {
    toast::error(message)?;

    Ok(match team {
        Some(team) => redirect!(index, team.slug.as_str()),
        None => Redirect::to("/"),
    })
}
