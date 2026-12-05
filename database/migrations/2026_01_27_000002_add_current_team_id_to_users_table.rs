use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .alter("users", |table| {
            table
                .foreign_id("current_team_id")
                .nullable()
                .after("password")
                .references("teams")
                .null_on_delete();
        })
        .await
}
