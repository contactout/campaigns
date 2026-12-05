use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("link_clicks", |table| {
            table.id();
            table.foreign_id("tracked_link_id").constrained().cascade_on_delete();
            table.foreign_id("campaign_email_id").constrained().cascade_on_delete();
            table.foreign_id("recipient_id").constrained().cascade_on_delete();
            table.timestamp("clicked_at");
            table.string("user_agent").nullable();
            table.timestamps();
            table.index("tracked_link_id");
            table.index("campaign_email_id");
        })
        .await
}
