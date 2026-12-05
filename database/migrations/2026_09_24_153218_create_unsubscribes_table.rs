use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("unsubscribes", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("campaign_id").nullable().constrained().null_on_delete();
            table.foreign_id("recipient_id").nullable().constrained().null_on_delete();
            table.string("email");
            table.string("reason").nullable();
            table.timestamps();
            table.unique(["team_id", "email"]);
        })
        .await
}
