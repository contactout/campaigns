mod support;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use app::models::{
    ConnectionSettings, MailerConnection, MailerConnectionStatus, MailerType, Signature, Team, TeamRole, User,
};
use app::services::gateway::{MailerGateway, OAuthProvider, OAuthTokens, ProviderFailure};
use async_trait::async_trait;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

/// A gateway that answers from memory and remembers what it was asked.
#[derive(Default)]
struct FakeGateway {
    configured: bool,
    verify_failure: Mutex<Option<ProviderFailure>>,
    tokens: Mutex<Option<Result<OAuthTokens, ProviderFailure>>>,
    verified: Mutex<Vec<i64>>,
    resumed: Mutex<Vec<i64>>,
    exchanged: Mutex<Vec<String>>,
    states: Mutex<Vec<String>>,
}

impl FakeGateway {
    fn configured() -> Arc<Self> {
        Arc::new(Self {
            configured: true,
            ..Self::default()
        })
    }

    fn failing_verification(message: &str) -> Arc<Self> {
        let gateway = Self::default();
        *gateway.verify_failure.lock().unwrap() = Some(ProviderFailure::runtime(message));

        Arc::new(gateway)
    }

    fn with_tokens(tokens: Result<OAuthTokens, ProviderFailure>) -> Arc<Self> {
        let gateway = Self {
            configured: true,
            ..Self::default()
        };
        *gateway.tokens.lock().unwrap() = Some(tokens);

        Arc::new(gateway)
    }
}

#[async_trait]
impl MailerGateway for FakeGateway {
    fn oauth_configured(&self, _provider: OAuthProvider) -> bool {
        self.configured
    }

    fn authorization_url(&self, provider: OAuthProvider, state: &str) -> String {
        self.states.lock().unwrap().push(state.to_owned());

        format!("https://auth.example/{}?state={state}", provider.slug())
    }

    async fn exchange_code(&self, _provider: OAuthProvider, code: &str) -> Result<OAuthTokens, ProviderFailure> {
        self.exchanged.lock().unwrap().push(code.to_owned());

        self.tokens
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| Err(ProviderFailure::runtime("No tokens.")))
    }

    async fn verify(&self, connection: &MailerConnection) -> Result<(), ProviderFailure> {
        self.verified.lock().unwrap().push(connection.id);

        match self.verify_failure.lock().unwrap().clone() {
            Some(failure) => Err(failure),
            None => Ok(()),
        }
    }

    async fn resume_deferred_emails(&self, connection: &MailerConnection) -> laravel::Result<u64> {
        self.resumed.lock().unwrap().push(connection.id);

        Ok(0)
    }
}

fn smtp_settings() -> ConnectionSettings {
    settings(json!({
        "host": "smtp.example.com",
        "port": 587,
        "username": "user",
        "password": "secret",
        "encryption": "tls",
        "from_email": "hello@example.com",
        "from_name": "Hello",
    }))
}

fn settings(value: Value) -> ConnectionSettings {
    serde_json::from_value::<BTreeMap<String, Value>>(value).unwrap()
}

async fn connection(team: &Team, name: &str, status: MailerConnectionStatus) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        name: name,
        mailer_type: MailerType::Smtp,
        smtp_setting: Some(smtp_settings()),
        status: status,
    })
    .await
}

async fn failed(connection: &mut MailerConnection, message: Value) -> laravel::Result<()> {
    connection
        .update()
        .exception_type(Some("RuntimeException".to_owned()))
        .exception_data(Some(json!({ "message": message })))
        .threw_at(Some(laravel::now()))
        .await?;

    Ok(())
}

fn payload() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Primary"),
        ("host", "smtp.example.com"),
        ("port", "587"),
        ("encryption", "tls"),
        ("from_email", "hello@example.com"),
    ]
}

fn toast(kind: &str, message: &str) -> Value {
    json!({ "type": kind, "message": message })
}

fn index_path(team: &Team) -> String {
    format!("/{}/mailer-connections", team.slug)
}

fn path(team: &Team, connection: &MailerConnection) -> String {
    format!("/{}/mailer-connections/{}", team.slug, connection.id)
}

async fn stored(team: &Team) -> laravel::Result<MailerConnection> {
    MailerConnection::query()
        .filter(MailerConnection::team_id.eq(team.id))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn guests_are_redirected_to_login_from_mailer_connections(app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;

    app.get(index_path(&team)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_access_mailer_connections(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let team = Team::factory().create().await?;

    app.get(index_path(&team)).acting_as(&user).await.assert_forbidden();
    app.post(index_path(&team))
        .acting_as(&user)
        .form(payload())
        .await
        .assert_forbidden();

    app.assert_database_empty("mailer_connections").await;

    Ok(())
}

#[laravel::test]
async fn members_list_only_their_teams_connections(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;

    connection(&team, "Primary", MailerConnectionStatus::Active).await?;
    connection(&other, "Hidden", MailerConnectionStatus::Active).await?;

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("mailer-connections/index")
        .has_count("connections", 1)
        .equals("connections.0.name", "Primary")
        .equals("connections.0.mailer_type", "Smtp")
        .equals("connections.0.mailer_type_label", "SMTP")
        .equals("connections.0.host", "smtp.example.com")
        .equals("connections.0.port", 587)
        .equals("connections.0.status", "Active")
        .equals("connections.0.status_label", "Active")
        .equals("connections.0.from_email", "hello@example.com")
        .equals("can.create", true)
        .missing("connections.0.smtp_setting")
        .missing("connections.0.password");

    Ok(())
}

#[laravel::test]
async fn members_create_a_connection_with_encrypted_settings(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    let mut form = payload();
    form.extend([
        ("username", "mailer-user"),
        ("password", "super-secret"),
        ("from_name", "Hello"),
    ]);

    app.post(index_path(&team))
        .acting_as(&user)
        .from(&index_path(&team))
        .form(form)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("mailer-connections/index")
        .flash("toast", toast("success", "Connection created."));

    let connection = stored(&team).await?;

    assert_eq!(connection.name, "Primary");
    assert_eq!(connection.user_id, Some(user.id));
    assert_eq!(connection.mailer_type, MailerType::Smtp);
    assert_eq!(connection.status, MailerConnectionStatus::Pending);

    let settings = connection.settings();

    assert_eq!(settings["host"], "smtp.example.com");
    assert_eq!(settings["port"], 587);
    assert_eq!(settings["username"], "mailer-user");
    assert_eq!(settings["password"], "super-secret");
    assert_eq!(settings["from_name"], "Hello");
    assert_eq!(settings["imap_host"], Value::Null);

    let id = connection.id;
    let raw = db::query!("SELECT smtp_setting FROM mailer_connections WHERE id = {id}")
        .scalar::<String>()
        .await?
        .unwrap();

    assert!(!raw.contains("super-secret") && !raw.contains("smtp.mailtrap.io") && !raw.contains("smtp.example.com"));

    Ok(())
}

#[laravel::test]
async fn the_connection_form_is_validated(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let back = index_path(&team);

    for (field, value) in [
        ("port", "0"),
        ("port", "65536"),
        ("encryption", "pigeon"),
        ("from_email", "not-an-email"),
        ("imap_encryption", "pigeon"),
        ("imap_port", "70000"),
    ] {
        let mut form: Vec<(&str, &str)> = payload().into_iter().filter(|(key, _)| *key != field).collect();
        form.push((field, value));

        app.post(&back)
            .acting_as(&user)
            .from(&back)
            .form(form)
            .await
            .assert_invalid(&[field]);
    }

    app.post(&back)
        .acting_as(&user)
        .from(&back)
        .form([("name", "")])
        .await
        .assert_invalid(&["name", "host", "port", "encryption", "from_email"]);

    app.assert_database_empty("mailer_connections").await;

    Ok(())
}

#[laravel::test]
async fn imap_settings_are_persisted_and_exposed_without_passwords(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    let mut form = payload();
    form.extend([
        ("imap_host", "imap.example.com"),
        ("imap_port", "993"),
        ("imap_encryption", "ssl"),
        ("imap_username", "imap-user"),
        ("imap_password", "imap-secret"),
    ]);

    app.post(index_path(&team))
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect();

    let settings = stored(&team).await?.settings();

    assert_eq!(settings["imap_host"], "imap.example.com");
    assert_eq!(settings["imap_port"], 993);
    assert_eq!(settings["imap_encryption"], "ssl");
    assert_eq!(settings["imap_username"], "imap-user");
    assert_eq!(settings["imap_password"], "imap-secret");

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("connections.0.imap_host", "imap.example.com")
        .equals("connections.0.imap_port", 993)
        .equals("connections.0.imap_encryption", "ssl")
        .equals("connections.0.imap_username", "imap-user")
        .missing("connections.0.password")
        .missing("connections.0.imap_password")
        .missing("connections.0.smtp_setting");

    Ok(())
}

#[laravel::test]
async fn updating_merges_settings_and_keeps_blank_passwords(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let mut existing = connection(&team, "Old", MailerConnectionStatus::Active).await?;

    let mut stored_settings = existing.settings();
    stored_settings.extend(settings(json!({
        "imap_host": "old-imap.example.com",
        "imap_port": 993,
        "imap_password": "old-imap-secret",
    })));
    existing.update().smtp_setting(Some(stored_settings)).await?;

    app.patch(path(&team, &existing))
        .acting_as(&user)
        .from(&index_path(&team))
        .form([
            ("name", "Renamed"),
            ("host", "new.example.com"),
            ("port", "465"),
            ("username", "new-user"),
            ("password", ""),
            ("encryption", "ssl"),
            ("from_email", "new@example.com"),
            ("from_name", "New"),
            ("imap_host", "new-imap.example.com"),
            ("imap_port", "143"),
            ("imap_encryption", "starttls"),
            ("imap_username", "new-imap-user"),
            ("imap_password", ""),
        ])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("success", "Connection updated."));

    let updated = MailerConnection::find_or_fail(existing.id).await?;
    let settings = updated.settings();

    assert_eq!(updated.name, "Renamed");
    assert_eq!(settings["host"], "new.example.com");
    assert_eq!(settings["port"], 465);
    assert_eq!(settings["username"], "new-user");
    assert_eq!(settings["encryption"], "ssl");
    assert_eq!(settings["password"], "secret");
    assert_eq!(settings["imap_host"], "new-imap.example.com");
    assert_eq!(settings["imap_port"], 143);
    assert_eq!(settings["imap_encryption"], "starttls");
    assert_eq!(settings["imap_username"], "new-imap-user");
    assert_eq!(settings["imap_password"], "old-imap-secret");

    Ok(())
}

#[laravel::test]
async fn members_set_and_clear_the_sending_caps(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let back = index_path(&team);

    let mut form = payload();
    form.extend([("sending_limit", "50"), ("min_seconds_between_sends", "90")]);

    app.post(&back).acting_as(&user).form(form).await.assert_valid(&[]);

    let existing = stored(&team).await?;

    assert_eq!(existing.sending_limit, Some(50));
    assert_eq!(existing.min_seconds_between_sends, Some(90));

    let route = path(&team, &existing);

    for (limit, gap) in [("0", "-1"), ("4294967296", "4294967296")] {
        let mut form = payload();
        form.extend([("sending_limit", limit), ("min_seconds_between_sends", gap)]);

        app.patch(&route)
            .acting_as(&user)
            .from(&back)
            .form(form)
            .await
            .assert_invalid(&["sending_limit", "min_seconds_between_sends"]);
    }

    let mut form = payload();
    form.extend([("sending_limit", ""), ("min_seconds_between_sends", "")]);

    app.patch(&route).acting_as(&user).form(form).await.assert_valid(&[]);

    let cleared = MailerConnection::find_or_fail(existing.id).await?;

    assert_eq!((cleared.sending_limit, cleared.min_seconds_between_sends), (None, None));

    Ok(())
}

#[laravel::test]
async fn members_delete_a_connection(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let existing = connection(&team, "Primary", MailerConnectionStatus::Active).await?;

    app.delete(path(&team, &existing))
        .acting_as(&user)
        .from(&index_path(&team))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("success", "Connection deleted."));

    app.assert_database_missing("mailer_connections", json!({ "id": existing.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_connection_of_another_team_is_not_found(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = connection(&other, "Other", MailerConnectionStatus::Pending).await?;
    let gateway = Arc::new(FakeGateway::default());

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    let route = path(&team, &foreign);

    app.patch(&route)
        .acting_as(&user)
        .form(payload())
        .await
        .assert_not_found();
    app.delete(&route).acting_as(&user).await.assert_not_found();
    app.post(format!("{route}/verify"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put(format!("{route}/signature"))
        .acting_as(&user)
        .form([("signature_id", "")])
        .await
        .assert_not_found();

    assert!(gateway.verified.lock().unwrap().is_empty());
    app.assert_database_has("mailer_connections", json!({ "id": foreign.id, "name": "Other" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_page_lists_signatures_and_each_connections_signature(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let alex = create!(Signature {
        team_id: team.id,
        name: "Alex",
        body: "<p>Alex</p>"
    })
    .await?;
    create!(Signature {
        team_id: team.id,
        name: "Team",
        body: "<p>Team</p>",
        is_default: true
    })
    .await?;
    let other = Team::factory().create().await?;
    create!(Signature {
        team_id: other.id,
        name: "Hidden",
        body: "<p>Hidden</p>"
    })
    .await?;

    let mut existing = connection(&team, "Primary", MailerConnectionStatus::Active).await?;
    existing.update().signature_id(Some(alex.id)).await?;

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("connections.0.signature_id", alex.id)
        .has_count("signatures", 2)
        .equals("signatures.0.name", "Team")
        .equals("signatures.0.is_default", true)
        .equals("signatures.1.name", "Alex")
        .missing("signatures.0.body");

    Ok(())
}

#[laravel::test]
async fn members_assign_and_clear_a_signature_for_any_mailer_type(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let signature = create!(Signature {
        team_id: team.id,
        name: "Alex",
        body: "<p>Alex</p>"
    })
    .await?;
    let mut gmail = connection(&team, "Gmail", MailerConnectionStatus::Active).await?;
    gmail.update().mailer_type(MailerType::Gmail).await?;

    let route = format!("{}/signature", path(&team, &gmail));

    app.put(&route)
        .acting_as(&user)
        .from(&index_path(&team))
        .form([("signature_id", signature.id.to_string())])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("success", "Signature updated."));

    assert_eq!(
        MailerConnection::find_or_fail(gmail.id).await?.signature_id,
        Some(signature.id)
    );

    app.put(&route)
        .acting_as(&user)
        .form([("signature_id", "")])
        .await
        .assert_redirect();

    assert_eq!(MailerConnection::find_or_fail(gmail.id).await?.signature_id, None);

    Ok(())
}

#[laravel::test]
async fn a_connection_cannot_use_another_teams_signature(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;
    let foreign = create!(Signature {
        team_id: other.id,
        name: "Hidden",
        body: "<p>Hidden</p>"
    })
    .await?;
    let existing = connection(&team, "Primary", MailerConnectionStatus::Active).await?;

    app.put(format!("{}/signature", path(&team, &existing)))
        .acting_as(&user)
        .from(&index_path(&team))
        .form([("signature_id", foreign.id.to_string())])
        .await
        .assert_invalid(&["signature_id"]);

    assert_eq!(MailerConnection::find_or_fail(existing.id).await?.signature_id, None);

    Ok(())
}

#[laravel::test]
async fn deleting_a_signature_clears_it_from_connections(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let signature = create!(Signature {
        team_id: team.id,
        name: "Alex",
        body: "<p>Alex</p>"
    })
    .await?;
    let mut existing = connection(&team, "Primary", MailerConnectionStatus::Active).await?;
    existing.update().signature_id(Some(signature.id)).await?;

    app.delete(format!("/{}/signatures/{}", team.slug, signature.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(MailerConnection::find_or_fail(existing.id).await?.signature_id, None);

    Ok(())
}

#[laravel::test]
async fn verifying_a_reachable_connection_marks_it_active_and_clears_the_error(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let gateway = Arc::new(FakeGateway::default());

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    for status in [MailerConnectionStatus::Pending, MailerConnectionStatus::Deactivated] {
        let mut existing = connection(&team, "Primary", status).await?;
        failed(&mut existing, json!("Previous failure")).await?;

        app.post(format!("{}/verify", path(&team, &existing)))
            .acting_as(&user)
            .from(&index_path(&team))
            .follow_redirects()
            .await
            .assert_inertia()
            .flash("toast", toast("success", "Connection verified."));

        let verified = MailerConnection::find_or_fail(existing.id).await?;

        assert_eq!(verified.status, MailerConnectionStatus::Active);
        assert!(verified.exception_type.is_none() && verified.exception_data.is_none() && verified.threw_at.is_none());
        assert!(gateway.resumed.lock().unwrap().contains(&existing.id));
    }

    Ok(())
}

#[laravel::test]
async fn verifying_a_fresh_pending_connection_marks_it_active(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let existing = connection(&team, "Primary", MailerConnectionStatus::Pending).await?;

    app.swap_as(Arc::new(FakeGateway::default()) as Arc<dyn MailerGateway>);

    app.post(format!("{}/verify", path(&team, &existing)))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(
        MailerConnection::find_or_fail(existing.id).await?.status,
        MailerConnectionStatus::Active
    );

    Ok(())
}

#[laravel::test]
async fn verifying_an_unreachable_connection_deactivates_it_and_stores_the_error(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let existing = connection(&team, "Primary", MailerConnectionStatus::Pending).await?;
    let gateway = FakeGateway::failing_verification("Connection refused");

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    app.post(format!("{}/verify", path(&team, &existing)))
        .acting_as(&user)
        .from(&index_path(&team))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("error", "Connection refused"));

    let failed = MailerConnection::find_or_fail(existing.id).await?;

    assert_eq!(failed.status, MailerConnectionStatus::Deactivated);
    assert_eq!(failed.exception_type.as_deref(), Some("RuntimeException"));
    assert_eq!(failed.exception_data, Some(json!({ "message": "Connection refused" })));
    assert!(failed.threw_at.is_some());
    assert!(gateway.resumed.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn sent_today_reads_the_counter_the_daily_cap_enforces(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    // The window is still open for the first, second and fourth: the counter is today's. The third
    // window has passed, so its counter is yesterday's and must not show.
    for (name, sent, window) in [
        ("A inside window", 142, Some(8.hours())),
        ("B quiet", 0, Some(8.hours())),
        ("C stale window", 99, Some(-1.day())),
        ("D at cap", 400, Some(8.hours())),
    ] {
        let mut existing = connection(&team, name, MailerConnectionStatus::Active).await?;
        existing
            .update()
            .sending_limit(Some(400))
            .sent_count(sent)
            .sending_limit_refreshed_at(window.map(|window| laravel::now() + window))
            .await?;
    }

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("connections", 4)
        .equals("connections.0.sent_today", 142)
        .equals("connections.1.sent_today", 0)
        .equals("connections.2.sent_today", 0)
        .equals("connections.3.sent_today", 400);

    Ok(())
}

#[laravel::test]
async fn a_connection_that_never_refreshed_its_window_reports_zero_sent_today(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let mut existing = connection(&team, "A never rolled", MailerConnectionStatus::Active).await?;
    existing.update().sent_count(250).await?;

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("connections.0.sent_today", 0)
        .equals("connections.0.sending_limit", Value::Null);

    Ok(())
}

#[laravel::test]
async fn each_connection_exposes_its_display_status(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    connection(&team, "A verified", MailerConnectionStatus::Active).await?;
    let mut broken = connection(&team, "B failed", MailerConnectionStatus::Active).await?;
    failed(&mut broken, json!("535 Authentication failed.")).await?;
    connection(&team, "C pending", MailerConnectionStatus::Pending).await?;
    connection(&team, "D deactivated", MailerConnectionStatus::Deactivated).await?;
    connection(&team, "E disconnected", MailerConnectionStatus::Disconnected).await?;

    let response = app.get(index_path(&team)).acting_as(&user).await;
    let page = response.assert_inertia();

    page.has_count("connections", 5);

    for (index, display, attention) in [
        (0, "Verified", false),
        (1, "Failed", true),
        (2, "Pending", true),
        (3, "Deactivated", true),
        (4, "Disconnected", true),
    ] {
        page.equals(&format!("connections.{index}.display_status"), display)
            .equals(&format!("connections.{index}.display_status_label"), display)
            .equals(&format!("connections.{index}.needs_attention"), attention);
    }

    page.equals("connections.0.last_error_message", Value::Null)
        .equals("connections.1.last_error_message", "535 Authentication failed.");

    Ok(())
}

#[laravel::test]
async fn the_stored_failure_message_is_trimmed_and_capped(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    for (name, message) in [
        (
            "A provider echo",
            json!(
                "Client error: `POST https://oauth2.example/token` resulted in a `401 Unauthorized` response: {\"error\":\"invalid_client\",\"error_description\":\"Unauthorized\"}"
            ),
        ),
        ("B long message", json!("S".repeat(900))),
        ("C empty", json!("   ")),
        ("D array", json!(["not", "a", "string"])),
    ] {
        let mut existing = connection(&team, name, MailerConnectionStatus::Active).await?;
        failed(&mut existing, message).await?;
    }

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("connections", 4)
        .equals(
            "connections.0.last_error_message",
            "Client error: `POST https://oauth2.example/token` resulted in a `401 Unauthorized`; invalid_client: Unauthorized",
        )
        .equals("connections.1.last_error_message", format!("{}...", "S".repeat(300)))
        .equals("connections.2.last_error_message", Value::Null)
        .equals("connections.3.last_error_message", Value::Null);

    Ok(())
}

fn redirect_path(team: &Team, provider: &str) -> String {
    format!("{}/oauth/{provider}", index_path(team))
}

fn session_for(team: &Team, user: &User, provider: &str, state: &str) -> Value {
    json!({ "mailer_oauth": { "team_id": team.id, "user_id": user.id, "provider": provider, "state": state } })
}

fn tokens(email: &str, name: Option<&str>, access: &str, refresh: &str) -> OAuthTokens {
    OAuthTokens {
        access_token: access.to_owned(),
        refresh_token: Some(refresh.to_owned()),
        expires_at: "2030-01-01T00:00:00+00:00".to_owned(),
        scope: Some("email profile".to_owned()),
        email: email.to_owned(),
        name: name.map(str::to_owned),
        provider_user_id: "google-sub-1".to_owned(),
    }
}

#[laravel::test]
async fn guests_are_redirected_to_login_from_the_oauth_redirect(app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;

    app.get(redirect_path(&team, "gmail"))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_oauth_redirect_is_not_found_for_unconfigured_or_unknown_providers(
    app: Application,
) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.get(redirect_path(&team, "gmail"))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.swap_as(FakeGateway::configured() as Arc<dyn MailerGateway>);

    app.get(redirect_path(&team, "yahoo"))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_oauth_redirect_sends_members_to_the_provider(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let gateway = FakeGateway::configured();

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    for provider in ["gmail", "outlook"] {
        app.get(redirect_path(&team, provider))
            .acting_as(&user)
            .await
            .assert_redirect();

        let state = gateway.states.lock().unwrap().last().cloned().unwrap();

        assert_eq!(state.len(), 40);

        app.get(redirect_path(&team, provider))
            .acting_as(&user)
            .await
            .assert_session_where("mailer_oauth", |pending: Value| {
                pending["team_id"] == team.id && pending["user_id"] == user.id && pending["provider"] == provider
            });
    }

    Ok(())
}

#[laravel::test]
async fn the_connections_page_reports_which_providers_are_configured(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("oauth.gmail", false)
        .equals("oauth.outlook", false);

    app.swap_as(FakeGateway::configured() as Arc<dyn MailerGateway>);

    app.get(index_path(&team))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("oauth.gmail", true)
        .equals("oauth.outlook", true);

    Ok(())
}

#[laravel::test]
async fn the_google_callback_creates_an_active_gmail_connection(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let gateway = FakeGateway::with_tokens(Ok(tokens(
        "Ada@Gmail.com",
        Some("Ada Lovelace"),
        "access-1",
        "refresh-1",
    )));

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    app.get("/oauth/google/callback?code=auth-code&state=valid-state")
        .acting_as(&user)
        .with_session(session_for(&team, &user, "gmail", "valid-state"))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("mailer-connections/index")
        .flash("toast", toast("success", "Connected."))
        .equals("connections.0.from_email", "ada@gmail.com")
        .equals("connections.0.from_name", "Ada Lovelace")
        .equals("oauth.gmail", true)
        .missing("connections.0.access_token")
        .missing("connections.0.refresh_token");

    let connection = stored(&team).await?;
    let settings = connection.settings();

    assert_eq!(*gateway.exchanged.lock().unwrap(), ["auth-code"]);
    assert_eq!(connection.mailer_type, MailerType::Gmail);
    assert_eq!(connection.status, MailerConnectionStatus::Active);
    assert_eq!(connection.name, "Ada Lovelace");
    assert_eq!(connection.user_id, Some(user.id));
    assert_eq!(settings["email"], "ada@gmail.com");
    assert_eq!(settings["access_token"], "access-1");
    assert_eq!(settings["refresh_token"], "refresh-1");

    Ok(())
}

#[laravel::test]
async fn the_google_callback_reconnects_the_same_email_and_updates_tokens(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let mut existing = connection(&team, "Old Name", MailerConnectionStatus::Deactivated).await?;
    existing
        .update()
        .mailer_type(MailerType::Gmail)
        .smtp_setting(Some(settings(json!({
            "email": "ada@gmail.com",
            "from_email": "ada@gmail.com",
            "access_token": "old-access",
            "refresh_token": "old-refresh",
        }))))
        .exception_type(Some("RuntimeException".to_owned()))
        .exception_data(Some(json!({ "message": "Revoked" })))
        .await?;

    let gateway = FakeGateway::with_tokens(Ok(tokens(
        "ada@gmail.com",
        Some("Ada Lovelace"),
        "access-2",
        "refresh-2",
    )));

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    app.get("/oauth/google/callback?code=auth-code&state=valid-state")
        .acting_as(&user)
        .with_session(session_for(&team, &user, "gmail", "valid-state"))
        .await
        .assert_redirect_to(index_path(&team));

    app.assert_database_count("mailer_connections", 1).await;

    let reconnected = MailerConnection::find_or_fail(existing.id).await?;
    let settings = reconnected.settings();

    assert_eq!(reconnected.status, MailerConnectionStatus::Active);
    assert_eq!(reconnected.name, "Ada Lovelace");
    assert_eq!(settings["access_token"], "access-2");
    assert_eq!(settings["refresh_token"], "refresh-2");
    assert!(reconnected.exception_type.is_none() && reconnected.exception_data.is_none());
    assert_eq!(*gateway.resumed.lock().unwrap(), [existing.id]);

    Ok(())
}

#[laravel::test]
async fn the_microsoft_callback_creates_an_active_outlook_connection(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.swap_as(
        FakeGateway::with_tokens(Ok(tokens("ada@outlook.com", None, "ms-access", "ms-refresh")))
            as Arc<dyn MailerGateway>,
    );

    app.get("/oauth/microsoft/callback?code=auth-code&state=ms-state")
        .acting_as(&user)
        .with_session(session_for(&team, &user, "outlook", "ms-state"))
        .await
        .assert_redirect_to(index_path(&team));

    let connection = stored(&team).await?;

    assert_eq!(connection.mailer_type, MailerType::Outlook);
    assert_eq!(connection.status, MailerConnectionStatus::Active);
    assert_eq!(connection.name, "ada@outlook.com");
    assert_eq!(connection.settings()["access_token"], "ms-access");

    Ok(())
}

#[laravel::test]
async fn the_callback_rejects_a_bad_state_provider_or_user(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let stranger = User::factory().create().await?;
    let gateway = FakeGateway::with_tokens(Ok(tokens("ada@gmail.com", None, "access", "refresh")));

    app.swap_as(Arc::clone(&gateway) as Arc<dyn MailerGateway>);

    let cases = [
        (
            "/oauth/google/callback?code=auth-code&state=wrong-state",
            session_for(&team, &user, "gmail", "expected-state"),
            "OAuth state validation failed.",
        ),
        (
            "/oauth/google/callback?code=auth-code&state=expected-state",
            session_for(&team, &user, "outlook", "expected-state"),
            "OAuth state validation failed.",
        ),
        (
            "/oauth/google/callback?state=expected-state",
            session_for(&team, &user, "gmail", "expected-state"),
            "OAuth authorization was cancelled or incomplete.",
        ),
        (
            "/oauth/google/callback?code=auth-code&state=expected-state",
            session_for(&team, &stranger, "gmail", "expected-state"),
            "OAuth session did not match the signed-in user.",
        ),
    ];

    for (url, session, message) in cases {
        app.get(url)
            .acting_as(&user)
            .with_session(session)
            .follow_redirects()
            .await
            .assert_inertia()
            .component("mailer-connections/index")
            .flash("toast", toast("error", message));
    }

    app.assert_database_empty("mailer_connections").await;
    assert!(gateway.exchanged.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn a_callback_without_a_session_goes_home_with_an_error(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/oauth/google/callback?code=auth-code&state=whatever")
        .acting_as(&user)
        .await
        .assert_redirect_to("/");

    app.get("/oauth/google/callback").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_failed_code_exchange_reports_the_provider_message(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;

    app.swap_as(
        FakeGateway::with_tokens(Err(ProviderFailure::runtime("invalid_grant: Bad code"))) as Arc<dyn MailerGateway>,
    );

    app.get("/oauth/google/callback?code=bad&state=valid-state")
        .acting_as(&user)
        .with_session(session_for(&team, &user, "gmail", "valid-state"))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("error", "invalid_grant: Bad code"));

    app.assert_database_empty("mailer_connections").await;

    Ok(())
}

#[laravel::test]
async fn every_member_role_can_manage_connections(app: Application) -> laravel::Result<()> {
    // Every member may manage connections, as the PHP policy allowed: even the lowest role can create.
    let user = User::factory().create().await?;
    let team = support::team_for(&user, TeamRole::Member).await?;

    app.post(index_path(&team))
        .acting_as(&user)
        .form(payload())
        .await
        .assert_redirect();

    assert_eq!(stored(&team).await?.user_id, Some(user.id));

    Ok(())
}
