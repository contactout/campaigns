use laravel::db::AnyConnection;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    db.schema()
        .create("teams", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.boolean("is_personal").default(false);
            table.timestamps();
            table.soft_deletes();
        })
        .await?;

    db.schema()
        .create("team_members", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role");
            table.timestamps();
            table.unique(["team_id", "user_id"]);
        })
        .await?;

    db.schema()
        .create("team_invitations", |table| {
            table.id();
            table.string("code").length(64).unique();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.string("email");
            table.string("role");
            table.foreign_id("invited_by").references("users").cascade_on_delete();
            table.timestamp("expires_at").nullable();
            table.timestamp("accepted_at").nullable();
            table.timestamps();
        })
        .await
}
