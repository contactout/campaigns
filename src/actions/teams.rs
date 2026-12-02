use laravel::db;
use laravel::model::{create, update};

use crate::models::{Membership, Team, TeamRole, User};

/// Creates a team owned by `user` and makes it their current team.
pub async fn create(user: &mut User, name: &str, is_personal: bool) -> laravel::Result<Team> {
    let slug = Team::unique_slug(name, None).await?;
    let user_id = user.id;

    let team = db::transaction(async |_| {
        let team = create!(Team {
            name,
            slug: &slug,
            is_personal
        })
        .await?;

        create!(Membership {
            team_id: team.id,
            user_id,
            role: TeamRole::Owner,
        })
        .await?;

        Ok(team)
    })
    .await?;

    update!(user {
        current_team_id: Some(team.id)
    })
    .await?;

    Ok(team)
}

/// The team a user lands on: their current team, else their personal team, else any team...
pub async fn landing(user: &User) -> laravel::Result<Option<Team>> {
    if let Some(id) = user.current_team_id
        && let Some(team) = Team::query()
            .filter(Team::id.eq(id) & Team::is_active())
            .first()
            .await?
        && user.belongs_to_team(&team).await?
    {
        return Ok(Some(team));
    }

    let memberships = Membership::query()
        .filter(Membership::user_id.eq(user.id))
        .with(Membership::team)
        .get()
        .await?;

    let mut teams: Vec<&Team> = memberships
        .iter()
        .map(|membership| &*membership.team)
        .filter(|team| team.deleted_at.is_none())
        .collect();

    teams.sort_by_key(|team| (!team.is_personal, team.name.to_lowercase()));

    Ok(teams.first().map(|team| (*team).clone()))
}
