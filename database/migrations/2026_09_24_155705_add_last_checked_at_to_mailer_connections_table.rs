use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("mailer_connections", |table| {
            table
                .timestamp("last_checked_at")
                .nullable()
                .after("sending_limit_refreshed_at");
        })
        .await
}
