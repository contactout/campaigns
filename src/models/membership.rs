use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Team, TeamRole, User};

#[model(table = "team_members")]
pub struct Membership {
    pub id: i64,
    pub team_id: i64,
    pub user_id: i64,
    pub role: TeamRole,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
