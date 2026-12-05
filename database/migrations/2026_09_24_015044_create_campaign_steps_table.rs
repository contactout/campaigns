use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("campaign_steps", |table| {
            table.id();
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.tiny_integer("sequence").unsigned().default(1);
            table.string("subject").default("");
            table.text("body");
            table.small_integer("day").unsigned().nullable();
            table.time("time").nullable();
            table.boolean("is_threaded").default(false);
            table.json("setting").nullable();
            table.timestamps();
            table.index("campaign_id");
            table.index("sequence");
        })
        .await
}
