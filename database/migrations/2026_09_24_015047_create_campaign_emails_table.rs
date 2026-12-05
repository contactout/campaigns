use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("campaign_emails", |table| {
            table.id();
            table.foreign_id("campaign_id").constrained().cascade_on_delete();
            table.foreign_id("campaign_step_id").constrained().cascade_on_delete();
            table.foreign_id("recipient_id").constrained().cascade_on_delete();
            table.foreign_id("mailer_connection_id").nullable().constrained().null_on_delete();
            table.string("thread_id").default("");
            table.string("message_id").default("");
            table.string("reply_to_id").default("");
            table.string("tracker").default("");
            table.string("status").default("Pending");
            table.json("data").nullable();
            table.integer("reply_count").unsigned().default(0);
            table.timestamp("scheduled_at").nullable();
            table.timestamp("dispatched_at").nullable();
            table.timestamp("delivered_at").nullable();
            table.timestamp("opened_at").nullable();
            table.timestamp("replied_at").nullable();
            table.timestamps();
            table.index("campaign_id");
            table.index("campaign_step_id");
            table.index("recipient_id");
            table.index("status");
            table.index("scheduled_at");
        })
        .await
}
