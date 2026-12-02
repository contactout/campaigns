use laravel::db::{self, col};
use laravel::queue::{Queueable, job};
use laravel::storage;

use crate::actions::contact_imports::import_contacts;
use crate::models::{ContactImport, ContactImportStatus};

/// Imports the next batch of a contact import's rows, then queues a run for the remainder.
///
/// A run commits its rows and progress and only imports when the import is still at this run's
/// offset, so retries and duplicate deliveries never import a batch twice. A run whose import has
/// already moved past its offset imports nothing but still queues the next run, so a retry after a
/// lost dispatch keeps the import going...
#[derive(Queueable)]
pub struct ImportContactsFromCsv {
    pub import: ContactImport,
    #[serde(default)]
    pub offset: i64,
    #[serde(default = "ImportContactsFromCsv::default_rows_per_run")]
    pub rows_per_run: i64,
}

impl ImportContactsFromCsv {
    /// Rows per run, sized so a run finishes well inside the job timeout.
    pub const ROWS_PER_RUN: i64 = 1000;

    fn default_rows_per_run() -> i64 {
        Self::ROWS_PER_RUN
    }
}

#[job(tries = 3, timeout = 60.seconds())]
impl ImportContactsFromCsv {
    async fn handle(self) -> laravel::Result<()> {
        let rows_per_run = self.rows_per_run;
        let offset = self.offset;

        let import = db::transaction(async |_| {
            let Some(mut import) = ContactImport::find(self.import.id).await? else {
                return Ok(None);
            };

            if import.status.is_finished() || import.byte_offset < offset {
                return Ok(None);
            }

            if import.byte_offset == offset {
                // Boxed so the large import future lives on the heap, not on a (test) thread's stack.
                Box::pin(import_contacts(&mut import, rows_per_run as usize)).await?;
            }

            Ok(Some(import))
        })
        .await?;

        let Some(import) = import else {
            return Ok(());
        };

        if import.status.is_finished() {
            storage::delete(&import.file_path).await?;

            return Ok(());
        }

        ImportContactsFromCsv {
            offset: import.byte_offset,
            import,
            rows_per_run,
        }
        .dispatch()
        .await?;

        Ok(())
    }

    /// Marks the import as failed and discards the uploaded file, unless the import has already moved
    /// past this run's offset.
    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        let failed = ContactImport::query()
            .filter(
                ContactImport::id.eq(self.import.id)
                    & ContactImport::byte_offset.eq(self.offset)
                    & ContactImport::status.is_not_in([ContactImportStatus::Completed, ContactImportStatus::Failed]),
            )
            .update()
            .status(ContactImportStatus::Failed)
            .completed_at(laravel::now())
            .await?;

        if failed == 0 {
            return Ok(());
        }

        db::table("contact_import_emails")
            .filter(col("contact_import_id").eq(self.import.id))
            .delete()
            .await?;
        storage::delete(&self.import.file_path).await?;

        Ok(())
    }
}
