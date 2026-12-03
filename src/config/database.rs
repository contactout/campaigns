use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

/// The default connection comes from `DATABASE_URL` when it's set. Installs upgraded from the PHP
/// application set `DB_CONNECTION` with `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME` and
/// `DB_PASSWORD` instead, so those build the URL otherwise...
#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    let driver: String = env.get("DB_CONNECTION").unwrap_or_else(|| "sqlite".to_owned());

    database.default = driver.clone();

    if env.get::<String>("DATABASE_URL").is_none() {
        database.add_connection(driver.clone(), ConnectionConfig::new(legacy_url(env, &driver)));
    }

    database.apply_env(env);

    // The PHP application stored whole seconds, and installs upgraded from it keep those columns.
    // MySQL rounds fractional seconds written into them, which can push a row a second into the
    // future, so timestamps are written in whole seconds unless DB_TIME_PRECISION says otherwise...
    if env.get::<u8>("DB_TIME_PRECISION").is_none() {
        for connection in database.connections.values_mut() {
            connection.time_precision = 0;
        }
    }

    database
}

fn legacy_url(env: &Env, driver: &str) -> String {
    if driver == "sqlite" {
        let path: String = env
            .get("DB_DATABASE")
            .unwrap_or_else(|| "database/database.sqlite".to_owned());

        return format!("sqlite://{path}?mode=rwc");
    }

    let host: String = env.get("DB_HOST").unwrap_or_else(|| "127.0.0.1".to_owned());
    let port: u16 = env.get("DB_PORT").unwrap_or(3306);
    let name: String = env.get("DB_DATABASE").unwrap_or_else(|| "laravel".to_owned());
    let user: String = env.get("DB_USERNAME").unwrap_or_else(|| "root".to_owned());
    let password: String = env.get("DB_PASSWORD").unwrap_or_default();
    let scheme = if driver == "mariadb" { "mariadb" } else { "mysql" };

    format!(
        "{scheme}://{}:{}@{host}:{port}/{name}",
        encode(&user),
        encode(&password)
    )
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
