use serde::Serialize;

use crate::models::{Team, TeamInvitation};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationContext {
    pub code: String,
    pub team_name: String,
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
    }))
}
