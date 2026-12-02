//! The PHP application created the cache, queue and session tables with integer timestamps and
//! other column names. Rebuilding them drops cached values, queued jobs and sessions, so the
//! PHP queue must be drained before upgrading, and everyone signs in again afterward...
use laravel::db::AnyConnection;

const TABLES: [&str; 7] = [
    "cache",
    "cache_locks",
    "jobs",
    "failed_jobs",
    "job_batches",
    "job_batch_jobs",
    "sessions",
];

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    for table in TABLES {
        db.schema().drop_if_exists(table).await?;
    }

    db.schema()
        .create("cache", |table| {
            table.string("key").primary();
            table.medium_text("value");
            table.timestamp("expiration").index();
        })
        .await?;

    db.schema()
        .create("cache_locks", |table| {
            table.string("key").primary();
            table.string("owner");
            table.timestamp("expiration").index();
        })
        .await?;

    db.schema()
        .create("jobs", |table| {
            table.id();
            table.string("queue").index();
            table.long_text("payload");
            table.integer("attempts").default(0);
            table.timestamp("reserved_at").nullable();
            table.timestamp("available_at");
            table.timestamp("created_at");
        })
        .await?;

    db.schema()
        .create("failed_jobs", |table| {
            table.id();
            table.string("job_id").length(36).unique();
            table.string("connection");
            table.string("queue");
            table.long_text("payload");
            table.long_text("error");
            table.timestamp("failed_at");
            table.index(["connection", "queue", "failed_at"]);
        })
        .await?;

    db.schema()
        .create("job_batches", |table| {
            table.string("id").length(36).primary();
            table.string("name").nullable();
            table.integer("total_jobs");
            table.integer("pending_jobs");
            table.integer("failed_jobs");
            table.long_text("options");
            table.timestamp("created_at");
            table.timestamp("cancelled_at").nullable();
            table.timestamp("finished_at").nullable();
        })
        .await?;

    db.schema()
        .create("job_batch_jobs", |table| {
            table.string("batch_id").length(36);
            table.string("job_id").length(36);
            table.string("status").length(16);
            table.primary(["batch_id", "job_id"]);
        })
        .await?;

    db.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await
}
