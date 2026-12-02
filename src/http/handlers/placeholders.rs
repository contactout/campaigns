use laravel::model::update;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::actions::templates::create_placeholder;
use crate::http::params::TemplateParam;
use crate::models::{CurrentTeam, EMAIL_TEMPLATE_MORPH, Placeholder, PlaceholderType};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
pub struct PlaceholderInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(255))]
    pub fallback: Option<String>,
    #[serde(rename = "type")]
    #[validate(required)]
    pub kind: PlaceholderType,
}

impl ValidatesRequest for PlaceholderInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    /// A placeholder name is unique within its template.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;
        let unique = Rule::unique(Placeholder::name);

        let unique = if request.route("placeholder").is_some() {
            let placeholder: Placeholder = request.model("placeholder").await?;

            unique
                .filter(
                    Placeholder::team_id.eq(team.id)
                        & Placeholder::owner_type.eq(placeholder.owner_type.clone())
                        & Placeholder::owner_id.eq(placeholder.owner_id),
                )
                .ignore(placeholder.id)
        } else {
            let template: TemplateParam = request.model("template").await?;

            unique.filter(
                Placeholder::team_id.eq(team.id)
                    & Placeholder::owner_type.eq(EMAIL_TEMPLATE_MORPH)
                    & Placeholder::owner_id.eq(template.id),
            )
        };

        Ok(rules.field("name", [unique]))
    }
}

pub async fn store(
    Bound(team): Bound<CurrentTeam>,
    Bound(TemplateParam(template)): Bound<TemplateParam>,
    Valid(input): Valid<PlaceholderInput>,
) -> laravel::Result<Redirect> {
    let template = template.in_team(&team)?;

    create_placeholder(&template, &input.name, input.fallback, input.kind).await?;

    toast::success("Placeholder created.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    placeholder: Placeholder,
    Valid(input): Valid<PlaceholderInput>,
) -> laravel::Result<Redirect> {
    let mut placeholder = placeholder.in_team(&team)?;

    update!(placeholder {
        name: input.name,
        fallback: input.fallback,
        kind: input.kind,
    })
    .await?;

    toast::success("Placeholder updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Bound(team): Bound<CurrentTeam>, placeholder: Placeholder) -> laravel::Result<Redirect> {
    placeholder.in_team(&team)?.delete().await?;

    toast::success("Placeholder deleted.")?;

    Ok(Redirect::back())
}
