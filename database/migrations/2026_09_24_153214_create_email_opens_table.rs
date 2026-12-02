use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("email_opens", |table| {
            table.id();
            table.foreign_id("campaign_email_id").constrained().cascade_on_delete();
            table.foreign_id("recipient_id").constrained().cascade_on_delete();
            table.timestamp("opened_at");
            table.string("user_agent").nullable();
            table.timestamps();
            table.index("campaign_email_id");
            table.index("recipient_id");
        })
        .await
}
