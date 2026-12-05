use laravel::db::{AnyConnection, col, values};
use laravel::str;

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    let blank: Vec<i64> = db
        .table("campaign_emails")
        .filter(col("tracker").eq(""))
        .order_by("id")
        .pluck("id")
        .await?;

    for id in blank {
        db.table("campaign_emails")
            .filter(col("id").eq(id))
            .update(values! { tracker: str::random(32) })
            .await?;
    }

    db.schema()
        .alter("campaign_emails", |table| {
            table.unique("tracker");
        })
        .await
}
