use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contact_lists", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("name");
            table.boolean("is_default").default(false);
            table.json("settings").nullable();
            table.timestamps();
            table.index(["team_id", "is_default"]);
        })
        .await
}
