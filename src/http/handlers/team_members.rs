use laravel::model::update;
use laravel::prelude::*;
use laravel::routing::Bound;

use crate::actions::teams::{personal_team, remove_member};
use crate::models::{Membership, Team, TeamPermission, TeamRole, User};
use crate::support::toast;

#[laravel::input]
#[validate(authenticated)]
pub struct MemberInput {
    #[validate(required, one_of("admin", "member"))]
    pub role: TeamRole,
}

pub async fn update(
    Authenticated(acting): Authenticated<User>,
    Bound(team): Bound<Team>,
    Bound(member): Bound<User>,
    Valid(input): Valid<MemberInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        acting.has_team_permission(&team, TeamPermission::UpdateMember).await?,
        403,
    )?;

    let mut membership = Membership::query()
        .filter(Membership::team_id.eq(team.id) & Membership::user_id.eq(member.id))
        .first_or_fail()
        .await?;

    update!(membership { role: input.role }).await?;

    toast::success("Member role updated.")?;

    Ok(redirect!(super::teams::edit, &team))
}

pub async fn destroy(
    Authenticated(acting): Authenticated<User>,
    Bound(team): Bound<Team>,
    Bound(member): Bound<User>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        acting.has_team_permission(&team, TeamPermission::RemoveMember).await?,
        403,
    )?;

    if member.team_role(&team).await? == Some(TeamRole::Owner) {
        return Err(laravel::abort(403));
    }

    let fallback = if member.is_current_team(&team) {
        personal_team(&member).await?
    } else {
        None
    };
    let mut member = member;

    remove_member(&team, &mut member, fallback).await?;

    toast::success("Member removed.")?;

    Ok(redirect!(super::teams::edit, &team))
}
