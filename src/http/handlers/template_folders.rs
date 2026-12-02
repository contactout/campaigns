use laravel::prelude::*;
use laravel::routing::Bound;

use crate::actions::templates::{create_template_folder, delete_template_folder};
use crate::http::params::FolderParam;
use crate::models::{CurrentTeam, User};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
#[validate(authenticated)]
pub struct FolderInput {
    #[validate(required, max_length(255))]
    pub name: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<FolderInput>,
) -> laravel::Result<Redirect> {
    create_template_folder(&team, &user, &input.name).await?;

    toast::success("Folder created.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    Bound(FolderParam(folder)): Bound<FolderParam>,
    Valid(input): Valid<FolderInput>,
) -> laravel::Result<Redirect> {
    let mut folder = folder.in_team(&team)?;

    folder.update().name(input.name).await?;

    toast::success("Folder updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    Bound(FolderParam(folder)): Bound<FolderParam>,
) -> laravel::Result<Redirect> {
    delete_template_folder(folder.in_team(&team)?).await?;

    toast::success("Folder deleted.")?;

    Ok(Redirect::back())
}
