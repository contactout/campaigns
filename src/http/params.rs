//! Route parameters whose names differ from their model's, which the PHP routes already used
//! (`{list}` for a contact list, `{template}` for an email template, and so on). Each wrapper finds
//! its record by primary key; handlers then check it with `TeamScoped::in_team`...
use std::ops::Deref;

use laravel::routing::RouteModel;

use crate::models::{
    CampaignStep, ContactField, ContactList, EmailTemplate, MailerConnection, TeamInvitation, TemplateFolder,
};

macro_rules! route_param {
    ($name:ident, $model:ty, $parameter:literal) => {
        #[derive(Clone, Debug)]
        pub struct $name(pub $model);

        impl Deref for $name {
            type Target = $model;

            fn deref(&self) -> &$model {
                &self.0
            }
        }

        impl RouteModel for $name {
            const PARAMETER: &'static str = $parameter;
            type Key = i64;

            async fn find(id: i64) -> laravel::Result<Option<Self>> {
                Ok(<$model>::find(id).await?.map($name))
            }
        }
    };
}

route_param!(FieldParam, ContactField, "field");
route_param!(ListParam, ContactList, "list");
route_param!(FolderParam, TemplateFolder, "folder");
route_param!(TemplateParam, EmailTemplate, "template");
route_param!(StepParam, CampaignStep, "step");
route_param!(MailerConnectionParam, MailerConnection, "mailerConnection");

/// A team invitation, found by its secret `code` rather than its id, so `/invitations/{invitation}`
/// links can't be guessed.
#[derive(Clone, Debug)]
pub struct InvitationParam(pub TeamInvitation);

impl Deref for InvitationParam {
    type Target = TeamInvitation;

    fn deref(&self) -> &TeamInvitation {
        &self.0
    }
}

impl RouteModel for InvitationParam {
    const PARAMETER: &'static str = "invitation";
    type Key = String;

    async fn find(code: String) -> laravel::Result<Option<Self>> {
        Ok(TeamInvitation::query()
            .filter(TeamInvitation::code.eq(code))
            .first()
            .await?
            .map(InvitationParam))
    }
}
