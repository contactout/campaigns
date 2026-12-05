use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("contact_imports", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("contact_list_id").nullable().constrained().null_on_delete();
            table.string("original_name");
            table.string("file_path");
            table.json("mapping");
            table.string("duplicate_action").length(16);
            table.string("status").length(16).default("pending");
            table.integer("created_count").unsigned().default(0);
            table.integer("updated_count").unsigned().default(0);
            table.integer("skipped_count").unsigned().default(0);
            table.integer("invalid_count").unsigned().default(0);
            table.json("failures").nullable();
            table.big_integer("byte_offset").unsigned().default(0);
            table.integer("rows_read").unsigned().default(0);
            table.timestamp("completed_at").nullable();
            table.timestamps();
            table.index(["team_id", "user_id", "created_at"]);
        })
        .await?;

    db.schema()
        .create("contact_import_emails", |table| {
            table.foreign_id("contact_import_id").constrained().cascade_on_delete();
            table.string("email");
            table.integer("row").unsigned();
            table.unique(["contact_import_id", "email"]);
        })
        .await
}
