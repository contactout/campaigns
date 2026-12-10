use laravel::db::{AnyConnection, col, values};

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    let rows: Vec<(i64, i64, String)> = db
        .table("unsubscribes")
        .select(["id", "team_id", "email"])
        .order_by("id")
        .get()
        .await?;

    for (id, team_id, email) in rows {
        let normalized = email.trim().to_lowercase();

        if normalized == email {
            continue;
        }

        let keeper: Option<i64> = db
            .table("unsubscribes")
            .filter(col("team_id").eq(team_id) & col("id").ne(id) & col("email").eq(&normalized))
            .order_by("id")
            .value("id")
            .await?;

        if let Some(keeper) = keeper {
            if keeper < id {
                db.table("unsubscribes").filter(col("id").eq(id)).delete().await?;
                continue;
            }

            db.table("unsubscribes").filter(col("id").eq(keeper)).delete().await?;
        }

        db.table("unsubscribes")
            .filter(col("id").eq(id))
            .update(values! { email: normalized })
            .await?;
    }

    Ok(())
}
