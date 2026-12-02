use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("passkeys", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("credential_id").unique();
            table.json("credential");
            table.timestamp("last_used_at").nullable();
            table.timestamps();
            table.index("user_id");
        })
        .await
}
