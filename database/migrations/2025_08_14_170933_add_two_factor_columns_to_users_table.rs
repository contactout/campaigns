use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("users", |table| {
            table.after("password", |table| {
                table.text("two_factor_secret").nullable();
                table.text("two_factor_recovery_codes").nullable();
                table.timestamp("two_factor_confirmed_at").nullable();
            });
        })
        .await
}
