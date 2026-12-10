use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("mailer_connections", |table| {
            table
                .integer("min_seconds_between_sends")
                .unsigned()
                .nullable()
                .after("sending_limit");
            table.timestamp("last_sent_at").nullable().after("sent_count");
        })
        .await
}
