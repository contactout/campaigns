use std::collections::HashMap;

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, Rule, Rules, ValidatesRequest};

use crate::actions::contact_imports::start_contact_import;
use crate::models::{ContactField, ContactImportDuplicateAction, ContactList, CurrentTeam, User};
use crate::support::toast;

#[laravel::input]
pub struct ImportInput {
    #[validate(required, extensions("csv", "txt"), max_kilobytes(10240))]
    pub file: UploadedFile,
    #[validate(required)]
    pub columns: Vec<Option<String>>,
    #[validate(required)]
    pub duplicate_action: ContactImportDuplicateAction,
    pub list_id: Option<i64>,
}

impl ValidatesRequest for ImportInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;

        Ok(rules
            .each_value(
                "columns",
                [Rule::regex(r"\A(name|email|new|field:\d+)\z").expect("a valid pattern")],
            )
            .field(
                "list_id",
                [Rule::exists(ContactList::id).filter(ContactList::team_id.eq(team.id))],
            ))
    }
}

impl ImportInput {
    /// The checks on the column mapping that need the whole mapping and the team's fields.
    async fn check_mapping(&self, team: &CurrentTeam) -> laravel::Result<()> {
        let mut errors = InvalidInput::new();
        let mut targets: HashMap<&str, usize> = HashMap::new();

        for target in self.columns.iter().flatten().filter(|target| *target != "new") {
            *targets.entry(target.as_str()).or_default() += 1;
        }

        if targets.get("email").copied().unwrap_or(0) != 1 {
            errors.add("columns", "Map exactly one column to Email.");
        }

        if targets.get("name").copied().unwrap_or(0) > 1 {
            errors.add("columns", "Map at most one column to Name.");
        }

        let field_targets: Vec<(&str, usize)> = targets
            .iter()
            .filter(|(target, _)| target.starts_with("field:"))
            .map(|(target, count)| (*target, *count))
            .collect();

        if field_targets.iter().any(|(_, count)| *count > 1) {
            errors.add("columns", "Map each contact field to at most one column.");
        }

        let field_ids: Vec<i64> = field_targets
            .iter()
            .filter_map(|(target, _)| target.strip_prefix("field:")?.parse().ok())
            .collect();
        let owned = ContactField::query()
            .filter(ContactField::for_team(team.id) & ContactField::id.is_in(field_ids.clone()))
            .count()
            .await?;

        if owned as usize != field_targets.len() {
            errors.add("columns", "One or more mapped contact fields do not exist.");
        }

        if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<ImportInput>,
) -> laravel::Result<Redirect> {
    input.check_mapping(&team).await?;

    start_contact_import(
        &team,
        &user,
        &input.file,
        &input.columns,
        input.duplicate_action,
        input.list_id,
    )
    .await?;

    toast::success("Import started.")?;

    Ok(redirect!(super::contacts::index, team.slug.as_str()))
}
