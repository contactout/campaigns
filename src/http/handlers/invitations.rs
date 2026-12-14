use serde::Serialize;

use crate::models::{Team, TeamInvitation};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationContext {
    pub code: String,
    pub team_name: String,
    /// The invited address. The login and sign-up forms show it in a read-only email field, and the
    /// server refuses any other email sent with this invitation.
    pub email: String,
}

/// The invitation named in a login or sign-up link, shown above the form while it's still valid...
pub async fn context(code: Option<&str>) -> laravel::Result<Option<InvitationContext>> {
    let Some(code) = code.filter(|code| !code.is_empty()) else {
        return Ok(None);
    };

    let Some(invitation) = TeamInvitation::query()
        .filter(TeamInvitation::code.eq(code) & TeamInvitation::is_valid())
        .first()
        .await?
    else {
        return Ok(None);
    };

    let Some(team) = Team::find(invitation.team_id).await? else {
        return Ok(None);
    };

    Ok(Some(InvitationContext {
        code: invitation.code,
        team_name: team.name,
        email: invitation.email,
    }))
}

/// The invited address of a still-valid invitation, when `code` names one. An unknown, expired,
/// accepted or no-longer-assignable invitation gives `None`, which leaves the form unrestricted.
pub async fn invited_email(code: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(code) = code.filter(|code| !code.is_empty()) else {
        return Ok(None);
    };

    Ok(TeamInvitation::query()
        .filter(TeamInvitation::code.eq(code) & TeamInvitation::is_valid())
        .first()
        .await?
        .map(|invitation| invitation.email))
}

/// The error a login or sign-up gets when it sends a valid invitation with another email: the form
/// locks the field, so this only happens when the request was changed by hand.
pub const EMAIL_MISMATCH: &str = "Use the email address this invitation was sent to.";
