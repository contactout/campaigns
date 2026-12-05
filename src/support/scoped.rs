//! Every team-owned record a handler binds from the URL must belong to the `{current_team}` in the
//! same URL, as the PHP controllers checked with `Model::forTeam($team->id)->findOrFail(...)`. A
//! record of another team answers `404`, so the URL never reveals that it exists...
use crate::models::{
    Campaign, Contact, ContactField, ContactList, EmailTemplate, MailerConnection, Placeholder, Signature, Team,
    TemplateFolder,
};

pub trait TeamScoped {
    fn owning_team_id(&self) -> i64;

    fn is_deleted(&self) -> bool {
        false
    }

    /// The record itself when it belongs to `team` and hasn't been deleted, `404` otherwise.
    fn in_team(self, team: &Team) -> laravel::Result<Self>
    where
        Self: Sized,
    {
        if self.owning_team_id() != team.id || self.is_deleted() {
            return Err(laravel::abort(404));
        }

        Ok(self)
    }
}

macro_rules! team_scoped {
    ($($model:ty),* $(,)?) => {
        $(impl TeamScoped for $model {
            fn owning_team_id(&self) -> i64 {
                self.team_id
            }
        })*
    };
}

team_scoped!(
    Campaign,
    ContactField,
    ContactList,
    EmailTemplate,
    MailerConnection,
    Placeholder,
    Signature,
    TemplateFolder
);

impl TeamScoped for Contact {
    fn owning_team_id(&self) -> i64 {
        self.team_id
    }

    fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}
