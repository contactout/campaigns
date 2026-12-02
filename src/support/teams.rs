use serde::Serialize;

use crate::models::{Membership, Team, User};

/// A team as the frontend's team switcher and settings pages see it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserTeam {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub is_personal: bool,
    pub role: Option<&'static str>,
    pub role_label: Option<&'static str>,
    pub is_current: bool,
}

impl UserTeam {
    pub async fn for_user(user: &User, team: &Team) -> laravel::Result<Self> {
        let role = user.team_role(team).await?;

        Ok(Self {
            id: team.id,
            name: team.name.clone(),
            slug: team.slug.clone(),
            is_personal: team.is_personal,
            role: role.map(|role| role.value()),
            role_label: role.map(|role| role.label()),
            is_current: user.is_current_team(team),
        })
    }

    pub async fn all_for(user: &User) -> laravel::Result<Vec<Self>> {
        let memberships = Membership::query()
            .filter(Membership::user_id.eq(user.id))
            .with(Membership::team)
            .get()
            .await?;

        Ok(memberships
            .into_iter()
            .filter_map(|membership| {
                let team: &Team = &membership.team;

                team.deleted_at.is_none().then(|| Self {
                    id: team.id,
                    name: team.name.clone(),
                    slug: team.slug.clone(),
                    is_personal: team.is_personal,
                    role: Some(membership.role.value()),
                    role_label: Some(membership.role.label()),
                    is_current: user.current_team_id == Some(team.id),
                })
            })
            .collect())
    }
}
