use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("placeholders", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.string("owner_type");
            table.big_integer("owner_id").unsigned();
            table.string("name");
            table.string("fallback").nullable();
            table.string("type").default("Text");
            table.timestamps();
            table.unique(["team_id", "owner_type", "owner_id", "name"]);
            table.index(["owner_type", "owner_id"]);
        })
        .await
}
