use laravel::model::update;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::actions::contacts::create_contact_field;
use crate::http::params::FieldParam;
use crate::models::{ContactField, CurrentTeam, PlaceholderType, User};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
pub struct FieldInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[serde(rename = "type")]
    #[validate(required)]
    pub kind: PlaceholderType,
    #[validate(max_length(255))]
    pub fallback: Option<String>,
}

impl ValidatesRequest for FieldInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;
        let mut unique = Rule::unique(ContactField::name).filter(ContactField::team_id.eq(team.id));

        if request.route("field").is_some() {
            let field: FieldParam = request.model("field").await?;

            unique = unique.ignore(field.id);
        }

        Ok(rules.field("name", [unique]))
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<FieldInput>,
) -> laravel::Result<Redirect> {
    create_contact_field(&team, &user, &input.name, input.kind, input.fallback).await?;

    toast::success("Field created.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    Bound(FieldParam(field)): Bound<FieldParam>,
    Valid(input): Valid<FieldInput>,
) -> laravel::Result<Redirect> {
    let mut field = field.in_team(&team)?;

    update!(field {
        name: input.name,
        kind: input.kind,
        fallback: input.fallback,
    })
    .await?;

    toast::success("Field updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    Bound(FieldParam(field)): Bound<FieldParam>,
) -> laravel::Result<Redirect> {
    field.in_team(&team)?.delete().await?;

    toast::success("Field deleted.")?;

    Ok(Redirect::back())
}
