use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contact_identities", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.string("identity_type").length(32);
            table.string("normalized_value");
            table.timestamps();
            table
                .unique(["team_id", "identity_type", "normalized_value"])
                .name("contact_identities_unique");
            table.index("contact_id");
        })
        .await
}
