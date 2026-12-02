#![allow(dead_code)]

pub mod gmail;
pub mod mail;
pub mod mailbox;

use app::models::{Contact, ContactIdentity, ContactIdentityType, Membership, Team, TeamRole, User};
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

/// A verified user who is a plain member of a team.
pub async fn member() -> laravel::Result<(User, Team)> {
    let user = User::factory().create().await?;
    let team = team_for(&user, TeamRole::Member).await?;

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

/// A contact of `team`, with an email identity when one is given.
pub async fn contact(team: &Team, name: &str, email: Option<&str>) -> laravel::Result<Contact> {
    let contact = create!(Contact {
        team_id: team.id,
        name: name,
    })
    .await?;

    if let Some(email) = email {
        create!(ContactIdentity {
            team_id: team.id,
            contact_id: contact.id,
            identity_type: ContactIdentityType::Email,
            normalized_value: email,
        })
        .await?;
    }

    Ok(contact)
}
