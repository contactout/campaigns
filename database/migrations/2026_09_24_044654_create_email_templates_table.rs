use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("email_templates", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.foreign_id("folder_id").nullable().references("template_folders").null_on_delete();
            table.string("name");
            table.string("subject").default("");
            table.text("body");
            table.boolean("is_draft").default(false);
            table.timestamps();
            table.index("team_id");
            table.index("folder_id");
        })
        .await
}
