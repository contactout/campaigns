use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contact_properties", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.foreign_id("contact_field_id").constrained().cascade_on_delete();
            table.text("value").nullable();
            table.timestamps();
            table.unique(["contact_id", "contact_field_id"]);
            table.index("contact_field_id");
        })
        .await
}
