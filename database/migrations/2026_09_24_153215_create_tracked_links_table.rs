use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("tracked_links", |table| {
            table.id();
            table.foreign_id("campaign_email_id").constrained().cascade_on_delete();
            table.text("url");
            table.string("hash").length(32).unique();
            table.timestamps();
            table.index("campaign_email_id");
        })
        .await
}
