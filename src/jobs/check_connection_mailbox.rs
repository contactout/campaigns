use laravel::queue::{Queueable, job};

use crate::models::MailerConnection;
use crate::services::mail::{InboundProcessor, MailboxReader, check_mailbox};

/// Read a connection's mailbox for replies and bounces.
#[derive(Queueable)]
pub struct CheckConnectionMailbox {
    pub mailer_connection: MailerConnection,
}

#[job]
impl CheckConnectionMailbox {
    async fn handle(self) -> laravel::Result<()> {
        let reader = laravel::resolve::<dyn MailboxReader>().await?;
        let processor = laravel::resolve::<dyn InboundProcessor>().await?;

        check_mailbox(&self.mailer_connection, &*reader, &*processor).await
    }
}
