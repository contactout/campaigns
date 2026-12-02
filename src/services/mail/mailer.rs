use async_trait::async_trait;
use laravel::container::singleton;

use super::gmail::GmailCampaignMailer;
use super::outlook::OutlookCampaignMailer;
use super::smtp::SmtpCampaignMailer;
use super::{EmailThread, MailError, SendResult};
use crate::models::{MailerConnection, MailerType};

/// One campaign email to hand to a mailer.
#[derive(Clone, Copy, Debug)]
pub struct OutgoingMail<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    /// Extra headers, such as the unsubscribe ones, in the order they are added.
    pub headers: &'a [(String, String)],
    /// The previous email to reply to, when the step is threaded.
    pub thread: Option<&'a EmailThread>,
    pub to_name: Option<&'a str>,
}

impl<'a> OutgoingMail<'a> {
    pub fn new(to: &'a str, subject: &'a str, html: &'a str) -> Self {
        Self {
            to,
            subject,
            html,
            headers: &[],
            thread: None,
            to_name: None,
        }
    }

    pub fn headers(mut self, headers: &'a [(String, String)]) -> Self {
        self.headers = headers;

        self
    }

    pub fn thread(mut self, thread: Option<&'a EmailThread>) -> Self {
        self.thread = thread;

        self
    }

    pub fn to_name(mut self, to_name: Option<&'a str>) -> Self {
        self.to_name = to_name;

        self
    }
}

/// Sends a campaign email through a mailer connection.
#[async_trait]
pub trait CampaignMailer: Send + Sync {
    async fn send(&self, connection: &MailerConnection, mail: &OutgoingMail<'_>) -> Result<SendResult, MailError>;
}

/// Sends through whichever mailer the connection's type calls for.
#[derive(Clone, Copy, Debug, Default)]
pub struct CampaignMailerResolver;

#[async_trait]
impl CampaignMailer for CampaignMailerResolver {
    async fn send(&self, connection: &MailerConnection, mail: &OutgoingMail<'_>) -> Result<SendResult, MailError> {
        match connection.mailer_type {
            MailerType::Smtp => SmtpCampaignMailer.send(connection, mail).await,
            MailerType::Gmail => GmailCampaignMailer.send(connection, mail).await,
            MailerType::Outlook => OutlookCampaignMailer.send(connection, mail).await,
        }
    }
}

#[singleton(as = dyn CampaignMailer)]
async fn campaign_mailer() -> laravel::Result<CampaignMailerResolver> {
    Ok(CampaignMailerResolver)
}
