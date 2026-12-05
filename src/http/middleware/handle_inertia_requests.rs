use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::{Team, User};
use crate::support::{registration, teams::UserTeam};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let user_id = user.as_ref().map(|user| user.id);
        let sidebar_open = request.cookie("sidebar_state").is_none_or(|state| state == "true");

        // The team middleware may switch the current team after this runs, so the team props
        // reload the user when the page renders...
        Ok(props! {
            name => laravel::config().app.name.clone(),
            canRegister => inertia::lazy(async || registration::is_open().await),
            auth => serde_json::json!({ "user": user }),
            sidebarOpen => sidebar_open,
            currentTeam => inertia::lazy(async move || current_team(user_id).await),
            teams => inertia::lazy(async move || teams(user_id).await),
        })
    }
}

async fn current_team(user_id: Option<i64>) -> laravel::Result<Option<UserTeam>> {
    let Some(user) = fresh_user(user_id).await? else {
        return Ok(None);
    };
    let Some(team_id) = user.current_team_id else {
        return Ok(None);
    };
    let Some(team) = Team::query()
        .filter(Team::id.eq(team_id) & Team::is_active())
        .first()
        .await?
    else {
        return Ok(None);
    };

    Ok(Some(UserTeam::for_user(&user, &team).await?))
}

async fn teams(user_id: Option<i64>) -> laravel::Result<Vec<UserTeam>> {
    match fresh_user(user_id).await? {
        Some(user) => UserTeam::all_for(&user).await,
        None => Ok(Vec::new()),
    }
}

async fn fresh_user(user_id: Option<i64>) -> laravel::Result<Option<User>> {
    match user_id {
        Some(id) => User::find(id).await,
        None => Ok(None),
    }
}
