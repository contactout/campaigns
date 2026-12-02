use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::Sometimes;
use serde_json::json;

use crate::actions::templates::{create_signature, update_signature};
use crate::models::{CurrentTeam, Signature, User};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
#[validate(authenticated)]
pub struct SignatureInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required)]
    pub body: String,
    pub is_default: Sometimes<bool>,
}

pub async fn index(Bound(team): Bound<CurrentTeam>) -> laravel::Result<Page> {
    let signatures = Signature::query()
        .filter(Signature::for_team(team.id))
        .order_by(Signature::is_default.desc())
        .order_by(Signature::name)
        .get()
        .await?
        .into_iter()
        .map(|signature| {
            json!({
                "id": signature.id,
                "name": signature.name,
                "body": signature.body,
                "is_default": signature.is_default,
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "signatures/index",
        props! {
            signatures,
            can => json!({ "create": true }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<SignatureInput>,
) -> laravel::Result<Redirect> {
    let is_default = input.is_default.present().copied().unwrap_or(false);

    create_signature(&team, &user, &input.name, &input.body, is_default).await?;

    toast::success("Signature created.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    signature: Signature,
    Valid(input): Valid<SignatureInput>,
) -> laravel::Result<Redirect> {
    let mut signature = signature.in_team(&team)?;

    update_signature(
        &mut signature,
        input.name,
        input.body,
        input.is_default.present().copied(),
    )
    .await?;

    toast::success("Signature updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Bound(team): Bound<CurrentTeam>, signature: Signature) -> laravel::Result<Redirect> {
    signature.in_team(&team)?.delete().await?;

    toast::success("Signature deleted.")?;

    Ok(Redirect::back())
}
