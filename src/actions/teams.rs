use laravel::db;
use laravel::model::{create, update};

use crate::models::{Membership, Team, TeamInvitation, TeamRole, User};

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

/// The teams `user` belongs to that haven't been deleted.
pub async fn teams_of(user: &User) -> laravel::Result<Vec<Team>> {
    let memberships = Membership::query()
        .filter(Membership::user_id.eq(user.id))
        .with(Membership::team)
        .get()
        .await?;

    Ok(memberships
        .into_iter()
        .map(|membership| (*membership.team).clone())
        .filter(|team| team.deleted_at.is_none())
        .collect())
}

/// The personal team `user` owns.
pub async fn personal_team(user: &User) -> laravel::Result<Option<Team>> {
    let memberships = Membership::query()
        .filter(Membership::user_id.eq(user.id) & Membership::role.eq(TeamRole::Owner))
        .with(Membership::team)
        .order_by(Membership::id)
        .get()
        .await?;

    Ok(memberships
        .into_iter()
        .map(|membership| (*membership.team).clone())
        .find(|team| team.is_personal && team.deleted_at.is_none()))
}

/// The team `user` falls back to when `excluding` goes away: the first of their teams by name,
/// ignoring case.
pub async fn fallback_team(user: &User, excluding: Option<&Team>) -> laravel::Result<Option<Team>> {
    let mut teams = teams_of(user).await?;

    teams.retain(|team| excluding.is_none_or(|excluded| team.id != excluded.id));
    teams.sort_by_key(|team| team.name.to_lowercase());

    Ok(teams.into_iter().next())
}

/// Makes `team` the user's current team when they belong to it.
pub async fn switch_team(user: &mut User, team: &Team) -> laravel::Result<bool> {
    if !user.belongs_to_team(team).await? {
        return Ok(false);
    }

    update!(user {
        current_team_id: Some(team.id)
    })
    .await?;

    Ok(true)
}

/// Deletes the team: its invitations and memberships go, the team itself is soft-deleted, and anyone
/// whose current team it was lands on their personal team.
pub async fn delete_team(team: &mut Team, acting: &User) -> laravel::Result<()> {
    db::transaction(async |_| {
        let affected = User::query()
            .filter(User::current_team_id.eq(team.id) & User::id.ne(acting.id))
            .get()
            .await?;

        TeamInvitation::query()
            .filter(TeamInvitation::team_id.eq(team.id))
            .delete()
            .await?;
        Membership::query()
            .filter(Membership::team_id.eq(team.id))
            .delete()
            .await?;

        update!(team {
            deleted_at: laravel::now()
        })
        .await?;

        for mut user in affected {
            if let Some(personal) = personal_team(&user).await? {
                switch_team(&mut user, &personal).await?;
            }
        }

        Ok(())
    })
    .await
}

/// Removes `user` from `team`, putting them on `fallback` when it was their current team.
pub async fn remove_member(team: &Team, user: &mut User, fallback: Option<Team>) -> laravel::Result<()> {
    Membership::query()
        .filter(Membership::team_id.eq(team.id) & Membership::user_id.eq(user.id))
        .delete()
        .await?;

    if let Some(fallback) = fallback {
        switch_team(user, &fallback).await?;
    }

    Ok(())
}

/// Adds the invited `user` to the team with the invited role, marks the invitation accepted and
/// makes the team their current one.
pub async fn accept_invitation(user: &mut User, invitation: &mut TeamInvitation) -> laravel::Result<()> {
    db::transaction(async |_| {
        let exists = Membership::query()
            .filter(Membership::team_id.eq(invitation.team_id) & Membership::user_id.eq(user.id))
            .exists()
            .await?;

        if !exists {
            create!(Membership {
                team_id: invitation.team_id,
                user_id: user.id,
                role: invitation.role,
            })
            .await?;
        }

        update!(invitation {
            accepted_at: laravel::now()
        })
        .await?;

        let team = Team::find_or_fail(invitation.team_id).await?;

        switch_team(user, &team).await?;

        Ok(())
    })
    .await
}
