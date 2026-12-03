mod support;

use app::models::{
    Campaign, CampaignStatus, Contact, ContactField, ContactIdentityType, ContactList, ContactListMember,
    ContactProperty, ContactStatus, PlaceholderType, Team, TeamRole,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

fn url(team: &Team, path: &str) -> String {
    format!("/{}/{path}", team.slug)
}

async fn list(team: &Team, name: &str) -> laravel::Result<ContactList> {
    create!(ContactList {
        team_id: team.id,
        name: name
    })
    .await
}

async fn field(team: &Team, name: &str, position: i64) -> laravel::Result<ContactField> {
    create!(ContactField {
        team_id: team.id,
        name: name,
        position: position,
    })
    .await
}

async fn member_list_ids(contact: &Contact) -> laravel::Result<Vec<i64>> {
    ContactListMember::query()
        .filter(ContactListMember::contact_id.eq(contact.id))
        .pluck(ContactListMember::contact_list_id)
        .await
}

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;

    app.get(url(&team, "contacts")).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_access_contacts(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;

    app.get(url(&team, "contacts"))
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn members_list_only_their_teams_contacts(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = support::team_for(&user, TeamRole::Member).await?;

    support::contact(&team, "Ada Lovelace", Some("ada@example.com")).await?;
    support::contact(&other, "Elsewhere", None).await?;

    let mut deleted = support::contact(&team, "Deleted", None).await?;
    laravel::model::update!(deleted {
        deleted_at: laravel::now()
    })
    .await?;

    app.get(url(&team, "contacts"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("contacts/index")
        .has_count("contacts.data", 1)
        .equals("contacts.data.0.name", "Ada Lovelace")
        .equals("contacts.data.0.email", "ada@example.com")
        .equals("contacts.data.0.status", "NotContacted")
        .equals("contacts.data.0.status_label", "NotContacted")
        .equals("contacts.data.0.lists_count", 0)
        .has("lists")
        .has("statuses")
        .has("fields")
        .has("campaigns")
        .equals("filters.q", json!(null))
        .equals("can.create", true);

    Ok(())
}

#[laravel::test]
async fn contacts_with_identical_timestamps_page_deterministically(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let at = laravel::now().timestamp();
    let day = jiff_day();

    let newer = create!(Contact {
        team_id: team.id,
        name: "Newer",
        created_at: Some(at.checked_add(day)?)
    })
    .await?;
    let mut middle = Vec::new();

    for index in 0..30 {
        middle.push(
            create!(Contact {
                team_id: team.id,
                name: format!("Contact {index}"),
                created_at: Some(at)
            })
            .await?,
        );
    }

    let older = create!(Contact {
        team_id: team.id,
        name: "Older",
        created_at: Some(at.checked_sub(day)?)
    })
    .await?;

    let mut ids = vec![newer.id];
    ids.extend(middle.iter().rev().map(|contact| contact.id));
    ids.push(older.id);

    for page in [1_usize, 2] {
        let expected: Vec<i64> = ids.iter().copied().skip((page - 1) * 25).take(25).collect();

        app.get(format!("{}?page={page}", url(&team, "contacts")))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("contacts.total", 32)
            .equals("contacts.current_page", page)
            .satisfies("contacts.data", |rows: Vec<serde_json::Value>| {
                rows.iter().map(|row| row["id"].as_i64().unwrap()).collect::<Vec<_>>() == expected
            });
    }

    Ok(())
}

fn jiff_day() -> laravel::time::Span {
    use laravel::time::ToSpan;

    24.hours()
}

#[laravel::test]
async fn search_keeps_the_list_filter_and_team_scope(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let list = list(&team, "Prospects").await?;

    let found = support::contact(&team, "Ada Lovelace", Some("ada@example.com")).await?;
    found.lists().attach(&list).await?;
    support::contact(&team, "Ada outside list", None).await?;
    let other = support::contact(&team, "Grace Hopper", None).await?;
    other.lists().attach(&list).await?;
    let stranger = Team::factory().create().await?;
    support::contact(&stranger, "Ada Lovelace", None).await?;

    for query in ["Ada", "ada@example.com"] {
        app.get(format!("{}?q={query}&list={}", url(&team, "contacts"), list.id))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("filters.q", query)
            .equals("filters.list", list.id)
            .has_count("contacts.data", 1)
            .equals("contacts.data.0.id", found.id);
    }

    app.get(format!("{}?q=missing&list={}", url(&team, "contacts"), list.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("contacts.data", 0);

    app.get(format!("{}?q=&list={}", url(&team, "contacts"), list.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.q", json!(null))
        .has_count("contacts.data", 2);

    Ok(())
}

#[laravel::test]
async fn the_index_lists_only_draft_and_stopped_campaigns(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;

    let draft = create!(Campaign {
        team_id: team.id,
        name: "Q4 outreach"
    })
    .await?;
    create!(Campaign {
        team_id: team.id,
        name: "Running",
        status: CampaignStatus::Active
    })
    .await?;
    create!(Campaign {
        team_id: team.id,
        name: "Old",
        status: CampaignStatus::Archived
    })
    .await?;
    create!(Campaign {
        team_id: other.id,
        name: "Elsewhere"
    })
    .await?;

    app.get(url(&team, "contacts"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("campaigns", 1)
        .equals("campaigns.0.id", draft.id)
        .equals("campaigns.0.name", "Q4 outreach")
        .equals("campaigns.0.status_label", "Draft");

    Ok(())
}

#[laravel::test]
async fn members_create_a_contact_with_identities_and_lists(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let list = list(&team, "Prospects").await?;
    let list_id = list.id.to_string();

    let response = app
        .post(url(&team, "contacts"))
        .acting_as(&user)
        .form([
            ("name", "Ada Lovelace"),
            ("email", "ADA@Example.com"),
            ("phone", "+1 (555) 123-4567"),
            ("timezone", "UTC"),
            ("status", "NotContacted"),
            ("source", "manual"),
            ("lists[]", list_id.as_str()),
        ])
        .await;

    let contact = Contact::query()
        .filter(Contact::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    response.assert_redirect_to(url(&team, &format!("contacts/{}", contact.id)));

    app.assert_database_has(
        "contacts",
        json!({ "id": contact.id, "team_id": team.id, "name": "Ada Lovelace", "timezone": "UTC", "user_id": user.id }),
    )
    .await;
    app.assert_database_has(
        "contact_identities",
        json!({ "contact_id": contact.id, "identity_type": "email", "normalized_value": "ada@example.com" }),
    )
    .await;
    app.assert_database_has(
        "contact_identities",
        json!({ "contact_id": contact.id, "identity_type": "phone", "normalized_value": "15551234567" }),
    )
    .await;
    app.assert_database_has(
        "contact_list",
        json!({ "contact_list_id": list.id, "contact_id": contact.id }),
    )
    .await;

    app.post(url(&team, "contacts"))
        .acting_as(&user)
        .form([("name", "Grace"), ("email", "grace@example.com")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("contacts/show")
        .flash("toast", json!({ "type": "success", "message": "Contact created." }));

    Ok(())
}

#[laravel::test]
async fn an_email_is_unique_within_a_team(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = support::team_for(&user, TeamRole::Member).await?;

    support::contact(&team, "Existing", Some("duplicate@example.com")).await?;

    app.post(url(&team, "contacts"))
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("name", "Another"), ("email", "Duplicate@Example.com")])
        .await
        .assert_invalid(&["email"]);

    app.assert_database_count("contacts", 1).await;

    app.post(url(&other, "contacts"))
        .acting_as(&user)
        .form([("name", "Other team"), ("email", "duplicate@example.com")])
        .await
        .assert_valid(&["email"])
        .assert_redirect();

    app.assert_database_count("contacts", 2).await;

    Ok(())
}

#[laravel::test]
async fn members_view_a_contact(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let contact = support::contact(&team, "Ada Lovelace", Some("ada@example.com")).await?;
    let list = list(&team, "Prospects").await?;
    contact.lists().attach(&list).await?;
    let property_field = field(&team, "Company", 1).await?;
    create!(ContactProperty {
        contact_id: contact.id,
        contact_field_id: property_field.id,
        value: Some("Analytical Engines".to_owned()),
    })
    .await?;

    app.get(url(&team, &format!("contacts/{}", contact.id)))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("contacts/show")
        .equals("contact.id", contact.id)
        .equals("contact.name", "Ada Lovelace")
        .equals("contact.email", "ada@example.com")
        .equals("contact.status", "NotContacted")
        .equals("contact.do_not_contact", false)
        .equals("list_ids", json!([list.id]))
        .equals(
            format!("properties.{}", property_field.id).as_str(),
            "Analytical Engines",
        )
        .has_count("lists", 1)
        .has_count("allLists", 1)
        .has_count("fields", 1)
        .has("recipients");

    Ok(())
}

#[laravel::test]
async fn a_contact_from_another_team_or_a_deleted_one_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let stranger = support::contact(&other, "Stranger", None).await?;
    let mut deleted = support::contact(&team, "Deleted", None).await?;
    laravel::model::update!(deleted {
        deleted_at: laravel::now()
    })
    .await?;

    for id in [stranger.id, deleted.id] {
        let path = url(&team, &format!("contacts/{id}"));

        app.get(&path).acting_as(&user).await.assert_not_found();
        app.patch(&path)
            .acting_as(&user)
            .form([("name", "Hacked"), ("email", "hacked@example.com")])
            .await
            .assert_not_found();
        app.delete(&path).acting_as(&user).await.assert_not_found();
        app.patch(format!("{path}/cell"))
            .acting_as(&user)
            .form([("field", "name"), ("value", "Hacked")])
            .await
            .assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn members_update_a_contact(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let mut contact = support::contact(&team, "Ada Lovelace", Some("old@example.com")).await?;
    let old_list = list(&team, "Old").await?;
    let new_list = list(&team, "New").await?;
    contact.lists().attach(&old_list).await?;
    let new_list_id = new_list.id.to_string();

    app.patch(url(&team, &format!("contacts/{}", contact.id)))
        .acting_as(&user)
        .form([
            ("name", "Ada Updated"),
            ("email", "NEW@Example.com"),
            ("phone", "+44 20 7946 0000"),
            ("timezone", "Europe/London"),
            ("status", "Contacted"),
            ("lists[]", new_list_id.as_str()),
        ])
        .await
        .assert_redirect_to(url(&team, &format!("contacts/{}", contact.id)));

    contact.refresh().await?;

    assert_eq!(contact.name, "Ada Updated");
    assert_eq!(contact.status, ContactStatus::Contacted);
    assert_eq!(contact.timezone.as_deref(), Some("Europe/London"));
    assert_eq!(contact.email().await?.as_deref(), Some("new@example.com"));
    assert_eq!(
        contact.identity(ContactIdentityType::Phone).await?.as_deref(),
        Some("442079460000")
    );
    assert_eq!(member_list_ids(&contact).await?, vec![new_list.id]);

    app.assert_database_count("contact_identities", 2).await;

    Ok(())
}

#[laravel::test]
async fn updating_a_contact_with_its_own_email_passes_uniqueness(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let contact = support::contact(&team, "Same", Some("same@example.com")).await?;

    app.patch(url(&team, &format!("contacts/{}", contact.id)))
        .acting_as(&user)
        .form([("name", "Renamed"), ("email", "same@example.com")])
        .await
        .assert_valid(&["email"])
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn members_delete_a_contact(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let contact = support::contact(&team, "Gone", Some("gone@example.com")).await?;
    let list = list(&team, "Prospects").await?;
    contact.lists().attach(&list).await?;

    app.delete(url(&team, &format!("contacts/{}", contact.id)))
        .acting_as(&user)
        .await
        .assert_redirect_to(url(&team, "contacts"));

    let contact = Contact::find_or_fail(contact.id).await?;

    assert!(contact.deleted_at.is_some());
    assert!(member_list_ids(&contact).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn members_update_single_cells(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let mut contact = support::contact(&team, "Ada Lovelace", Some("old@example.com")).await?;
    let path = url(&team, &format!("contacts/{}/cell", contact.id));

    for (field, value) in [
        ("name", "Ada Byron"),
        ("timezone", "Europe/London"),
        ("status", "Contacted"),
        ("email", "NEW@Example.com"),
        ("phone", "+1 (555) 123-4567"),
    ] {
        app.patch(&path)
            .acting_as(&user)
            .form([("field", field), ("value", value)])
            .await
            .assert_valid(&["field", "value"])
            .assert_redirect();
    }

    contact.refresh().await?;

    assert_eq!(contact.name, "Ada Byron");
    assert_eq!(contact.timezone.as_deref(), Some("Europe/London"));
    assert_eq!(contact.status, ContactStatus::Contacted);
    assert_eq!(contact.email().await?.as_deref(), Some("new@example.com"));
    assert_eq!(
        contact.identity(ContactIdentityType::Phone).await?.as_deref(),
        Some("15551234567")
    );
    app.assert_database_count("contact_identities", 2).await;

    app.patch(&path)
        .acting_as(&user)
        .form([("field", "phone"), ("value", "")])
        .await
        .assert_redirect();

    assert_eq!(contact.identity(ContactIdentityType::Phone).await?, None);

    Ok(())
}

#[laravel::test]
async fn cell_updates_are_validated(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    support::contact(&team, "Existing", Some("duplicate@example.com")).await?;
    let contact = support::contact(&team, "Own", Some("own@example.com")).await?;
    let path = url(&team, &format!("contacts/{}/cell", contact.id));

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("field", "email"), ("value", "Duplicate@Example.com")])
        .await
        .assert_invalid(&["value"]);
    assert_eq!(contact.email().await?.as_deref(), Some("own@example.com"));

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("field", "name"), ("value", "   ")])
        .await
        .assert_invalid_messages(&[("value", "Name cannot be empty.")]);

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("field", "status"), ("value", "Nope")])
        .await
        .assert_invalid(&["value"]);

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("field", "nope"), ("value", "whatever")])
        .await
        .assert_invalid(&["field"]);

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_update_a_cell(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;
    let contact = support::contact(&team, "Ada", None).await?;

    app.patch(url(&team, &format!("contacts/{}/cell", contact.id)))
        .acting_as(&user)
        .form([("field", "name"), ("value", "Hacked")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn members_save_and_clear_custom_field_values(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let contact = support::contact(&team, "Ada", None).await?;
    let company = field(&team, "Company", 1).await?;
    let path = url(&team, &format!("contacts/{}/property", contact.id));
    let company_id = company.id.to_string();

    for value in ["Acme", "Initech"] {
        app.patch(&path)
            .acting_as(&user)
            .form([("contact_field_id", company_id.as_str()), ("value", value)])
            .await
            .assert_redirect();
    }

    app.assert_database_count("contact_properties", 1).await;
    app.assert_database_has(
        "contact_properties",
        json!({ "contact_id": contact.id, "contact_field_id": company.id, "value": "Initech" }),
    )
    .await;

    app.patch(&path)
        .acting_as(&user)
        .form([("contact_field_id", company_id.as_str()), ("value", "")])
        .await
        .assert_redirect();

    app.assert_database_empty("contact_properties").await;

    let other = Team::factory().create().await?;
    let foreign = field(&other, "Company", 1).await?;
    let foreign_id = foreign.id.to_string();

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("contact_field_id", foreign_id.as_str()), ("value", "x")])
        .await
        .assert_invalid(&["contact_field_id"]);

    Ok(())
}

#[laravel::test]
async fn property_input_is_validated(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let contact = support::contact(&team, "Ada", None).await?;
    let company = field(&team, "Company", 1).await?;
    let path = url(&team, &format!("contacts/{}/property", contact.id));
    let company_id = company.id.to_string();
    let long = "a".repeat(2001);

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("contact_field_id", "999999"), ("value", "Acme")])
        .await
        .assert_invalid(&["contact_field_id"]);

    app.patch(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("contact_field_id", company_id.as_str()), ("value", long.as_str())])
        .await
        .assert_invalid(&["value"]);

    Ok(())
}

#[laravel::test]
async fn members_manage_contact_fields(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    field(&team, "Existing", 4).await?;

    app.post(url(&team, "contact-fields"))
        .acting_as(&user)
        .form([("name", "Company"), ("type", "Text"), ("fallback", "Unknown")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", json!({ "type": "success", "message": "Field created." }));

    app.assert_database_has(
        "contact_fields",
        json!({ "team_id": team.id, "user_id": user.id, "name": "Company", "type": "Text", "fallback": "Unknown", "position": 5 }),
    )
    .await;

    app.post(url(&team, "contact-fields"))
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("name", "Company"), ("type", "Text")])
        .await
        .assert_invalid(&["name"]);

    let company = ContactField::query()
        .filter(ContactField::name.eq("Company"))
        .first_or_fail()
        .await?;
    let path = url(&team, &format!("contact-fields/{}", company.id));

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Company"), ("type", "Number"), ("fallback", "")])
        .await
        .assert_valid(&["name"])
        .assert_redirect();

    let company = ContactField::find_or_fail(company.id).await?;

    assert_eq!(company.kind, PlaceholderType::Number);
    assert_eq!(company.fallback, None);

    let contact = support::contact(&team, "Ada", None).await?;
    create!(ContactProperty {
        contact_id: contact.id,
        contact_field_id: company.id,
        value: Some("Acme".to_owned()),
    })
    .await?;

    app.delete(&path).acting_as(&user).await.assert_redirect();

    app.assert_database_missing("contact_fields", json!({ "id": company.id }))
        .await;
    app.assert_database_empty("contact_properties").await;

    Ok(())
}

#[laravel::test]
async fn the_index_lists_fields_in_order(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let second = field(&team, "Second", 2).await?;
    create!(ContactField {
        team_id: team.id,
        name: "First",
        kind: PlaceholderType::Date,
        fallback: Some("N/A".to_owned()),
        position: 1,
    })
    .await?;

    app.get(url(&team, "contacts"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("fields", 2)
        .equals("fields.0.name", "First")
        .equals("fields.0.type", "Date")
        .equals("fields.0.type_label", "Date")
        .equals("fields.0.fallback", "N/A")
        .equals("fields.1.id", second.id);

    Ok(())
}

#[laravel::test]
async fn fields_of_other_teams_or_non_members_are_off_limits(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = field(&other, "Company", 1).await?;

    app.patch(url(&team, &format!("contact-fields/{}", foreign.id)))
        .acting_as(&user)
        .form([("name", "Hijacked"), ("type", "Text")])
        .await
        .assert_not_found();
    app.delete(url(&team, &format!("contact-fields/{}", foreign.id)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(url(&other, "contact-fields"))
        .acting_as(&user)
        .form([("name", "Company"), ("type", "Text")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn members_manage_lists(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.post(url(&team, "lists"))
        .acting_as(&user)
        .form([("name", "Prospects"), ("is_default", "1")])
        .await
        .assert_redirect_to(url(&team, "contacts"));

    let prospects = ContactList::query()
        .filter(ContactList::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    assert_eq!(prospects.name, "Prospects");
    assert!(prospects.is_default);
    assert_eq!(prospects.user_id, Some(user.id));

    app.patch(url(&team, &format!("lists/{}", prospects.id)))
        .acting_as(&user)
        .form([("name", "Customers")])
        .await
        .assert_redirect();

    let renamed = ContactList::find_or_fail(prospects.id).await?;

    assert_eq!(renamed.name, "Customers");
    assert!(renamed.is_default, "a request that leaves out is_default keeps it");

    app.patch(url(&team, &format!("lists/{}", prospects.id)))
        .acting_as(&user)
        .form([("name", "Customers"), ("is_default", "0")])
        .await
        .assert_redirect();

    assert!(!ContactList::find_or_fail(prospects.id).await?.is_default);

    app.post(url(&team, "lists"))
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn members_attach_and_detach_contacts(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let list = list(&team, "Prospects").await?;
    let first = support::contact(&team, "First", None).await?;
    let second = support::contact(&team, "Second", None).await?;
    let other = Team::factory().create().await?;
    let stranger = support::contact(&other, "Stranger", None).await?;
    first.lists().attach(&list).await?;

    let path = url(&team, &format!("lists/{}/contacts", list.id));
    let (first_id, second_id, stranger_id) = (first.id.to_string(), second.id.to_string(), stranger.id.to_string());

    app.post(&path)
        .acting_as(&user)
        .from(&url(&team, "contacts"))
        .form([("contacts[]", stranger_id.as_str())])
        .await
        .assert_invalid(&["contacts.0"]);

    app.post(&path)
        .acting_as(&user)
        .form([("contacts[]", first_id.as_str()), ("contacts[]", second_id.as_str())])
        .await
        .assert_redirect();

    app.assert_database_count("contact_list", 2).await;

    app.delete(format!("{path}/{}", first.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_count("contact_list", 1).await;
    assert_eq!(member_list_ids(&second).await?, vec![list.id]);

    app.delete(url(&team, &format!("lists/{}", list.id)))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_empty("contact_list").await;
    app.assert_database_missing("contact_lists", json!({ "id": list.id }))
        .await;
    app.assert_model_exists(&second).await;

    Ok(())
}

#[laravel::test]
async fn lists_of_other_teams_are_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = list(&other, "Theirs").await?;
    let contact = support::contact(&team, "Mine", None).await?;
    let contact_id = contact.id.to_string();

    app.patch(url(&team, &format!("lists/{}", foreign.id)))
        .acting_as(&user)
        .form([("name", "Hijacked")])
        .await
        .assert_not_found();
    app.delete(url(&team, &format!("lists/{}", foreign.id)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(url(&team, &format!("lists/{}/contacts", foreign.id)))
        .acting_as(&user)
        .form([("contacts[]", contact_id.as_str())])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
fn identity_values_are_normalized_before_they_are_stored() {
    assert_eq!(
        ContactIdentityType::Email.normalize("  Ada@Example.COM "),
        "ada@example.com"
    );
    assert_eq!(ContactIdentityType::Phone.normalize("+1 (555) 123-4567"), "15551234567");
}

#[laravel::test]
async fn the_email_helper_finds_the_contacts_address(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let ada = support::contact(&team, "Ada", Some("ada@example.com")).await?;
    let without = support::contact(&team, "Anonymous", None).await?;

    assert_eq!(ada.email().await?.as_deref(), Some("ada@example.com"));
    assert_eq!(without.email().await?, None);

    Ok(())
}

#[laravel::test]
async fn only_one_list_per_team_is_the_default(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;
    let path = url(&team, "lists");

    app.post(&path)
        .acting_as(&user)
        .form([("name", "First"), ("is_default", "1")])
        .await
        .assert_redirect();

    app.post(&path)
        .acting_as(&user)
        .form([("name", "Second"), ("is_default", "1")])
        .await
        .assert_redirect();

    let lists = ContactList::query()
        .filter(ContactList::team_id.eq(team.id))
        .order_by(ContactList::id)
        .get()
        .await?;

    assert_eq!(lists.len(), 2);
    assert!(!lists[0].is_default, "a new default list clears the previous one");
    assert!(lists[1].is_default);
    assert_eq!(
        ContactList::query()
            .filter(ContactList::team_id.eq(team.id) & ContactList::is_default.eq(true))
            .count()
            .await?,
        1
    );

    // Making the first one default again moves the flag back.
    app.patch(url(&team, &format!("lists/{}", lists[0].id)))
        .acting_as(&user)
        .form([("name", "First"), ("is_default", "1")])
        .await
        .assert_redirect();

    let lists = ContactList::query()
        .filter(ContactList::team_id.eq(team.id))
        .order_by(ContactList::id)
        .get()
        .await?;

    assert!(lists[0].is_default);
    assert!(!lists[1].is_default);

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_manage_lists(app: Application) -> laravel::Result<()> {
    let (user, _) = support::member().await?;
    let team = Team::factory().create().await?;
    let list = list(&team, "Theirs").await?;

    app.post(url(&team, "lists"))
        .acting_as(&user)
        .form([("name", "Mine")])
        .await
        .assert_forbidden();
    app.patch(url(&team, &format!("lists/{}", list.id)))
        .acting_as(&user)
        .form([("name", "Hijacked")])
        .await
        .assert_forbidden();
    app.delete(url(&team, &format!("lists/{}", list.id)))
        .acting_as(&user)
        .await
        .assert_forbidden();

    assert_eq!(
        ContactList::query()
            .filter(ContactList::team_id.eq(team.id))
            .count()
            .await?,
        1
    );

    Ok(())
}
