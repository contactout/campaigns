use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::{Team, User};
use crate::support::{registration, teams::UserTeam};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let sidebar_open = request.cookie("sidebar_state").is_none_or(|state| state == "true");

        let current_team = match &user {
            Some(user) => match user.current_team_id {
                Some(id) => Team::query()
                    .filter(Team::id.eq(id) & Team::is_active())
                    .first()
                    .await?,
                None => None,
            },
            None => None,
        };

        let current_team = match (&user, current_team) {
            (Some(user), Some(team)) => Some(UserTeam::for_user(user, &team).await?),
            _ => None,
        };

        let teams = match &user {
            Some(user) => UserTeam::all_for(user).await?,
            None => Vec::new(),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            canRegister => registration::is_open().await?,
            auth => serde_json::json!({ "user": user }),
            sidebarOpen => sidebar_open,
            currentTeam => current_team,
            teams => teams,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("error")
    }
}
