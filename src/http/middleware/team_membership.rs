use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::model::update;

use crate::models::{CurrentTeam, Team, TeamRole, User};

/// Lets members of the `{current_team}` or `{team}` in the URL through, switching their current team
/// to it, and answers `403` to everyone else...
#[middleware]
pub async fn ensure_team_membership(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    authorize(auth, &request, None).await?;

    Ok(next.run(request).await)
}

/// Like [`ensure_team_membership`], and the member's role must be at least `minimum`...
#[middleware]
pub async fn ensure_team_role(
    auth: Auth<User>,
    request: Request,
    next: Next,
    minimum: TeamRole,
) -> laravel::Result<Response> {
    authorize(auth, &request, Some(minimum)).await?;

    Ok(next.run(request).await)
}

async fn authorize(auth: Auth<User>, request: &Request, minimum: Option<TeamRole>) -> laravel::Result<()> {
    let Some(mut user) = auth.user().await? else {
        laravel::abort!(403);
    };

    let is_current_team_route = request.route("current_team").is_some();

    let team: Team = if is_current_team_route {
        match request.model::<CurrentTeam>("current_team").await {
            Ok(team) => team.0,
            Err(_) => laravel::abort!(403),
        }
    } else {
        match request.model::<Team>("team").await {
            Ok(team) if team.deleted_at.is_none() => team,
            _ => laravel::abort!(403),
        }
    };

    let Some(role) = user.team_role(&team).await? else {
        laravel::abort!(403);
    };

    if minimum.is_some_and(|minimum| !role.is_at_least(minimum)) {
        laravel::abort!(403);
    }

    if is_current_team_route && !user.is_current_team(&team) {
        update!(user {
            current_team_id: Some(team.id)
        })
        .await?;
    }

    Ok(())
}
