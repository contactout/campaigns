use laravel::db::Condition;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Membership, TeamInvitation};

#[model(route_key = "slug")]
pub struct Team {
    pub id: i64,
    pub name: String,
    pub slug: String,
    #[default]
    pub is_personal: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    #[serde(skip)]
    pub deleted_at: Option<Timestamp>,

    #[has_many]
    pub memberships: HasMany<Membership>,
    #[has_many]
    pub invitations: HasMany<TeamInvitation>,
}

impl Team {
    pub fn is_active() -> Condition {
        Team::deleted_at.is_null()
    }

    /// The slug for `name`, numbered past any slug that a team, deleted or not, already holds.
    pub async fn unique_slug(name: &str, excluding: Option<i64>) -> laravel::Result<String> {
        let base = name.slug();
        let mut query = Team::query().filter(Team::slug.eq(&base) | Team::slug.starts_with(format!("{base}-")));

        if let Some(id) = excluding {
            query = query.filter(Team::id.ne(id));
        }

        let existing: Vec<String> = query.pluck(Team::slug).await?;

        if existing.is_empty() {
            return Ok(base);
        }

        let highest = existing
            .iter()
            .filter_map(|slug| {
                if *slug == base {
                    return Some(0);
                }

                slug.strip_prefix(&format!("{base}-"))?.parse::<u64>().ok()
            })
            .max()
            .unwrap_or(0);

        Ok(format!("{base}-{}", highest + 1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "lowercase")]
pub enum TeamRole {
    Owner,
    Admin,
    Member,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TeamPermission {
    #[serde(rename = "team:update")]
    UpdateTeam,
    #[serde(rename = "team:delete")]
    DeleteTeam,
    #[serde(rename = "member:add")]
    AddMember,
    #[serde(rename = "member:update")]
    UpdateMember,
    #[serde(rename = "member:remove")]
    RemoveMember,
    #[serde(rename = "invitation:create")]
    CreateInvitation,
    #[serde(rename = "invitation:cancel")]
    CancelInvitation,
}

impl TeamRole {
    pub const ASSIGNABLE: [TeamRole; 2] = [TeamRole::Admin, TeamRole::Member];

    pub fn value(self) -> &'static str {
        match self {
            TeamRole::Owner => "owner",
            TeamRole::Admin => "admin",
            TeamRole::Member => "member",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TeamRole::Owner => "Owner",
            TeamRole::Admin => "Admin",
            TeamRole::Member => "Member",
        }
    }

    pub fn level(self) -> u8 {
        match self {
            TeamRole::Owner => 3,
            TeamRole::Admin => 2,
            TeamRole::Member => 1,
        }
    }

    pub fn is_at_least(self, role: TeamRole) -> bool {
        self.level() >= role.level()
    }

    pub fn is_assignable(self) -> bool {
        self != TeamRole::Owner
    }

    pub fn has_permission(self, permission: TeamPermission) -> bool {
        use TeamPermission::*;

        match self {
            TeamRole::Owner => true,
            TeamRole::Admin => matches!(permission, UpdateTeam | CreateInvitation | CancelInvitation),
            TeamRole::Member => false,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamPermissions {
    pub can_update_team: bool,
    pub can_delete_team: bool,
    pub can_add_member: bool,
    pub can_update_member: bool,
    pub can_remove_member: bool,
    pub can_create_invitation: bool,
    pub can_cancel_invitation: bool,
}

impl TeamPermissions {
    pub fn for_role(role: Option<TeamRole>) -> Self {
        let can = |permission| role.is_some_and(|role| role.has_permission(permission));

        Self {
            can_update_team: can(TeamPermission::UpdateTeam),
            can_delete_team: can(TeamPermission::DeleteTeam),
            can_add_member: can(TeamPermission::AddMember),
            can_update_member: can(TeamPermission::UpdateMember),
            can_remove_member: can(TeamPermission::RemoveMember),
            can_create_invitation: can(TeamPermission::CreateInvitation),
            can_cancel_invitation: can(TeamPermission::CancelInvitation),
        }
    }
}

#[factory(Team)]
pub struct TeamFactory;

impl TeamFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Team> {
        create!(Team {
            name: fake.company(),
            slug: fake.unique().slug(),
        })
    }
}

/// The team named by the `{current_team}` prefix of every team page, found by slug, leaving out
/// deleted teams. Handlers take it as `Bound(team): Bound<CurrentTeam>`...
#[derive(Clone, Debug)]
pub struct CurrentTeam(pub Team);

impl std::ops::Deref for CurrentTeam {
    type Target = Team;

    fn deref(&self) -> &Team {
        &self.0
    }
}

impl laravel::routing::RouteModel for CurrentTeam {
    const PARAMETER: &'static str = "current_team";
    type Key = String;

    async fn find(slug: String) -> laravel::Result<Option<Self>> {
        Ok(Team::query()
            .filter(Team::slug.eq(slug) & Team::is_active())
            .first()
            .await?
            .map(CurrentTeam))
    }
}
