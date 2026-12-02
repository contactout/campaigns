mod support;

use app::jobs::ImportContactsFromCsv;
use app::models::{
    Contact, ContactField, ContactIdentity, ContactImport, ContactImportStatus, ContactList, ContactListMember,
    ContactProperty, Team, Unsubscribe, User,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

fn url(team: &Team) -> String {
    format!("/{}/contacts/imports", team.slug)
}

/// Posts a CSV import, with `columns` as the mapping, one entry per CSV column ("" ignores it).
async fn post_import(
    app: &Application,
    team: &Team,
    user: &User,
    csv: &str,
    columns: &[&str],
    extra: &[(&str, String)],
) -> TestResponse {
    let mut fields: Vec<(String, String)> = columns
        .iter()
        .map(|column| ("columns[]".to_owned(), (*column).to_owned()))
        .collect();

    if !extra.iter().any(|(key, _)| *key == "duplicate_action") {
        fields.push(("duplicate_action".to_owned(), "skip".to_owned()));
    }

    fields.extend(extra.iter().map(|(key, value)| ((*key).to_owned(), value.clone())));

    app.post(url(team))
        .acting_as(user)
        .from(&format!("/{}/contacts", team.slug))
        .attach("file", Attachment::from_data(csv.as_bytes().to_vec(), "contacts.csv"))
        .form(fields)
        .await
}

async fn import() -> laravel::Result<ContactImport> {
    ContactImport::query().first_or_fail().await
}

async fn imported(team: &Team, email: &str) -> laravel::Result<Option<Contact>> {
    let identity = ContactIdentity::query()
        .filter(ContactIdentity::team_id.eq(team.id) & ContactIdentity::normalized_value.eq(email))
        .with(ContactIdentity::contact)
        .first()
        .await?;

    Ok(identity.map(|identity| (*identity.contact).clone()))
}

async fn property(contact: &Contact, field: &ContactField) -> laravel::Result<Option<String>> {
    Ok(ContactProperty::query()
        .filter(ContactProperty::contact_id.eq(contact.id) & ContactProperty::contact_field_id.eq(field.id))
        .first()
        .await?
        .and_then(|property| property.value))
}

async fn field(team: &Team, name: &str) -> laravel::Result<ContactField> {
    create!(ContactField {
        team_id: team.id,
        name: name
    })
    .await
}

async fn list(team: &Team) -> laravel::Result<ContactList> {
    create!(ContactList {
        team_id: team.id,
        name: "Prospects"
    })
    .await
}

async fn members(list: &ContactList) -> laravel::Result<Vec<i64>> {
    let mut ids: Vec<i64> = ContactListMember::query()
        .filter(ContactListMember::contact_list_id.eq(list.id))
        .pluck(ContactListMember::contact_id)
        .await?;

    ids.sort_unstable();

    Ok(ids)
}

fn failures(import: &ContactImport) -> serde_json::Value {
    import.failures.clone().unwrap_or_else(|| json!([]))
}

#[laravel::test]
async fn uploading_a_csv_queues_the_import(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let disk = storage::fake("local")?;
    let queue = queue::fake();

    post_import(
        &app,
        &team,
        &user,
        "Name,Email\nAda,ada@example.com\n",
        &["name", "email"],
        &[],
    )
    .await
    .assert_redirect_to(format!("/{}/contacts", team.slug));

    let import = import().await?;

    assert_eq!(import.team_id, team.id);
    assert_eq!(import.user_id, user.id);
    assert_eq!(import.status, ContactImportStatus::Pending);
    assert_eq!(import.mapping, json!({ "0": "name", "1": "email" }));
    assert_eq!(import.original_name, "contacts.csv");

    disk.assert_exists(&import.file_path).await;
    queue.assert_pushed_where::<ImportContactsFromCsv>(|job| job.import.id == import.id && job.offset == 0);

    Ok(())
}

#[laravel::test]
async fn it_imports_contacts_with_mapped_and_new_fields(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let disk = storage::fake("local")?;
    let company = field(&team, "Company").await?;
    let mapped = format!("field:{}", company.id);

    post_import(
        &app,
        &team,
        &user,
        "\u{feff}Name,Email,Company,Role,Ignored\nAda Lovelace, ADA@Example.com ,Analytical,Engineer,x\n,grace@example.com,Navy,,y\n",
        &["name", "email", mapped.as_str(), "new", ""],
        &[],
    )
    .await
    .assert_valid(&["columns"]);

    let import = import().await?;
    let role = ContactField::query()
        .filter(ContactField::for_team(team.id) & ContactField::name.eq("Role"))
        .first_or_fail()
        .await?;
    let ada = imported(&team, "ada@example.com").await?.expect("ada was imported");
    let grace = imported(&team, "grace@example.com").await?.expect("grace was imported");

    assert_eq!(import.status, ContactImportStatus::Completed);
    assert_eq!(
        (
            import.created_count,
            import.updated_count,
            import.skipped_count,
            import.invalid_count
        ),
        (2, 0, 0, 0)
    );
    assert_eq!(ada.name, "Ada Lovelace");
    assert_eq!(ada.source, "import");
    assert_eq!(ada.user_id, Some(user.id));
    assert_eq!(property(&ada, &company).await?.as_deref(), Some("Analytical"));
    assert_eq!(property(&ada, &role).await?.as_deref(), Some("Engineer"));
    assert_eq!(grace.name, "grace@example.com");
    assert_eq!(property(&grace, &role).await?, None);

    disk.assert_missing(&import.file_path).await;

    Ok(())
}

#[laravel::test]
async fn existing_contacts_are_skipped_by_default(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let existing = support::contact(&team, "Original", Some("ada@example.com")).await?;

    post_import(
        &app,
        &team,
        &user,
        "Name,Email\nAda Updated,ada@example.com\nGrace,grace@example.com\n",
        &["name", "email"],
        &[],
    )
    .await;

    let import = import().await?;

    assert_eq!((import.created_count, import.skipped_count), (1, 1));
    assert_eq!(
        failures(&import),
        json!([{ "row": 2, "reason": "A contact with this email already exists." }])
    );
    assert_eq!(Contact::find_or_fail(existing.id).await?.name, "Original");
    assert_eq!(Contact::query().filter(Contact::for_team(team.id)).count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn existing_contacts_are_updated_without_clearing_blank_cells(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let company = field(&team, "Company").await?;
    let title = field(&team, "Title").await?;
    let existing = support::contact(&team, "Original", Some("ada@example.com")).await?;
    create!(ContactProperty {
        contact_id: existing.id,
        contact_field_id: title.id,
        value: Some("Countess".to_owned()),
    })
    .await?;
    let (company_target, title_target) = (format!("field:{}", company.id), format!("field:{}", title.id));

    post_import(
        &app,
        &team,
        &user,
        "Name,Email,Company,Title\nAda Updated,ada@example.com,Analytical,\n",
        &["name", "email", company_target.as_str(), title_target.as_str()],
        &[("duplicate_action", "update".to_owned())],
    )
    .await;

    let import = import().await?;
    let existing = Contact::find_or_fail(existing.id).await?;

    assert_eq!((import.updated_count, import.created_count), (1, 0));
    assert_eq!(existing.name, "Ada Updated");
    assert_eq!(property(&existing, &company).await?.as_deref(), Some("Analytical"));
    assert_eq!(property(&existing, &title).await?.as_deref(), Some("Countess"));
    assert_eq!(Contact::query().filter(Contact::for_team(team.id)).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn duplicates_within_the_file_and_invalid_rows_are_reported(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let long_name = "a".repeat(256);

    post_import(
        &app,
        &team,
        &user,
        &format!(
            "Name,Email\nAda,ada@example.com\nAda Again,ADA@example.com \nNo Email,\nBad,not-an-email\n{long_name},long@example.com\n\nGood,good@example.com\n"
        ),
        &["name", "email"],
        &[],
    )
    .await;

    let import = import().await?;

    assert_eq!(
        (import.created_count, import.skipped_count, import.invalid_count),
        (2, 1, 3)
    );
    assert_eq!(
        failures(&import),
        json!([
            { "row": 4, "reason": "Missing or invalid email address." },
            { "row": 5, "reason": "Missing or invalid email address." },
            { "row": 6, "reason": "Name must not be longer than 255 characters." },
            { "row": 3, "reason": "Duplicate of row 2 in this file." },
        ])
    );
    assert_eq!(imported(&team, "ada@example.com").await?.expect("imported").name, "Ada");

    Ok(())
}

#[laravel::test]
async fn suppressed_addresses_and_domains_are_skipped(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let other = Team::factory().create().await?;

    create!(Unsubscribe {
        team_id: team.id,
        email: "gone@example.com"
    })
    .await?;
    create!(Unsubscribe {
        team_id: team.id,
        email: "@blocked.example"
    })
    .await?;
    create!(Unsubscribe {
        team_id: other.id,
        email: "ada@example.com"
    })
    .await?;

    post_import(
        &app,
        &team,
        &user,
        "Name,Email\nGone,Gone@example.com\nBlocked,someone@blocked.example\nAda,ada@example.com\n",
        &["name", "email"],
        &[],
    )
    .await;

    let import = import().await?;

    assert_eq!((import.created_count, import.skipped_count), (1, 2));
    assert_eq!(
        failures(&import),
        json!([
            { "row": 2, "reason": "Email is on the suppression list." },
            { "row": 3, "reason": "Email is on the suppression list." },
        ])
    );
    assert!(imported(&team, "gone@example.com").await?.is_none());

    Ok(())
}

#[laravel::test]
async fn contacts_join_the_chosen_list(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let list = list(&team).await?;
    let existing = support::contact(&team, "Existing", Some("ada@example.com")).await?;
    let untouched = support::contact(&team, "Untouched", Some("old@example.com")).await?;
    let mut deleted = support::contact(&team, "Deleted", Some("deleted@example.com")).await?;
    laravel::model::update!(deleted {
        deleted_at: laravel::now()
    })
    .await?;
    let extra = [
        ("duplicate_action", "update".to_owned()),
        ("list_id", list.id.to_string()),
    ];
    let csv = "Name,Email\nAda,ada@example.com\nGrace,grace@example.com\nGone,deleted@example.com\n";

    post_import(&app, &team, &user, csv, &["name", "email"], &extra).await;
    post_import(&app, &team, &user, csv, &["name", "email"], &extra).await;

    let grace = imported(&team, "grace@example.com").await?.expect("imported");
    let mut expected = vec![existing.id, grace.id];

    expected.sort_unstable();

    assert_eq!(members(&list).await?, expected);
    assert!(!members(&list).await?.contains(&untouched.id));
    assert!(!members(&list).await?.contains(&deleted.id));

    let second = ContactImport::query()
        .order_by(ContactImport::id.desc())
        .first_or_fail()
        .await?;

    assert_eq!(
        failures(&second),
        json!([{ "row": 4, "reason": "Email belongs to a deleted contact." }])
    );

    Ok(())
}

#[laravel::test]
async fn skipped_contacts_still_join_the_list_unchanged(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let list = list(&team).await?;
    let company = field(&team, "Company").await?;
    let existing = support::contact(&team, "Original", Some("ada@example.com")).await?;
    create!(ContactProperty {
        contact_id: existing.id,
        contact_field_id: company.id,
        value: Some("Old Co".to_owned()),
    })
    .await?;
    let target = format!("field:{}", company.id);

    post_import(
        &app,
        &team,
        &user,
        "Name,Email,Company\nAda Updated,ada@example.com,New Co\n",
        &["name", "email", target.as_str()],
        &[("list_id", list.id.to_string())],
    )
    .await;

    let import = import().await?;

    assert_eq!(
        (import.skipped_count, import.created_count, import.updated_count),
        (1, 0, 0)
    );
    assert_eq!(Contact::find_or_fail(existing.id).await?.name, "Original");
    assert_eq!(property(&existing, &company).await?.as_deref(), Some("Old Co"));
    assert_eq!(members(&list).await?, vec![existing.id]);

    Ok(())
}

#[laravel::test]
async fn imports_stay_inside_the_team_and_reject_foreign_lists_and_fields(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let queue = queue::fake();
    let other = Team::factory().create().await?;
    let foreign_list = list(&other).await?;
    let foreign_field = field(&other, "Company").await?;
    let target = format!("field:{}", foreign_field.id);

    post_import(
        &app,
        &team,
        &user,
        "Email\nada@example.com\n",
        &["email"],
        &[("list_id", foreign_list.id.to_string())],
    )
    .await
    .assert_invalid(&["list_id"]);

    post_import(
        &app,
        &team,
        &user,
        "Email,Field\nada@example.com,x\n",
        &["email", target.as_str()],
        &[],
    )
    .await
    .assert_invalid(&["columns"]);

    app.assert_database_empty("contact_imports").await;
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn exactly_one_column_must_map_to_email(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;
    let queue = queue::fake();

    for columns in [vec!["name", ""], vec!["email", "email"]] {
        post_import(&app, &team, &user, "Name,Email\nAda,ada@example.com\n", &columns, &[])
            .await
            .assert_invalid(&["columns"]);
    }

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_import(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    storage::fake("local")?;
    let queue = queue::fake();
    let team = Team::factory().create().await?;

    post_import(
        &app,
        &team,
        &user,
        "Name,Email\nAda,ada@example.com\n",
        &["name", "email"],
        &[],
    )
    .await
    .assert_forbidden();

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn a_byte_order_mark_and_blank_lines_before_the_header_are_skipped(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;

    post_import(
        &app,
        &team,
        &user,
        "\u{feff}\n\nName,Email\nAda,ada@example.com\n",
        &["name", "email"],
        &[],
    )
    .await;

    let import = import().await?;

    assert_eq!((import.created_count, import.invalid_count), (1, 0));
    assert_eq!(failures(&import), json!([]));

    Ok(())
}

#[laravel::test]
async fn large_imports_resume_across_bounded_runs(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let disk = storage::fake("local")?;
    let queue = queue::fake();
    let csv = "Name,Email\nAda,ada@example.com\nGrace,grace@example.com\nAlan,alan@example.com\nAda Again,ada@example.com\nKaty,katy@example.com\n";

    post_import(&app, &team, &user, csv, &["name", "email"], &[]).await;

    let mut import = import().await?;
    let mut job = ImportContactsFromCsv {
        import: import.clone(),
        offset: 0,
        rows_per_run: 2,
    };
    let mut runs = 0;

    loop {
        let before = queue.pushed::<ImportContactsFromCsv>().len();

        app.job(job).await.assert_succeeded();
        runs += 1;

        let pushed = queue.pushed::<ImportContactsFromCsv>();

        let Some(next) = pushed.get(before) else { break };

        job = ImportContactsFromCsv {
            import: import.clone(),
            offset: next.offset,
            rows_per_run: next.rows_per_run,
        };
        import = ContactImport::find_or_fail(import.id).await?;
    }

    let import = ContactImport::find_or_fail(import.id).await?;

    assert_eq!(runs, 3);
    assert_eq!(import.status, ContactImportStatus::Completed);
    assert_eq!((import.created_count, import.skipped_count), (4, 1));
    assert_eq!(
        failures(&import),
        json!([{ "row": 5, "reason": "Duplicate of row 2 in this file." }])
    );
    assert_eq!(import.rows_read, 6);
    app.assert_database_empty("contact_import_emails").await;
    assert_eq!(Contact::query().filter(Contact::for_team(team.id)).count().await?, 4);
    disk.assert_missing(&import.file_path).await;

    Ok(())
}

#[laravel::test]
async fn a_stale_run_does_not_reimport_but_still_queues_the_next(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let disk = storage::fake("local")?;
    let queue = queue::fake();

    post_import(
        &app,
        &team,
        &user,
        "Name,Email\nAda,ada@example.com\nGrace,grace@example.com\nAlan,alan@example.com\n",
        &["name", "email"],
        &[],
    )
    .await;

    let import = import().await?;
    let run = || ImportContactsFromCsv {
        import: import.clone(),
        offset: 0,
        rows_per_run: 2,
    };

    app.job(run()).await.assert_succeeded();

    let after_first = ContactImport::find_or_fail(import.id).await?;

    assert_eq!(after_first.status, ContactImportStatus::Processing);
    assert!(after_first.byte_offset > 0);

    app.job(run()).await.assert_succeeded();

    let after_stale = ContactImport::find_or_fail(import.id).await?;

    assert_eq!(after_stale.byte_offset, after_first.byte_offset);
    assert_eq!(after_stale.created_count, 2);
    assert_eq!(Contact::query().filter(Contact::for_team(team.id)).count().await?, 2);
    disk.assert_exists(&import.file_path).await;

    let offsets: Vec<i64> = queue
        .pushed::<ImportContactsFromCsv>()
        .iter()
        .skip(1)
        .map(|job| job.offset)
        .collect();

    assert_eq!(offsets, vec![after_first.byte_offset, after_first.byte_offset]);

    Ok(())
}

#[laravel::test]
async fn the_index_shows_the_latest_import_summary(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    storage::fake("local")?;

    post_import(
        &app,
        &team,
        &user,
        "Name,Email\nAda,ada@example.com\nBad,nope\n",
        &["name", "email"],
        &[],
    )
    .await;

    app.get(format!("/{}/contacts", team.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("latestImport.status", "completed")
        .equals("latestImport.finished", true)
        .equals("latestImport.created_count", 1)
        .equals("latestImport.invalid_count", 1)
        .has_count("latestImport.failures", 1);

    Ok(())
}
