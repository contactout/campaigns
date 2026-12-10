use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{ValidatesRequest, invalid};
use serde_json::json;

use crate::actions::teams::{self, delete_team, fallback_team, remove_member, switch_team};
use crate::http::handlers::sessions;
use crate::models::{Membership, Team, TeamInvitation, TeamPermission, TeamPermissions, TeamRole, User};
use crate::support::team_name::TeamName;
use crate::support::teams::UserTeam;
use crate::support::toast;

#[laravel::input]
#[validate(authenticated)]
pub struct TeamInput {
    #[validate(required, max_length(255), TeamName)]
    pub name: String,
}

/// Deleting a team asks for its name, as GitHub does.
#[laravel::input]
pub struct DeleteTeamInput {
    #[validate(required)]
    pub name: String,
}

impl ValidatesRequest for DeleteTeamInput {
    /// Only members whose role may delete the team, and never a personal team.
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };
        let team: Team = request.model("team").await?;

        Ok(!team.is_personal && user.has_team_permission(&team, TeamPermission::DeleteTeam).await?)
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "teams/index",
        props! { teams => UserTeam::all_for(&user).await? },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<TeamInput>,
) -> laravel::Result<Redirect> {
    let mut user = user;
    let team = teams::create(&mut user, &input.name, false).await?;

    toast::success("Team created.")?;

    Ok(redirect!(edit, &team))
}

pub async fn edit(Authenticated(user): Authenticated<User>, Bound(team): Bound<Team>) -> laravel::Result<Page> {
    let memberships = Membership::query()
        .filter(Membership::team_id.eq(team.id))
        .with(Membership::user)
        .order_by(Membership::id)
        .get()
        .await?;

    let members = memberships
        .iter()
        .map(|membership| {
            json!({
                "id": membership.user.id,
                "name": membership.user.name,
                "email": membership.user.email,
                "avatar": null,
                "role": membership.role.value(),
                "role_label": membership.role.label(),
            })
        })
        .collect::<Vec<_>>();

    // One pending invitation per email address: the latest valid one.
    let mut seen = std::collections::HashSet::new();
    let invitations = TeamInvitation::query()
        .filter(TeamInvitation::team_id.eq(team.id) & TeamInvitation::is_valid())
        .order_by(TeamInvitation::created_at.desc())
        .order_by(TeamInvitation::id.desc())
        .get()
        .await?
        .into_iter()
        .filter(|invitation| seen.insert(invitation.email.to_lowercase()))
        .map(|invitation| {
            // The same link the invitation email carries, for sharing it another way...
            let url = route!(sessions::create, invitation = &invitation.code)?;

            Ok(json!({
                "code": invitation.code,
                "email": invitation.email,
                "role": invitation.role.value(),
                "role_label": invitation.role.label(),
                "created_at": invitation.created_at,
                "url": url,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    let role = user.team_role(&team).await?;

    Ok(inertia::render(
        "teams/edit",
        props! {
            team => json!({
                "id": team.id,
                "name": team.name,
                "slug": team.slug,
                "isPersonal": team.is_personal,
            }),
            members,
            invitations,
            permissions => TeamPermissions::for_role(role),
            availableRoles => TeamRole::ASSIGNABLE
                .iter()
                .map(|role| json!({ "value": role.value(), "label": role.label() }))
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<Team>,
    Valid(input): Valid<TeamInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.has_team_permission(&team, TeamPermission::UpdateTeam).await?, 403)?;

    let mut team = team;

    if team.name != input.name {
        let slug = Team::unique_slug(&input.name, Some(team.id)).await?;

        update!(team {
            name: input.name,
            slug: slug,
        })
        .await?;
    }

    toast::success("Team updated.")?;

    Ok(redirect!(edit, &team))
}

/// Makes the team the user's current one.
pub async fn switch(Authenticated(user): Authenticated<User>, Bound(team): Bound<Team>) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.belongs_to_team(&team).await?, 403)?;

    let mut user = user;

    switch_team(&mut user, &team).await?;

    Ok(Redirect::back())
}

/// Leaves a team the user belongs to but doesn't own, and never a personal team.
pub async fn leave(Authenticated(user): Authenticated<User>, Bound(team): Bound<Team>) -> laravel::Result<Redirect> {
    let role = user.team_role(&team).await?;

    laravel::abort_unless(
        !team.is_personal && role.is_some_and(|role| role != TeamRole::Owner),
        403,
    )?;

    let fallback = if user.is_current_team(&team) {
        fallback_team(&user, Some(&team)).await?
    } else {
        None
    };
    let mut user = user;

    remove_member(&team, &mut user, fallback).await?;

    toast::success(format!("You left the team \"{}\"", team.name))?;

    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<Team>,
    Valid(input): Valid<DeleteTeamInput>,
) -> laravel::Result<Redirect> {
    if input.name != team.name {
        invalid!(name => "The team name does not match.");
    }

    let fallback = if user.is_current_team(&team) {
        fallback_team(&user, Some(&team)).await?
    } else {
        None
    };
    let mut user = user;
    let mut team = team;

    delete_team(&mut team, &user).await?;

    if let Some(fallback) = fallback {
        switch_team(&mut user, &fallback).await?;
    }

    toast::success("Team deleted.")?;

    Ok(redirect!(index))
}
