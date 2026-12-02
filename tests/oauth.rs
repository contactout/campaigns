mod support;

use app::models::{MailerConnection, MailerType, Team};
use app::services::mail::{MailError, MailErrorKind, SendFailureClassifier, SendFailureType, verify_connection};
use app::services::oauth::{OAuthTokenManager, google, microsoft};
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};
use support::mail::{FakeGmail, FakeVerifier, connection, oauth_settings, smtp_settings};

fn google_app() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "google-client-id")
        .with_env("GOOGLE_CLIENT_SECRET", "google-client-secret")
        .with_env("GOOGLE_REDIRECT_URI", "https://campaigns.test/oauth/google/callback")
        .create()
}

fn microsoft_app() -> Application {
    app::testing::configure()
        .with_env("MICROSOFT_CLIENT_ID", "ms-client-id")
        .with_env("MICROSOFT_CLIENT_SECRET", "ms-client-secret")
        .with_env("MICROSOFT_TENANT", "contoso")
        .create()
}

fn in_seconds(seconds: i64) -> String {
    laravel::now()
        .timestamp()
        .checked_add(seconds.seconds())
        .unwrap()
        .to_string()
}

fn settings(email: &str, expires_in: i64) -> Value {
    let mut settings = oauth_settings(email);

    settings["access_token"] = json!("old-access");
    settings["expires_at"] = json!(in_seconds(expires_in));

    settings
}

async fn reload(connection: &MailerConnection) -> laravel::Result<MailerConnection> {
    MailerConnection::find_or_fail(connection.id).await
}

fn json_response(status: u16, body: Value) -> client::FakeResponse {
    client::response().status(status).json(body)
}

#[laravel::test(app = google_app)]
async fn the_token_manager_refreshes_tokens_that_expire_within_60_seconds(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Gmail, settings("user@gmail.com", 30)).await?;

    let http = client::fake().with(
        "oauth2.googleapis.com/token",
        json_response(
            200,
            json!({ "access_token": "new-access", "expires_in": 3600, "scope": "email" }),
        ),
    );

    let token = OAuthTokenManager.access_token(&connection).await.unwrap();

    assert_eq!(token, "new-access");

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let data = request.data();

        request.url() == "https://oauth2.googleapis.com/token"
            && data["grant_type"] == "refresh_token"
            && data["refresh_token"] == "refresh-token"
            && data["client_id"] == "google-client-id"
            && data["client_secret"] == "google-client-secret"
    });

    let stored = reload(&connection).await?;

    assert_eq!(stored.setting("access_token").as_deref(), Some("new-access"));
    assert_eq!(stored.setting("refresh_token").as_deref(), Some("refresh-token"));
    assert_eq!(stored.setting("scope").as_deref(), Some("email"));
    assert_eq!(stored.setting("email").as_deref(), Some("user@gmail.com"));

    let expires_at = stored.setting("expires_at").unwrap().parse::<Timestamp>().unwrap();

    assert!(expires_at > laravel::now().timestamp().checked_add(3500.seconds()).unwrap());

    Ok(())
}

#[laravel::test(app = google_app)]
async fn the_token_manager_keeps_a_token_that_is_not_about_to_expire(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Gmail, settings("user@gmail.com", 600)).await?;
    let http = client::fake();

    assert_eq!(OAuthTokenManager.access_token(&connection).await.unwrap(), "old-access");

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = microsoft_app)]
async fn the_token_manager_stores_a_rotated_microsoft_refresh_token(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Outlook, settings("user@outlook.com", -5)).await?;

    let http = client::fake().with(
        "login.microsoftonline.com/contoso/oauth2/v2.0/token",
        json_response(
            200,
            json!({ "access_token": "ms-new", "refresh_token": "ms-rotated", "expires_in": "1800", "scope": "Mail.Send" }),
        ),
    );

    assert_eq!(OAuthTokenManager.access_token(&connection).await.unwrap(), "ms-new");

    http.assert_sent(|request| {
        let data = request.data();

        data["client_id"] == "ms-client-id"
            && data["refresh_token"] == "refresh-token"
            && data["scope"] == "openid offline_access profile User.Read Mail.Send Mail.Read"
    });

    let stored = reload(&connection).await?;

    assert_eq!(stored.setting("refresh_token").as_deref(), Some("ms-rotated"));
    assert_eq!(stored.setting("scope").as_deref(), Some("Mail.Send"));

    Ok(())
}

#[laravel::test(app = google_app)]
async fn a_revoked_refresh_token_is_classified_as_a_connection_failure(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Gmail, settings("user@gmail.com", -60)).await?;

    let _http = client::fake().with(
        "oauth2.googleapis.com/token",
        json_response(
            400,
            json!({ "error": "invalid_grant", "error_description": "Token has been expired or revoked." }),
        ),
    );

    let error = OAuthTokenManager.access_token(&connection).await.unwrap_err();

    assert_eq!(error.message, "Google token refresh failed.");
    assert_eq!(
        error.kind,
        MailErrorKind::Http {
            status: 400,
            error_code: Some("invalid_grant".to_owned()),
        }
    );
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Connection);

    // Nothing was saved for the failed refresh.
    assert_eq!(
        reload(&connection).await?.setting("access_token").as_deref(),
        Some("old-access")
    );

    Ok(())
}

#[laravel::test]
async fn the_token_manager_reports_missing_credentials(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;

    let mut no_access = settings("user@gmail.com", 600);
    no_access["access_token"] = json!("");

    let mut no_refresh = settings("user@gmail.com", -60);
    no_refresh.as_object_mut().unwrap().remove("refresh_token");

    let mut no_expiry = settings("user@gmail.com", 600);
    no_expiry.as_object_mut().unwrap().remove("expires_at");
    no_expiry["refresh_token"] = json!("");

    for (settings, expected) in [
        (no_access, "Mailer connection is missing an access token."),
        (no_refresh, "Mailer connection is missing a refresh token."),
        (no_expiry, "Mailer connection is missing a refresh token."),
    ] {
        let connection = connection(&team, MailerType::Gmail, settings).await?;
        let error = OAuthTokenManager.access_token(&connection).await.unwrap_err();

        assert_eq!(error.kind, MailErrorKind::Authentication);
        assert_eq!(error.message, expected);
        assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Connection);
    }

    let smtp = connection(&team, MailerType::Smtp, settings("user@example.com", -60)).await?;
    let error = OAuthTokenManager.access_token(&smtp).await.unwrap_err();

    assert_eq!(error.message, "Mailer connection does not support OAuth token refresh.");

    Ok(())
}

#[laravel::test]
async fn the_clients_are_not_configured_without_credentials(_app: Application) {
    assert!(!google::configured());
    assert!(!microsoft::configured());
}

#[laravel::test(app = google_app)]
async fn the_google_authorization_url_asks_for_offline_gmail_access(_app: Application) {
    assert!(google::configured());

    let url = google::authorize_url("state 1");

    assert!(
        url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"),
        "{url}"
    );

    for expected in [
        "client_id=google-client-id",
        "redirect_uri=https%3A%2F%2Fcampaigns.test%2Foauth%2Fgoogle%2Fcallback",
        "response_type=code",
        "scope=openid+email+profile+https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fgmail.send+https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fgmail.readonly",
        "access_type=offline",
        "prompt=consent",
        "include_granted_scopes=true",
        "state=state+1",
    ] {
        assert!(url.contains(expected), "{expected} in {url}");
    }
}

#[laravel::test(app = microsoft_app)]
async fn the_microsoft_authorization_url_uses_the_configured_tenant(_app: Application) {
    assert!(microsoft::configured());

    let url = microsoft::authorize_url("abc");

    assert!(
        url.starts_with("https://login.microsoftonline.com/contoso/oauth2/v2.0/authorize?"),
        "{url}"
    );

    for expected in [
        "client_id=ms-client-id",
        "response_type=code",
        "scope=openid+offline_access+profile+User.Read+Mail.Send+Mail.Read",
        "response_mode=query",
        "state=abc",
    ] {
        assert!(url.contains(expected), "{expected} in {url}");
    }
}

#[laravel::test]
async fn the_microsoft_tenant_defaults_to_common(_app: Application) {
    assert!(
        microsoft::authorize_url("abc").starts_with("https://login.microsoftonline.com/common/oauth2/v2.0/authorize?")
    );
}

#[laravel::test(app = google_app)]
async fn google_exchanges_a_code_for_tokens_and_the_account(_app: Application) {
    let http = client::fake()
        .with(
            "oauth2.googleapis.com/token",
            json_response(
                200,
                json!({
                    "access_token": "g-access",
                    "refresh_token": "g-refresh",
                    "expires_in": 3599,
                    "scope": "openid email",
                }),
            ),
        )
        .with(
            "www.googleapis.com/oauth2/v3/userinfo",
            json_response(200, json!({ "email": "ada@gmail.com", "name": "Ada", "sub": "1234" })),
        );

    let exchange = google::exchange_code("the-code").await.unwrap();

    assert_eq!(exchange.access_token, "g-access");
    assert_eq!(exchange.refresh_token.as_deref(), Some("g-refresh"));
    assert_eq!(exchange.scope.as_deref(), Some("openid email"));
    assert_eq!(exchange.email, "ada@gmail.com");
    assert_eq!(exchange.name.as_deref(), Some("Ada"));
    assert_eq!(exchange.provider_user_id, "1234");

    let expires_at = exchange.expires_at.parse::<Timestamp>().unwrap();

    assert!(expires_at > laravel::now().timestamp().checked_add(3500.seconds()).unwrap());
    assert!(exchange.expires_at.ends_with("+00:00"), "{}", exchange.expires_at);

    http.assert_sent(|request| {
        let data = request.data();

        request.url() == "https://oauth2.googleapis.com/token"
            && data["code"] == "the-code"
            && data["grant_type"] == "authorization_code"
            && data["redirect_uri"] == "https://campaigns.test/oauth/google/callback"
    });
    http.assert_sent(|request| {
        request.url() == "https://www.googleapis.com/oauth2/v3/userinfo"
            && request.has_header("authorization", "Bearer g-access")
    });
}

#[laravel::test(app = google_app)]
async fn google_reports_each_way_an_exchange_can_fail(_app: Application) {
    let expectations: [(Option<client::FakeResponse>, &str); 2] = [
        (
            Some(json_response(400, json!({ "error": "invalid_grant" }))),
            "Google token exchange failed.",
        ),
        (
            Some(json_response(200, json!({ "refresh_token": "only" }))),
            "Google token exchange returned an invalid response.",
        ),
    ];

    for (response, message) in expectations {
        let _http = client::fake().with("oauth2.googleapis.com/token", response.unwrap());

        let error = google::exchange_code("code").await.unwrap_err();

        assert_eq!(error.message, message);
        assert_eq!(error.kind, MailErrorKind::Runtime);
    }

    let _http = client::fake()
        .with(
            "oauth2.googleapis.com/token",
            json_response(200, json!({ "access_token": "a" })),
        )
        .with(
            "www.googleapis.com/oauth2/v3/userinfo",
            json_response(200, json!({ "email": "ada@gmail.com" })),
        );

    assert_eq!(
        google::exchange_code("code").await.unwrap_err().message,
        "Google userinfo returned an invalid response."
    );
}

#[laravel::test(app = microsoft_app)]
async fn microsoft_exchanges_a_code_and_falls_back_to_the_principal_name(_app: Application) {
    let http = client::fake()
        .with(
            "login.microsoftonline.com/contoso/oauth2/v2.0/token",
            json_response(
                200,
                json!({ "access_token": "ms-access", "refresh_token": "ms-refresh" }),
            ),
        )
        .with(
            "graph.microsoft.com/v1.0/me",
            json_response(
                200,
                json!({ "id": "ms-1", "userPrincipalName": "ada@contoso.com", "displayName": "Ada" }),
            ),
        );

    let exchange = microsoft::exchange_code("the-code").await.unwrap();

    assert_eq!(exchange.email, "ada@contoso.com");
    assert_eq!(exchange.name.as_deref(), Some("Ada"));
    assert_eq!(exchange.provider_user_id, "ms-1");
    assert_eq!(exchange.refresh_token.as_deref(), Some("ms-refresh"));
    assert_eq!(exchange.scope, None);

    // Without `expires_in` the token is good for an hour.
    let expires_at = exchange.expires_at.parse::<Timestamp>().unwrap();

    assert!(expires_at > laravel::now().timestamp().checked_add(3500.seconds()).unwrap());
    assert!(expires_at <= laravel::now().timestamp().checked_add(3600.seconds()).unwrap());

    http.assert_sent(|request: &Request| {
        let data = request.data();

        data["grant_type"] == "authorization_code"
            && data["redirect_uri"]
                .as_str()
                .is_some_and(|uri| uri.ends_with("/oauth/microsoft/callback"))
    });
}

#[laravel::test(app = microsoft_app)]
async fn microsoft_reports_a_profile_without_an_address(_app: Application) {
    let _http = client::fake().with(
        "graph.microsoft.com/v1.0/me",
        json_response(200, json!({ "id": "ms-1" })),
    );

    assert_eq!(
        microsoft::profile("token").await.unwrap_err().message,
        "Microsoft Graph profile did not include an email address."
    );
}

#[laravel::test]
async fn verifying_an_smtp_connection_asks_the_verifier(app: Application) -> laravel::Result<()> {
    let verifier = FakeVerifier::install(&app);
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Smtp, smtp_settings()).await?;

    verify_connection(&connection).await.unwrap();

    assert_eq!(*verifier.calls.lock().unwrap(), 1);

    *verifier.failure.lock().unwrap() = Some(MailError::runtime(
        "The SMTP server at tcp://smtp.example.com:587 did not return a valid greeting.",
    ));

    let error = verify_connection(&connection).await.unwrap_err();

    assert_eq!(error.class_name(), "RuntimeException");

    Ok(())
}

#[laravel::test]
async fn verifying_a_gmail_connection_fetches_the_profile(app: Application) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Gmail, oauth_settings("user@gmail.com")).await?;

    verify_connection(&connection).await.unwrap();

    *gmail.profile_failure.lock().unwrap() = Some(MailError::runtime("Gmail profile request failed: nope"));

    assert_eq!(
        verify_connection(&connection).await.unwrap_err().message,
        "Gmail profile request failed: nope"
    );

    Ok(())
}

#[laravel::test]
async fn verifying_an_outlook_connection_fetches_the_graph_profile(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let connection = connection(&team, MailerType::Outlook, oauth_settings("user@outlook.com")).await?;

    let http = client::fake().with(
        "graph.microsoft.com/v1.0/me",
        json_response(
            200,
            json!({ "id": "ms-1", "mail": "user@outlook.com", "displayName": "User" }),
        ),
    );

    verify_connection(&connection).await.unwrap();

    http.assert_sent(|request| {
        request.url() == "https://graph.microsoft.com/v1.0/me"
            && request.has_header("authorization", "Bearer access-token")
    });

    let _http = client::fake().with("graph.microsoft.com/v1.0/me", json_response(401, json!({})));

    assert_eq!(
        verify_connection(&connection).await.unwrap_err().message,
        "Microsoft Graph profile request failed."
    );

    Ok(())
}
