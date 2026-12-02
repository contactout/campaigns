use laravel::model::create;
use laravel::notification;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::str;
use laravel::time::ToSpan;
use laravel::validation::{Field, Rule, RuleError, Rules, ValidatesRequest, ValidationRule, invalid};

use crate::actions::teams::accept_invitation;
use crate::http::handlers::{dashboard, teams};
use crate::http::params::InvitationParam;
use crate::models::{Membership, Team, TeamInvitation, TeamPermission, TeamRole, User};
use crate::notifications::{Invitee, TeamInvitationNotification};
use crate::support::toast;

/// An email that already belongs to a member, or that already has a pending invitation, can't be
/// invited again.
struct UniqueInvitation {
    team_id: i64,
}

impl ValidationRule for UniqueInvitation {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(email) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };
        let email = email.to_lowercase();

        let members = Membership::query()
            .filter(Membership::team_id.eq(self.team_id))
            .with(Membership::user)
            .get()
            .await?;

        if members
            .iter()
            .any(|membership| membership.user.email.to_lowercase() == email)
        {
            return Err(field.reject("This user is already a member of the team."));
        }

        let pending = TeamInvitation::query()
            .filter(TeamInvitation::team_id.eq(self.team_id) & TeamInvitation::is_valid())
            .get()
            .await?;

        if pending
            .iter()
            .any(|invitation| invitation.email.to_lowercase() == email)
        {
            return Err(field.reject("An invitation has already been sent to this email address."));
        }

        Ok(())
    }
}

#[laravel::input]
pub struct InvitationInput {
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, one_of("admin", "member"))]
    pub role: TeamRole,
}

impl ValidatesRequest for InvitationInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: Team = request.model("team").await?;

        Ok(rules.field("email", [Rule::custom(UniqueInvitation { team_id: team.id })]))
    }
}

/// Accepting or declining needs an invitation that is still open and was sent to the signed-in
/// user's email address.
#[laravel::input]
#[validate(authenticated)]
pub struct RespondInput {}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<Team>,
    Valid(input): Valid<InvitationInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        user.has_team_permission(&team, TeamPermission::CreateInvitation)
            .await?,
        403,
    )?;

    let invitation = create!(TeamInvitation {
        code: str::random(64),
        team_id: team.id,
        email: &input.email,
        role: input.role,
        invited_by: user.id,
        expires_at: Some(laravel::now() + 3.days()),
    })
    .await?;

    notification::to(&Invitee {
        email: invitation.email.clone(),
    })
    .queue(TeamInvitationNotification {
        code: invitation.code.clone(),
        inviter_name: user.name.clone(),
        team_name: team.name.clone(),
    })
    .await?;

    toast::success("Invitation sent.")?;

    Ok(redirect!(teams::edit, &team))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<Team>,
    Bound(InvitationParam(invitation)): Bound<InvitationParam>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(invitation.team_id == team.id, 404)?;
    laravel::abort_unless(
        user.has_team_permission(&team, TeamPermission::CancelInvitation)
            .await?,
        403,
    )?;

    invitation.delete().await?;

    toast::success("Invitation cancelled.")?;

    Ok(redirect!(teams::edit, &team))
}

/// Why `user` can't respond to `invitation`, if they can't.
fn rejection(user: &User, invitation: &TeamInvitation, require_assignable_role: bool) -> Option<&'static str> {
    if invitation.accepted_at.is_some() {
        return Some("This invitation has already been accepted.");
    }

    if invitation.is_expired() {
        return Some("This invitation has expired.");
    }

    if !invitation.email.eq_ignore_ascii_case(&user.email) {
        return Some("This invitation was sent to a different email address.");
    }

    if require_assignable_role && !invitation.role.is_assignable() {
        return Some(
            "This invitation grants a role that can no longer be assigned. Ask the team for a new invitation.",
        );
    }

    None
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    Bound(InvitationParam(invitation)): Bound<InvitationParam>,
    Valid(_): Valid<RespondInput>,
) -> laravel::Result<Redirect> {
    if let Some(reason) = rejection(&user, &invitation, true) {
        invalid!(invitation => reason);
    }

    let (mut user, mut invitation) = (user, invitation);

    accept_invitation(&mut user, &mut invitation).await?;

    toast::success("Invitation accepted.")?;

    Ok(redirect!(dashboard::home))
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    Bound(InvitationParam(invitation)): Bound<InvitationParam>,
    Valid(_): Valid<RespondInput>,
) -> laravel::Result<Redirect> {
    if let Some(reason) = rejection(&user, &invitation, false) {
        invalid!(invitation => reason);
    }

    invitation.delete().await?;

    toast::success("Invitation declined.")?;

    Ok(redirect!(dashboard::home))
}
