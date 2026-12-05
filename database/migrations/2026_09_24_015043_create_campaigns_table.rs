use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("campaigns", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("name");
            table.string("status").default("Draft");
            table.string("timezone").default("UTC");
            table.foreign_id("mailer_connection_id").nullable().constrained().null_on_delete();
            table.json("settings").nullable();
            table.timestamp("started_at").nullable();
            table.string("interrupted_reason").nullable();
            table.timestamps();
            table.index("team_id");
            table.index("status");
        })
        .await
}
