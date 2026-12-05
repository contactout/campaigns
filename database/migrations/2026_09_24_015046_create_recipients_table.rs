use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("recipients", |table| {
            table.id();
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.string("timezone").nullable();
            table.string("status").default("Active");
            table.string("source").nullable();
            table.json("placeholders").nullable();
            table.integer("sequence").unsigned().default(0);
            table.timestamp("next_scheduled_at").nullable();
            table.timestamp("last_responded_at").nullable();
            table.timestamp("last_delivered_at").nullable();
            table.timestamps();
            table.unique(["campaign_id", "contact_id"]);
            table.index("status");
        })
        .await
}
