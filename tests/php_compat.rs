//! Data written by the PHP application must keep working after the upgrade. The fixture was produced
//! by the PHP application with a throwaway key (see `docs/php-port`)...
use laravel::crypt::{Cipher, Encrypter};
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/php_compat.json")).unwrap()
}

fn encrypter(fixture: &Value) -> Encrypter {
    Encrypter::new(fixture["key"].as_str().unwrap(), Cipher::Aes256Cbc).unwrap()
}

#[test]
fn php_encrypted_array_casts_decrypt_as_json_maps() {
    let fixture = fixture();
    let settings: Map<String, Value> = encrypter(&fixture)
        .decrypt(fixture["smtp_setting"].as_str().unwrap())
        .unwrap();

    assert_eq!(settings["host"], "smtp.example.com");
    assert_eq!(settings["port"], 587);
    assert_eq!(settings["password"], "s3cret");
}

#[test]
fn php_encrypted_strings_decrypt() {
    let fixture = fixture();
    let value = encrypter(&fixture)
        .decrypt_string(fixture["string"].as_str().unwrap())
        .unwrap();

    assert_eq!(value, "plain-token");
}

fn app_with_php_key() -> Application {
    let fixture = fixture();

    app::testing::configure()
        .with_env("APP_KEY", fixture["key"].as_str().unwrap().to_owned())
        .with_env("APP_URL", fixture["app_url"].as_str().unwrap().to_owned())
        .create()
}

// Recipient 42 doesn't exist: a valid signature reaches route model binding and 404s, while a
// tampered one stops at the signature check with 403...
#[laravel::test(app = app_with_php_key)]
async fn urls_signed_by_php_still_verify(app: Application) {
    let fixture = fixture();
    let path = fixture["signed_path"].as_str().unwrap();

    app.get(path).await.assert_not_found();
    app.get(path.replace("/42?", "/43?")).await.assert_forbidden();
}
