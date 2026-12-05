use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contact_list", |table| {
            table.id();
            table.foreign_id("contact_id").constrained().cascade_on_delete();
            table.foreign_id("contact_list_id").constrained().cascade_on_delete();
            table.timestamps();
            table.unique(["contact_list_id", "contact_id"]);
            table.index(["contact_id", "contact_list_id"]);
        })
        .await
}
