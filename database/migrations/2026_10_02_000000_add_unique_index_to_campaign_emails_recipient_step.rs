use laravel::db::{AnyConnection, col, values};

const TRACKING_TABLES: [&str; 3] = ["email_opens", "link_clicks", "tracked_links"];

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    let duplicates: Vec<(i64, i64)> = db
        .table("campaign_emails")
        .select(["recipient_id", "campaign_step_id"])
        .group_by(["recipient_id", "campaign_step_id"])
        .having(col("*").count().gt(1))
        .get()
        .await?;

    for (recipient_id, step_id) in duplicates {
        merge_duplicates(db, recipient_id, step_id).await?;
    }

    db.schema()
        .alter("campaign_emails", |table| {
            table.unique(["recipient_id", "campaign_step_id"]);
        })
        .await
}

async fn merge_duplicates(db: &AnyConnection, recipient_id: i64, step_id: i64) -> laravel::Result<()> {
    let ids: Vec<i64> = db
        .table("campaign_emails")
        .filter(col("recipient_id").eq(recipient_id) & col("campaign_step_id").eq(step_id))
        .order_by("id")
        .pluck("id")
        .await?;

    let Some((keep, remove)) = ids.split_first() else {
        return Ok(());
    };

    if remove.is_empty() {
        return Ok(());
    }

    for table in TRACKING_TABLES {
        db.table(table)
            .filter(col("campaign_email_id").is_in(remove))
            .update(values! { campaign_email_id: *keep })
            .await?;
    }

    db.table("campaign_emails")
        .filter(col("id").is_in(remove))
        .delete()
        .await?;

    Ok(())
}
