use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("mailer_connections", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("name");
            table.string("mailer_type");
            table.text("smtp_setting").nullable();
            table.string("status").default("Pending");
            table.timestamp("rate_limit_expired_at").nullable();
            table.integer("sending_limit").unsigned().nullable();
            table.integer("sent_count").unsigned().default(0);
            table.timestamp("sending_limit_refreshed_at").nullable();
            table.timestamps();
            table.index("team_id");
        })
        .await
}
