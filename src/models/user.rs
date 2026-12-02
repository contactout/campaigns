use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Membership, Team, TeamPermission, TeamRole};

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub two_factor_secret: Option<String>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<String>,
    #[serde(skip)]
    pub two_factor_confirmed_at: Option<Timestamp>,
    pub current_team_id: Option<i64>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "current_team_id")]
    pub current_team: BelongsTo<Option<Team>>,
    #[has_many]
    pub memberships: HasMany<Membership>,
}

impl User {
    pub async fn team_role(&self, team: &Team) -> laravel::Result<Option<TeamRole>> {
        let membership = Membership::query()
            .filter(Membership::team_id.eq(team.id) & Membership::user_id.eq(self.id))
            .first()
            .await?;

        Ok(membership.map(|membership| membership.role))
    }

    pub async fn belongs_to_team(&self, team: &Team) -> laravel::Result<bool> {
        Ok(self.team_role(team).await?.is_some())
    }

    pub async fn has_team_permission(&self, team: &Team, permission: TeamPermission) -> laravel::Result<bool> {
        Ok(self
            .team_role(team)
            .await?
            .is_some_and(|role| role.has_permission(permission)))
    }

    pub fn is_current_team(&self, team: &Team) -> bool {
        self.current_team_id == Some(team.id)
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
