use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{Rule, Rules, Sometimes, ValidatesRequest};
use serde_json::json;

use crate::actions::templates::{TemplateData, create_template, delete_template, update_template};
use crate::http::params::TemplateParam;
use crate::models::{CurrentTeam, EmailTemplate, Placeholder, TemplateFolder, User};
use crate::support::known_placeholders::KnownPlaceholders;
use crate::support::merge_fields;
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
pub struct TemplateInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(255))]
    pub subject: Option<String>,
    /// The New-template dialog creates a template from a name, subject and folder; its body is
    /// written on the template page, so a request without a body stores an empty one.
    pub body: Sometimes<String>,
    pub folder_id: Sometimes<Option<i64>>,
    pub is_draft: Sometimes<bool>,
}

impl ValidatesRequest for TemplateInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;
        let fields = merge_fields::for_team(team.id).await?;

        Ok(rules
            .field("subject", [Rule::custom(KnownPlaceholders::new(&fields, false, false))])
            .field("body", [Rule::custom(KnownPlaceholders::new(&fields, true, true))])
            .field(
                "folder_id",
                [Rule::exists(TemplateFolder::id).filter(TemplateFolder::team_id.eq(team.id))],
            ))
    }
}

impl TemplateInput {
    fn data(self) -> TemplateData {
        TemplateData {
            name: self.name,
            subject: self.subject,
            body: self.body.present().cloned().unwrap_or_default(),
            folder_id: self.folder_id.present().copied(),
            is_draft: self.is_draft.present().copied(),
        }
    }
}

pub async fn index(Bound(team): Bound<CurrentTeam>) -> laravel::Result<Page> {
    let templates = EmailTemplate::query()
        .filter(EmailTemplate::for_team(team.id))
        .order_by(EmailTemplate::updated_at.desc())
        .order_by(EmailTemplate::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|template| {
            json!({
                "id": template.id,
                "name": template.name,
                "subject": template.subject,
                "folder_id": template.folder_id,
                "is_draft": template.is_draft,
                "updated_at": template.updated_at,
            })
        })
        .collect::<Vec<_>>();

    let folders = TemplateFolder::query()
        .filter(TemplateFolder::for_team(team.id))
        .with_count(TemplateFolder::templates)
        .order_by(TemplateFolder::name)
        .get()
        .await?
        .into_iter()
        .map(|folder| {
            json!({
                "id": folder.id,
                "name": folder.name,
                "templates_count": folder.templates.count(),
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "templates/index",
        props! {
            templates,
            folders,
            can => json!({ "create": true }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<TemplateInput>,
) -> laravel::Result<Redirect> {
    let template = create_template(&team, &user, input.data()).await?;

    toast::success("Template created.")?;

    Ok(redirect!(show, team.slug.as_str(), &template))
}

pub async fn show(
    Bound(team): Bound<CurrentTeam>,
    Bound(TemplateParam(template)): Bound<TemplateParam>,
) -> laravel::Result<Page> {
    let template = template.in_team(&team)?;

    let placeholders = Placeholder::query()
        .filter(Placeholder::for_template(&template))
        .order_by(Placeholder::id)
        .get()
        .await?
        .into_iter()
        .map(|placeholder| {
            json!({
                "id": placeholder.id,
                "name": placeholder.name,
                "fallback": placeholder.fallback,
                "type": placeholder.kind.value(),
                "type_label": placeholder.kind.label(),
            })
        })
        .collect::<Vec<_>>();

    let folders = TemplateFolder::query()
        .filter(TemplateFolder::for_team(team.id))
        .order_by(TemplateFolder::name)
        .get()
        .await?
        .into_iter()
        .map(|folder| json!({ "id": folder.id, "name": folder.name }))
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "templates/show",
        props! {
            template => json!({
                "id": template.id,
                "name": template.name,
                "subject": template.subject,
                "body": template.body,
                "folder_id": template.folder_id,
                "is_draft": template.is_draft,
            }),
            availablePlaceholders => merge_fields::for_team(team.id).await?,
            placeholders,
            folders,
            can => json!({ "update": true, "delete": true }),
        },
    ))
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    Bound(TemplateParam(template)): Bound<TemplateParam>,
    Valid(input): Valid<TemplateInput>,
) -> laravel::Result<Redirect> {
    let mut template = template.in_team(&team)?;

    update_template(&mut template, input.data()).await?;

    toast::success("Template updated.")?;

    Ok(redirect!(show, team.slug.as_str(), &template))
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    Bound(TemplateParam(template)): Bound<TemplateParam>,
) -> laravel::Result<Redirect> {
    delete_template(template.in_team(&team)?).await?;

    toast::success("Template deleted.")?;

    Ok(redirect!(index, team.slug.as_str()))
}
