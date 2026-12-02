use laravel::config::Section;

use crate::models::{TeamInvitation, User};

#[derive(Debug, Clone, Section)]
pub struct Registration {
    #[env("REGISTRATION_ENABLED")]
    pub enabled: Option<bool>,
}

/// Anyone may register while registration is enabled, and the first user always may...
pub async fn is_open() -> laravel::Result<bool> {
    let enabled = laravel::config().section::<Registration>().enabled.unwrap_or(true);

    Ok(enabled || !User::query().exists().await?)
}

/// Whether a registration may go ahead, which a valid invitation for the email allows even when
/// registration is closed...
pub async fn allows(invitation_code: Option<&str>, email: Option<&str>) -> laravel::Result<bool> {
    if is_open().await? {
        return Ok(true);
    }

    let Some(code) = invitation_code.filter(|code| !code.is_empty()) else {
        return Ok(false);
    };

    let invitation = TeamInvitation::query()
        .filter(TeamInvitation::code.eq(code) & TeamInvitation::is_valid())
        .first()
        .await?;

    Ok(invitation.is_some_and(|invitation| {
        email.is_none_or(|email| invitation.email.eq_ignore_ascii_case(email))
    }))
}
