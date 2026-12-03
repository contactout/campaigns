use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::validation::{Rule, Rules, Sometimes, ValidatesRequest};

use crate::actions::contacts::{
    attach_contacts_to_list, clear_other_default_contact_lists, create_contact_list, delete_contact_list,
};
use crate::http::params::ListParam;
use crate::models::{Contact, ContactListMember, CurrentTeam, User};
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
#[validate(authenticated)]
pub struct ListInput {
    #[validate(required, max_length(255))]
    pub name: String,
    pub is_default: Sometimes<bool>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Bound(team): Bound<CurrentTeam>,
    Valid(input): Valid<ListInput>,
) -> laravel::Result<Redirect> {
    let is_default = input.is_default.present().copied().unwrap_or(false);

    create_contact_list(&team, &user, &input.name, is_default).await?;

    toast::success("List created.")?;

    Ok(redirect!(super::contacts::index, team.slug.as_str()))
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    Bound(ListParam(list)): Bound<ListParam>,
    Valid(input): Valid<ListInput>,
) -> laravel::Result<Redirect> {
    let mut list = list.in_team(&team)?;
    let (team_id, list_id) = (team.id, list.id);
    let mut update = list.update().name(input.name);

    if let Some(is_default) = input.is_default.present() {
        if *is_default {
            clear_other_default_contact_lists(team_id, Some(list_id)).await?;
        }

        update = update.is_default(*is_default);
    }

    update.await?;

    toast::success("List updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    Bound(ListParam(list)): Bound<ListParam>,
) -> laravel::Result<Redirect> {
    delete_contact_list(list.in_team(&team)?).await?;

    toast::success("List deleted.")?;

    Ok(Redirect::back())
}

#[laravel::input]
pub struct AttachInput {
    #[validate(required)]
    pub contacts: Vec<i64>,
}

impl ValidatesRequest for AttachInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;

        Ok(rules.each_value(
            "contacts",
            [Rule::exists(Contact::id).filter(Contact::for_team(team.id))],
        ))
    }
}

pub async fn attach_contacts(
    Bound(team): Bound<CurrentTeam>,
    Bound(ListParam(list)): Bound<ListParam>,
    Valid(input): Valid<AttachInput>,
) -> laravel::Result<Redirect> {
    let list = list.in_team(&team)?;

    attach_contacts_to_list(&list, &input.contacts).await?;

    toast::success("Contacts added to list.")?;

    Ok(Redirect::back())
}

pub async fn detach_contact(
    Bound(team): Bound<CurrentTeam>,
    Bound(ListParam(list)): Bound<ListParam>,
    contact: Contact,
) -> laravel::Result<Redirect> {
    let list = list.in_team(&team)?;
    let contact = contact.in_team(&team)?;

    ContactListMember::query()
        .filter(ContactListMember::contact_list_id.eq(list.id) & ContactListMember::contact_id.eq(contact.id))
        .delete()
        .await?;

    toast::success("Contact removed from list.")?;

    Ok(Redirect::back())
}
