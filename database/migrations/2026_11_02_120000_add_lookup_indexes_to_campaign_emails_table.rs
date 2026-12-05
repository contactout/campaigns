use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("campaign_emails", |table| {
            table.index(["status", "scheduled_at"]);
            table.index(["mailer_connection_id", "message_id"]);
            table.index(["mailer_connection_id", "dispatched_at"]);
        })
        .await
}
