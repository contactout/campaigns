use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contacts", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("name");
            table.string("source").default("manual");
            table.string("avatar_url").nullable();
            table.string("status").default("NotContacted");
            table.string("timezone").nullable();
            table.timestamp("last_contacted_at").nullable();
            table.timestamp("last_responded_at").nullable();
            table.timestamp("do_not_contact_at").nullable();
            table.foreign_id("do_not_contact_by").nullable().references("users").null_on_delete();
            table.timestamps();
            table.soft_deletes();
            table.index(["team_id", "name"]);
            table.index(["team_id", "status"]);
        })
        .await
}
