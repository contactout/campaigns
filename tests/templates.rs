mod support;

use app::models::{
    ContactField, EMAIL_TEMPLATE_MORPH, EmailTemplate, Placeholder, PlaceholderType, Signature, Team, TemplateFolder,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

fn url(team: &Team, path: &str) -> String {
    format!("/{}/{path}", team.slug)
}

async fn template(team: &Team, name: &str) -> laravel::Result<EmailTemplate> {
    create!(EmailTemplate {
        team_id: team.id,
        name: name,
        body: "Body",
    })
    .await
}

async fn folder(team: &Team, name: &str) -> laravel::Result<TemplateFolder> {
    create!(TemplateFolder {
        team_id: team.id,
        name: name
    })
    .await
}

async fn signature(team: &Team, name: &str, is_default: bool) -> laravel::Result<Signature> {
    create!(Signature {
        team_id: team.id,
        name: name,
        body: "Best regards",
        is_default: is_default,
    })
    .await
}

async fn placeholder(template: &EmailTemplate, name: &str) -> laravel::Result<Placeholder> {
    create!(Placeholder {
        team_id: template.team_id,
        owner_type: EMAIL_TEMPLATE_MORPH,
        owner_id: template.id,
        name: name,
        kind: PlaceholderType::Text,
    })
    .await
}

async fn contact_field(team: &Team, name: &str) -> laravel::Result<ContactField> {
    create!(ContactField {
        team_id: team.id,
        name: name
    })
    .await
}

fn toast(message: &str) -> serde_json::Value {
    json!({ "type": "success", "message": message })
}

#[laravel::test]
async fn guests_and_non_members_cannot_open_templates(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;

    app.get(url(&team, "templates")).await.assert_redirect_to("/login");
    app.get(url(&team, "templates"))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get(url(&team, "signatures"))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post(url(&team, "folders"))
        .acting_as(&user)
        .form([("name", "Outreach")])
        .await
        .assert_forbidden();
    app.post(url(&team, "signatures"))
        .acting_as(&user)
        .form([("name", "Work"), ("body", "Regards")])
        .await
        .assert_forbidden();

    let template = template(&team, "Welcome").await?;

    app.post(url(&team, &format!("templates/{}/placeholders", template.id)))
        .acting_as(&user)
        .form([("name", "first_name"), ("type", "Text")])
        .await
        .assert_forbidden();

    app.assert_database_empty("template_folders").await;
    app.assert_database_empty("signatures").await;
    app.assert_database_empty("placeholders").await;

    Ok(())
}

#[laravel::test]
async fn members_list_only_their_teams_templates_and_folders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let outreach = folder(&team, "Outreach").await?;

    create!(EmailTemplate {
        team_id: team.id,
        folder_id: Some(outreach.id),
        name: "Welcome",
        subject: "Hello",
        body: "Body",
    })
    .await?;
    template(&other, "Hidden").await?;
    folder(&other, "Hidden folder").await?;

    app.get(url(&team, "templates"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("templates/index")
        .has_count("templates", 1)
        .equals("templates.0.name", "Welcome")
        .equals("templates.0.subject", "Hello")
        .equals("templates.0.folder_id", outreach.id)
        .equals("templates.0.is_draft", false)
        .has_count("folders", 1)
        .equals("folders.0.name", "Outreach")
        .equals("folders.0.templates_count", 1)
        .equals("can.create", true);

    Ok(())
}

#[laravel::test]
async fn members_create_a_template(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let folder = folder(&team, "Outreach").await?;
    let folder_id = folder.id.to_string();

    let response = app
        .post(url(&team, "templates"))
        .acting_as(&user)
        .form([
            ("name", "Welcome"),
            ("subject", "Hello there"),
            ("body", "Hi {{name}}"),
            ("folder_id", folder_id.as_str()),
        ])
        .await;

    let template = EmailTemplate::query()
        .filter(EmailTemplate::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    response.assert_redirect_to(url(&team, &format!("templates/{}", template.id)));

    assert_eq!(template.user_id, Some(user.id));
    assert_eq!(template.subject, "Hello there");
    assert!(!template.is_draft);
    assert_eq!(template.folder_id, Some(folder.id));

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .form([("name", "Second"), ("body", "Body")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("templates/show")
        .flash("toast", toast("Template created."));

    Ok(())
}

#[laravel::test]
async fn the_new_template_dialog_creates_a_template_without_a_body(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    // The New-template dialog posts a name, subject and folder only: the body is written on the
    // template page it redirects to.
    let response = app
        .post(url(&team, "templates"))
        .acting_as(&user)
        .form([("name", "Welcome"), ("subject", "Hello there")])
        .await;

    let template = EmailTemplate::query()
        .filter(EmailTemplate::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    response.assert_redirect_to(url(&team, &format!("templates/{}", template.id)));
    assert_eq!(template.body, "");

    Ok(())
}

#[laravel::test]
async fn a_template_cannot_be_filed_in_another_teams_folder(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = folder(&other, "Theirs").await?;
    let foreign_id = foreign.id.to_string();

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([
            ("name", "Welcome"),
            ("body", "Body"),
            ("folder_id", foreign_id.as_str()),
        ])
        .await
        .assert_invalid(&["folder_id"]);

    app.assert_database_empty("email_templates").await;

    Ok(())
}

#[laravel::test]
async fn members_view_a_template_with_its_placeholders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let template = template(&team, "Welcome").await?;

    create!(Placeholder {
        team_id: team.id,
        owner_type: EMAIL_TEMPLATE_MORPH,
        owner_id: template.id,
        name: "first_name",
        fallback: Some("there".to_owned()),
        kind: PlaceholderType::Text,
    })
    .await?;

    app.get(url(&team, &format!("templates/{}", template.id)))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("templates/show")
        .equals("template.id", template.id)
        .equals("template.name", "Welcome")
        .has_count("placeholders", 1)
        .equals("placeholders.0.name", "first_name")
        .equals("placeholders.0.fallback", "there")
        .equals("placeholders.0.type", "Text")
        .equals("placeholders.0.type_label", "Text")
        .has("folders")
        .has("availablePlaceholders")
        .equals("can.update", true)
        .equals("can.delete", true);

    Ok(())
}

#[laravel::test]
async fn members_update_a_template(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let template = template(&team, "Old name").await?;
    let folder = folder(&team, "Outreach").await?;
    let folder_id = folder.id.to_string();
    let path = url(&team, &format!("templates/{}", template.id));

    app.patch(&path)
        .acting_as(&user)
        .form([
            ("name", "New name"),
            ("subject", "New subject"),
            ("body", "New body"),
            ("folder_id", folder_id.as_str()),
            ("is_draft", "1"),
        ])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("templates/show")
        .flash("toast", toast("Template updated."));

    let updated = EmailTemplate::find_or_fail(template.id).await?;

    assert_eq!(updated.name, "New name");
    assert_eq!(updated.subject, "New subject");
    assert_eq!(updated.body, "New body");
    assert_eq!(updated.folder_id, Some(folder.id));
    assert!(updated.is_draft);

    // A request that leaves out folder_id and is_draft keeps them; sending a blank folder unfiles it.
    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Kept"), ("body", "New body")])
        .await
        .assert_redirect();

    let kept = EmailTemplate::find_or_fail(template.id).await?;

    assert_eq!(kept.folder_id, Some(folder.id));
    assert!(kept.is_draft);
    assert_eq!(kept.subject, "");

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Kept"), ("body", "New body"), ("folder_id", "")])
        .await
        .assert_redirect();

    assert_eq!(EmailTemplate::find_or_fail(template.id).await?.folder_id, None);

    Ok(())
}

#[laravel::test]
async fn members_delete_a_template_and_its_placeholders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let template = template(&team, "Welcome").await?;
    let kept = self::template(&team, "Other").await?;

    placeholder(&template, "first_name").await?;
    placeholder(&kept, "first_name").await?;

    app.delete(url(&team, &format!("templates/{}", template.id)))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("templates/index")
        .flash("toast", toast("Template deleted."));

    app.assert_database_missing("email_templates", json!({ "id": template.id }))
        .await;
    app.assert_database_missing("placeholders", json!({ "owner_id": template.id }))
        .await;
    app.assert_database_has("placeholders", json!({ "owner_id": kept.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_template_from_another_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = template(&other, "Theirs").await?;
    let path = url(&team, &format!("templates/{}", foreign.id));

    app.get(&path).acting_as(&user).await.assert_not_found();
    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Hijacked"), ("body", "Body")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&user).await.assert_not_found();
    app.post(format!("{path}/placeholders"))
        .acting_as(&user)
        .form([("name", "first_name"), ("type", "Text")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn members_manage_folders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.post(url(&team, "folders"))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([("name", "Outreach")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Folder created."));

    let outreach = TemplateFolder::query()
        .filter(TemplateFolder::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    assert_eq!(outreach.user_id, Some(user.id));

    app.patch(url(&team, &format!("folders/{}", outreach.id)))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([("name", "Renamed")])
        .await
        .assert_redirect();

    assert_eq!(TemplateFolder::find_or_fail(outreach.id).await?.name, "Renamed");

    app.post(url(&team, "folders"))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    let filed = create!(EmailTemplate {
        team_id: team.id,
        folder_id: Some(outreach.id),
        name: "Welcome",
        body: "Body",
    })
    .await?;

    app.delete(url(&team, &format!("folders/{}", outreach.id)))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .await
        .assert_redirect();

    app.assert_database_missing("template_folders", json!({ "id": outreach.id }))
        .await;

    assert_eq!(EmailTemplate::find_or_fail(filed.id).await?.folder_id, None);

    Ok(())
}

#[laravel::test]
async fn a_folder_from_another_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = folder(&other, "Theirs").await?;
    let path = url(&team, &format!("folders/{}", foreign.id));

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Hijacked")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn members_create_and_list_signatures(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;

    app.post(url(&team, "signatures"))
        .acting_as(&user)
        .from(&url(&team, "signatures"))
        .form([("name", "Work"), ("body", "Best regards"), ("is_default", "1")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Signature created."));

    app.assert_database_has(
        "signatures",
        json!({ "team_id": team.id, "user_id": user.id, "name": "Work", "is_default": true }),
    )
    .await;

    signature(&other, "Hidden", false).await?;
    signature(&team, "Another", false).await?;

    app.get(url(&team, "signatures"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("signatures/index")
        .has_count("signatures", 2)
        .equals("signatures.0.name", "Work")
        .equals("signatures.0.is_default", true)
        .equals("signatures.1.name", "Another")
        .equals("can.create", true);

    Ok(())
}

#[laravel::test]
async fn members_update_and_delete_signatures(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let signature = signature(&team, "Old name", false).await?;
    let path = url(&team, &format!("signatures/{}", signature.id));

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "signatures"))
        .form([("name", "New name"), ("body", "New body")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Signature updated."));

    let updated = Signature::find_or_fail(signature.id).await?;

    assert_eq!((updated.name.as_str(), updated.body.as_str()), ("New name", "New body"));

    app.delete(&path)
        .acting_as(&user)
        .from(&url(&team, "signatures"))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Signature deleted."));

    app.assert_database_missing("signatures", json!({ "id": signature.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn only_one_signature_is_the_team_default(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let first = signature(&team, "First", true).await?;
    let foreign = signature(&other, "Foreign", true).await?;

    app.post(url(&team, "signatures"))
        .acting_as(&user)
        .from(&url(&team, "signatures"))
        .form([("name", "Second"), ("body", "Body"), ("is_default", "1")])
        .await
        .assert_redirect();

    let second = Signature::query()
        .filter(Signature::name.eq("Second"))
        .first_or_fail()
        .await?;

    assert!(!Signature::find_or_fail(first.id).await?.is_default);
    assert!(second.is_default);
    assert!(
        Signature::find_or_fail(foreign.id).await?.is_default,
        "other teams keep their default"
    );

    app.patch(url(&team, &format!("signatures/{}", first.id)))
        .acting_as(&user)
        .from(&url(&team, "signatures"))
        .form([("name", "First"), ("body", "Body"), ("is_default", "1")])
        .await
        .assert_redirect();

    assert!(Signature::find_or_fail(first.id).await?.is_default);
    assert!(!Signature::find_or_fail(second.id).await?.is_default);

    Ok(())
}

#[laravel::test]
async fn a_signature_from_another_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = signature(&other, "Theirs", false).await?;
    let path = url(&team, &format!("signatures/{}", foreign.id));

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Hijacked"), ("body", "Body")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn members_manage_placeholders(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let template = template(&team, "Welcome").await?;
    let back = url(&team, &format!("templates/{}", template.id));

    app.post(format!("{back}/placeholders"))
        .acting_as(&user)
        .from(&back)
        .form([("name", "first_name"), ("fallback", "there"), ("type", "Text")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("templates/show")
        .flash("toast", toast("Placeholder created."));

    app.assert_database_has(
        "placeholders",
        json!({
            "team_id": team.id,
            "owner_type": EMAIL_TEMPLATE_MORPH,
            "owner_id": template.id,
            "name": "first_name",
            "fallback": "there",
            "type": "Text",
        }),
    )
    .await;

    app.post(format!("{back}/placeholders"))
        .acting_as(&user)
        .from(&back)
        .form([("name", "first_name"), ("type", "Text")])
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("placeholders", 1).await;

    let created = Placeholder::query().first_or_fail().await?;
    let path = url(&team, &format!("placeholders/{}", created.id));

    app.patch(&path)
        .acting_as(&user)
        .from(&back)
        .form([("name", "company"), ("fallback", "Acme"), ("type", "Number")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Placeholder updated."));

    let updated = Placeholder::find_or_fail(created.id).await?;

    assert_eq!(updated.name, "company");
    assert_eq!(updated.fallback.as_deref(), Some("Acme"));
    assert_eq!(updated.kind, PlaceholderType::Number);

    // Renaming to its own name stays valid, and the name is only unique per template.
    app.patch(&path)
        .acting_as(&user)
        .from(&back)
        .form([("name", "company"), ("type", "Date")])
        .await
        .assert_valid(&["name"])
        .assert_redirect();

    let sibling = self::template(&team, "Other").await?;

    app.post(url(&team, &format!("templates/{}/placeholders", sibling.id)))
        .acting_as(&user)
        .from(&back)
        .form([("name", "company"), ("type", "Text")])
        .await
        .assert_valid(&["name"]);

    app.delete(&path)
        .acting_as(&user)
        .from(&back)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Placeholder deleted."));

    app.assert_database_missing("placeholders", json!({ "id": created.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_placeholder_from_another_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign_template = template(&other, "Theirs").await?;
    let foreign = placeholder(&foreign_template, "first_name").await?;
    let path = url(&team, &format!("placeholders/{}", foreign.id));

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "hijacked"), ("type", "Text")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&user).await.assert_not_found();

    Ok(())
}

async fn assert_unknown_placeholders_are_rejected(app: &Application, update: bool) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let template = template(&team, "Original").await?;
    let other = Team::factory().create().await?;

    // Neither another team's contact field nor a template placeholder is renderable here.
    contact_field(&other, "foreign_field").await?;
    placeholder(&template, "first_name").await?;

    let body = [
        ("name", "Intro"),
        ("subject", "Quick intro, {{first_name}}"),
        ("body", "<p>Hi {{foreign_field}}, {{typo}} {{typo}}</p>"),
    ];
    let request = if update {
        app.patch(url(&team, &format!("templates/{}", template.id)))
    } else {
        app.post(url(&team, "templates"))
    };

    request
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form(body)
        .await
        .assert_invalid_messages(&[
            (
                "subject",
                "Unknown placeholders: {{first_name}}. Use the available contact fields.",
            ),
            (
                "body",
                "Unknown placeholders: {{foreign_field}}, {{typo}}. Use the available contact fields.",
            ),
        ]);

    assert_eq!(EmailTemplate::query().count().await?, 1);
    assert_eq!(EmailTemplate::find_or_fail(template.id).await?.body, "Body");

    Ok(())
}

#[laravel::test]
async fn creates_reject_and_name_unknown_placeholders(app: Application) -> laravel::Result<()> {
    assert_unknown_placeholders_are_rejected(&app, false).await
}

#[laravel::test]
async fn updates_reject_and_name_unknown_placeholders(app: Application) -> laravel::Result<()> {
    assert_unknown_placeholders_are_rejected(&app, true).await
}

#[laravel::test]
async fn saves_accept_built_in_and_team_fields_with_case_and_whitespace(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let template = template(&team, "Original").await?;

    contact_field(&team, "Company").await?;
    contact_field(&team, "custom.key-1").await?;
    contact_field(&team, "Job Title").await?;

    let body = [
        ("name", "Intro"),
        ("subject", "Hello {{ NAME }} at {{company}} {{Job Title}}"),
        ("body", "<p>{{email}} {{ phone }} {{custom.key-1}} {{ Signature }}</p>"),
    ];

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .form(body)
        .await
        .assert_valid(&["subject", "body"])
        .assert_redirect();
    app.patch(url(&team, &format!("templates/{}", template.id)))
        .acting_as(&user)
        .form(body)
        .await
        .assert_valid(&["subject", "body"])
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn the_signature_is_not_accepted_in_a_subject(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([
            ("name", "Intro"),
            ("subject", "{{signature}}"),
            ("body", "<p>Hi {{name}}</p>"),
        ])
        .await
        .assert_invalid(&["subject"]);

    Ok(())
}

#[laravel::test]
async fn the_editor_gets_the_team_scoped_placeholder_catalogue(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let template = template(&team, "Welcome").await?;

    contact_field(&team, "title").await?;
    contact_field(&team, "company").await?;
    contact_field(&other, "hidden").await?;

    app.get(url(&team, &format!("templates/{}", template.id)))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "availablePlaceholders",
            json!([
                { "name": "name", "label": "Full name" },
                { "name": "email", "label": "Email" },
                { "name": "phone", "label": "Phone" },
                { "name": "company", "label": "company" },
                { "name": "title", "label": "title" },
            ]),
        );

    Ok(())
}

#[laravel::test]
async fn saves_reject_tags_that_match_no_field_while_accepting_names_with_spaces(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    contact_field(&team, "Job Title").await?;

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([
            ("name", "Intro"),
            ("subject", "Hi {{first name}}"),
            ("body", "<p>{{Job Title}} {{name!}}</p>"),
        ])
        .await
        .assert_invalid_messages(&[
            (
                "subject",
                "Unknown placeholders: {{first name}}. Use the available contact fields.",
            ),
            (
                "body",
                "Unknown placeholders: {{name!}}. Use the available contact fields.",
            ),
        ]);

    Ok(())
}

#[laravel::test]
async fn a_body_accepts_fields_with_special_characters_stored_html_escaped(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    for name in ["R&D", "P&L Owner", "Price <USD>", "a>b"] {
        contact_field(&team, name).await?;
    }

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .form([
            ("name", "Intro"),
            ("subject", "Hi {{R&D}}"),
            (
                "body",
                "<p>{{R&amp;D}} {{ p&amp;l owner }} {{Price &lt;USD&gt;}} {{A&gt;B}}</p>",
            ),
        ])
        .await
        .assert_valid(&["subject", "body"])
        .assert_redirect();

    app.post(url(&team, "templates"))
        .acting_as(&user)
        .from(&url(&team, "templates"))
        .form([("name", "Intro"), ("subject", "Hi"), ("body", "<p>{{S&amp;D}}</p>")])
        .await
        .assert_invalid(&["body"]);

    Ok(())
}
