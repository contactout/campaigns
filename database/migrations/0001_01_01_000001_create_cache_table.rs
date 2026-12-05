//! The cache tables are created by `2026_12_02_000000_rebuild_framework_tables`; this name is kept
//! so installs upgraded from the PHP application see the same migration history...
use laravel::db::AnyConnection;

pub async fn migrate(_db: &AnyConnection) -> laravel::Result<()> {
    Ok(())
}
