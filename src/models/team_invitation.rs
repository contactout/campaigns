use laravel::db::Condition;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Team, TeamRole, User};

#[model(route_key = "code")]
pub struct TeamInvitation {
    pub id: i64,
    pub code: String,
    pub team_id: i64,
    pub email: String,
    pub role: TeamRole,
    pub invited_by: i64,
    pub expires_at: Option<Timestamp>,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to(foreign_key = "invited_by")]
    pub inviter: BelongsTo<User>,
}

impl TeamInvitation {
    pub fn is_valid() -> Condition {
        TeamInvitation::accepted_at.is_null()
            & TeamInvitation::role.is_in(TeamRole::ASSIGNABLE)
            & (TeamInvitation::expires_at.is_null() | TeamInvitation::expires_at.ge(laravel::now()))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at < laravel::now().timestamp())
    }

    pub fn is_pending(&self) -> bool {
        self.accepted_at.is_none() && !self.is_expired()
    }
}
