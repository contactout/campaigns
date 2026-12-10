use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("mailer_connections", |table| {
            table.after("status", |table| {
                table.string("exception_type").nullable();
                table.json("exception_data").nullable();
                table.timestamp("threw_at").nullable();
            });
        })
        .await
}
