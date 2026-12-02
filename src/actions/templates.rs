//! The template, folder, signature and placeholder actions the handlers share, as the PHP
//! `Actions/Templates` did.
use laravel::db;
use laravel::model::create;

use crate::models::{
    EMAIL_TEMPLATE_MORPH, EmailTemplate, Placeholder, PlaceholderType, Signature, Team, TemplateFolder, User,
};

/// What the template forms submit. `folder_id` and `is_draft` are `None` when the request left them
/// out, which an update takes to mean "keep the current value".
#[derive(Clone, Debug, Default)]
pub struct TemplateData {
    pub name: String,
    pub subject: Option<String>,
    pub body: String,
    pub folder_id: Option<Option<i64>>,
    pub is_draft: Option<bool>,
}

pub async fn create_template(team: &Team, user: &User, data: TemplateData) -> laravel::Result<EmailTemplate> {
    create!(EmailTemplate {
        team_id: team.id,
        user_id: Some(user.id),
        folder_id: data.folder_id.flatten(),
        name: data.name,
        subject: data.subject.unwrap_or_default(),
        body: data.body,
        is_draft: data.is_draft.unwrap_or(false),
    })
    .await
}

pub async fn update_template(template: &mut EmailTemplate, data: TemplateData) -> laravel::Result<()> {
    let mut update = template
        .update()
        .name(data.name)
        .subject(data.subject.unwrap_or_default())
        .body(data.body);

    if let Some(folder_id) = data.folder_id {
        update = update.folder_id(folder_id);
    }

    if let Some(is_draft) = data.is_draft {
        update = update.is_draft(is_draft);
    }

    update.await?;

    Ok(())
}

/// Deletes the template with its placeholders.
pub async fn delete_template(template: EmailTemplate) -> laravel::Result<()> {
    db::transaction(async |_| {
        Placeholder::query()
            .filter(Placeholder::for_template(&template))
            .delete()
            .await?;

        template.clone().delete().await?;

        Ok(())
    })
    .await
}

pub async fn create_template_folder(team: &Team, user: &User, name: &str) -> laravel::Result<TemplateFolder> {
    create!(TemplateFolder {
        team_id: team.id,
        user_id: Some(user.id),
        name,
    })
    .await
}

/// Deletes the folder and keeps its templates, which become unfiled.
pub async fn delete_template_folder(folder: TemplateFolder) -> laravel::Result<()> {
    db::transaction(async |_| {
        EmailTemplate::query()
            .filter(EmailTemplate::folder_id.eq(folder.id))
            .update()
            .folder_id(None::<i64>)
            .await?;

        folder.clone().delete().await?;

        Ok(())
    })
    .await
}

/// Makes the saved signature the team's only default when it is one.
async fn clear_other_defaults(team_id: i64, keep: Option<i64>) -> laravel::Result<()> {
    let mut condition = Signature::team_id.eq(team_id) & Signature::is_default.eq(true);

    if let Some(keep) = keep {
        condition &= Signature::id.ne(keep);
    }

    Signature::query().filter(condition).update().is_default(false).await?;

    Ok(())
}

pub async fn create_signature(
    team: &Team,
    user: &User,
    name: &str,
    body: &str,
    is_default: bool,
) -> laravel::Result<Signature> {
    db::transaction(async |_| {
        if is_default {
            clear_other_defaults(team.id, None).await?;
        }

        create!(Signature {
            team_id: team.id,
            user_id: Some(user.id),
            name,
            body,
            is_default,
        })
        .await
    })
    .await
}

pub async fn update_signature(
    signature: &mut Signature,
    name: String,
    body: String,
    is_default: Option<bool>,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        if is_default == Some(true) {
            clear_other_defaults(signature.team_id, Some(signature.id)).await?;
        }

        let mut update = signature.update().name(name.clone()).body(body.clone());

        if let Some(is_default) = is_default {
            update = update.is_default(is_default);
        }

        update.await?;

        Ok(())
    })
    .await
}

pub async fn create_placeholder(
    template: &EmailTemplate,
    name: &str,
    fallback: Option<String>,
    kind: PlaceholderType,
) -> laravel::Result<Placeholder> {
    create!(Placeholder {
        team_id: template.team_id,
        owner_type: EMAIL_TEMPLATE_MORPH,
        owner_id: template.id,
        name,
        fallback,
        kind,
    })
    .await
}
