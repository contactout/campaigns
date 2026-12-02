#![allow(dead_code)]

pub mod gmail;
pub mod mail;
pub mod mailbox;

use app::models::{Membership, Team, TeamRole, User};
use laravel::model::{create, update};

/// A verified user who owns a personal team that is their current team.
pub async fn owner() -> laravel::Result<(User, Team)> {
    let mut user = User::factory().create().await?;
    let team = team_for(&user, TeamRole::Owner).await?;

    update!(user {
        current_team_id: Some(team.id)
    })
    .await?;

    Ok((user, team))
}

/// A new team that `user` belongs to with `role`.
pub async fn team_for(user: &User, role: TeamRole) -> laravel::Result<Team> {
    let team = Team::factory().create().await?;

    create!(Membership {
        team_id: team.id,
        user_id: user.id,
        role
    })
    .await?;

    Ok(team)
}
