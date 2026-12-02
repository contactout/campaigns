//! On SQLite the PHP application stored timestamps as `2026-01-02 03:04:05`, while this application
//! stores `2026-01-02T03:04:05+00:00`. SQLite compares them as text, so the old form is rewritten
//! once to keep range filters such as `scheduled_at <= now` correct. Other databases store real
//! datetime values and need nothing...
use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{AnyConnection, Driver};

pub async fn migrate(db: &AnyConnection) -> laravel::Result<()> {
    if db.driver() != Driver::Sqlite {
        return Ok(());
    }

    for table in db.schema().tables().await? {
        if table.name == "migrations" || table.name.starts_with("sqlite_") {
            continue;
        }

        for column in db.schema().columns(&table.name).await? {
            if !column.type_name.eq_ignore_ascii_case("datetime") {
                continue;
            }

            let sql = format!(
                "UPDATE \"{table}\" SET \"{column}\" = replace(\"{column}\", ' ', 'T') || '+00:00' \
                 WHERE \"{column}\" GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9] [0-9][0-9]:[0-9][0-9]:[0-9][0-9]*' \
                 AND \"{column}\" NOT LIKE '%+%'",
                table = table.name,
                column = column.name,
            );

            db.query(AssertSqlSafe(sql)).statement().await?;
        }
    }

    Ok(())
}
