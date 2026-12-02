use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contact_fields", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("name");
            table.string("type").default("Text");
            table.string("fallback").nullable();
            table.integer("position").unsigned().default(0);
            table.timestamps();
            table.unique(["team_id", "name"]);
        })
        .await
}
