//! The edge the application trusts: which proxies may describe a client's address and which
//! hosts it answers in production.
mod support;

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

/// A production application without the test database: `refresh_database` refuses to drop tables
/// outside the testing environment, and the host check is what runs.
fn production_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_ENV", "production")
        .with_env("APP_URL", "https://mail.example.com")
        .with_env("TRUSTED_HOSTS", "internal.example.net")
        .create()
}

/// A login attempt through `proxy` claiming to come from `client`.
async fn login_from(app: &Application, proxy: [u8; 4], client: &str) -> TestResponse {
    app.post("/login")
        .with_ip(proxy)
        .header("x-forwarded-for", client)
        .form([("email", "ada@example.com"), ("password", "wrong-password")])
        .await
}

#[laravel::test]
async fn forwarded_headers_are_trusted_only_from_private_network_proxies(app: Application) -> laravel::Result<()> {
    // Five failures are allowed per minute per address. Behind a trusted proxy the address is the
    // one the proxy names, so that client runs out of attempts...
    for _ in 0..5 {
        login_from(&app, [172, 18, 0, 5], "203.0.113.9").await.assert_guest();
    }

    login_from(&app, [172, 18, 0, 5], "203.0.113.9")
        .await
        .assert_too_many_requests();

    // Another client of the same proxy has its own allowance.
    login_from(&app, [172, 18, 0, 5], "198.51.100.20").await.assert_guest();

    // The header means nothing from an address outside the trusted networks: the proxy itself is
    // the client, so the exhausted forward address is not reused.
    login_from(&app, [198, 51, 100, 7], "203.0.113.9").await.assert_guest();

    Ok(())
}

#[laravel::test(app = production_app)]
async fn requests_for_untrusted_hosts_are_rejected_in_production(app: Application) {
    assert_eq!(app.config().app.env.as_str(), "production");
    assert_eq!(app.config().app.url, "https://mail.example.com");

    // No `refresh_database` outside the testing environment, so the pages read the application's
    // own database and the test has to migrate it.
    app.command("migrate --force").await.assert_successful();

    app.get("https://mail.example.com/login").await.assert_ok();
    app.get("https://internal.example.net/login").await.assert_ok();
    app.get("http://127.0.0.1/login").await.assert_ok();
    app.get("https://evil.example.org/login").await.assert_bad_request();
}
