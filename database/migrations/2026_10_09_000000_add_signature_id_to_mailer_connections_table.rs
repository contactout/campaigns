use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("mailer_connections", |table| {
            table
                .foreign_id("signature_id")
                .nullable()
                .after("user_id")
                .constrained()
                .null_on_delete();
        })
        .await
}
