//! The notifications the application sends, as the PHP `App\Notifications` did.
use laravel::mail::{Address, Mailable};
use laravel::notification::ReceivesMail;
use laravel::prelude::*;

use crate::http::handlers::sessions;

/// Someone who isn't a user yet, reached only by the email address an invitation names.
pub struct Invitee {
    pub email: String,
}

impl ReceivesMail for Invitee {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::new(&self.email))
    }
}

/// The invitation email, whose button leads to the login page with the invitation attached, where
/// the invited person logs in or registers and then accepts or declines it from the dashboard.
#[derive(Mailable)]
#[mail(subject = "You've been invited to join {team_name}")]
pub struct TeamInvitationEmail {
    pub inviter_name: String,
    pub team_name: String,
    pub url: String,
}

pub struct TeamInvitationNotification {
    pub code: String,
    pub inviter_name: String,
    pub team_name: String,
}

#[laravel::notification]
impl TeamInvitationNotification {
    fn mail(&self, _invitee: &Invitee) -> laravel::Result<impl Mailable> {
        Ok(TeamInvitationEmail {
            inviter_name: self.inviter_name.clone(),
            team_name: self.team_name.clone(),
            url: route!(sessions::create, invitation = &self.code)?,
        })
    }
}
