#![allow(dead_code)]

use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, ContactIdentity, ContactIdentityType, EmailStatus,
    MailerConnection, MailerConnectionStatus, MailerType, Recipient, RecipientStatus, Team,
};
use app::services::mail::{
    CampaignMailer, CampaignMessage, EmailThread, GmailApi, GmailMessage, GmailPage, GmailSent, MailError,
    OutgoingMail, SendResult, SmtpSender, SmtpVerifier,
};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::future::BoxFuture;
use laravel::Application;
use laravel::model::create;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// Settings for an SMTP connection that sends as `from@example.com`.
pub fn smtp_settings() -> Value {
    json!({
        "host": "smtp.example.com",
        "port": 587,
        "encryption": "tls",
        "username": "user",
        "password": "secret",
        "from_email": "from@example.com",
        "from_name": "From Name",
    })
}

/// Settings for an OAuth connection with a token that is still valid.
pub fn oauth_settings(email: &str) -> Value {
    json!({
        "access_token": "access-token",
        "refresh_token": "refresh-token",
        "expires_at": "2099-01-01T00:00:00+00:00",
        "scope": "scope",
        "email": email,
        "name": "Sender Name",
        "provider_user_id": "provider-id",
        "from_email": email,
        "from_name": "Sender Name",
    })
}

/// An active connection of the given type for the team.
pub async fn connection(team: &Team, mailer_type: MailerType, settings: Value) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        name: "Connection",
        mailer_type,
        smtp_setting: serde_json::from_value::<std::collections::BTreeMap<String, Value>>(settings)
            .expect("settings are an object"),
        status: MailerConnectionStatus::Active,
    })
    .await
}

/// A campaign with one step, one recipient and one email for that recipient.
pub struct Fixture {
    pub team: Team,
    pub campaign: Campaign,
    pub step: CampaignStep,
    pub contact: Contact,
    pub recipient: Recipient,
    pub email: CampaignEmail,
}

/// A fixture whose email has the given status and whose campaign has the given settings.
pub async fn fixture(status: EmailStatus, settings: Option<Value>) -> laravel::Result<Fixture> {
    let team = Team::factory().create().await?;

    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        timezone: "UTC",
        settings,
    })
    .await?;

    let step = create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        subject: "Hello {{name}}",
        body: "<p>Hi {{name}}</p>",
    })
    .await?;

    let contact = create!(Contact {
        team_id: team.id,
        name: "Ada Lovelace",
    })
    .await?;

    create!(ContactIdentity {
        team_id: team.id,
        contact_id: contact.id,
        identity_type: ContactIdentityType::Email,
        normalized_value: "ada@example.com",
    })
    .await?;

    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
    })
    .await?;

    let email = create!(CampaignEmail {
        campaign_id: campaign.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        tracker: CampaignEmail::new_tracker(),
        status,
    })
    .await?;

    Ok(Fixture {
        team,
        campaign,
        step,
        contact,
        recipient,
        email,
    })
}

/// The path and query of an absolute URL, for requesting it from a test application.
pub fn path_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);

    rest.find('/')
        .map_or_else(|| "/".to_owned(), |start| rest[start..].to_owned())
}

/// A Gmail API that records what it is asked and answers from fixed values.
#[derive(Default)]
pub struct FakeGmail {
    /// The raw message and thread id of each send.
    pub sent: Mutex<Vec<(String, Option<String>)>>,
    pub queries: Mutex<Vec<String>>,
    pub send_failure: Mutex<Option<MailError>>,
    pub profile_failure: Mutex<Option<MailError>>,
}

impl FakeGmail {
    /// Swap this fake in for the Gmail API.
    pub fn install(app: &Application) -> Arc<Self> {
        let fake = Arc::new(Self::default());

        app.swap_as(Arc::clone(&fake) as Arc<dyn GmailApi>);

        fake
    }

    /// The MIME text of the nth message sent.
    pub fn mime(&self, index: usize) -> String {
        let raw = self.sent.lock().unwrap()[index].0.clone();

        String::from_utf8(URL_SAFE_NO_PAD.decode(raw).expect("raw is base64url")).expect("mime is text")
    }
}

#[async_trait]
impl GmailApi for FakeGmail {
    async fn send_raw(&self, _access_token: &str, raw: &str, thread_id: Option<&str>) -> Result<GmailSent, MailError> {
        self.sent
            .lock()
            .unwrap()
            .push((raw.to_owned(), thread_id.map(str::to_owned)));

        if let Some(error) = self.send_failure.lock().unwrap().clone() {
            return Err(error);
        }

        Ok(GmailSent {
            id: "msg-1".to_owned(),
            thread_id: "thread-1".to_owned(),
        })
    }

    async fn get_profile_email(&self, _access_token: &str) -> Result<String, MailError> {
        if let Some(error) = self.profile_failure.lock().unwrap().clone() {
            return Err(error);
        }

        Ok("user@gmail.com".to_owned())
    }

    async fn list_message_ids(
        &self,
        _access_token: &str,
        query: &str,
        _page_token: Option<&str>,
        _max_results: u32,
    ) -> Result<GmailPage, MailError> {
        self.queries.lock().unwrap().push(query.to_owned());

        Ok(GmailPage::default())
    }

    async fn get_message(&self, _access_token: &str, message_id: &str) -> Result<Option<GmailMessage>, MailError> {
        Ok(Some(GmailMessage {
            message_id: message_id.to_owned(),
            ..GmailMessage::default()
        }))
    }
}

/// An SMTP sender that keeps the messages it is given.
#[derive(Default)]
pub struct FakeSmtp {
    pub messages: Mutex<Vec<CampaignMessage>>,
    pub failure: Mutex<Option<MailError>>,
}

impl FakeSmtp {
    /// Swap this fake in for the SMTP sender.
    pub fn install(app: &Application) -> Arc<Self> {
        let fake = Arc::new(Self::default());

        app.swap_as(Arc::clone(&fake) as Arc<dyn SmtpSender>);

        fake
    }

    /// The nth message, as it would go over the wire.
    pub fn mime(&self, index: usize) -> String {
        String::from_utf8(self.messages.lock().unwrap()[index].formatted()).expect("mime is text")
    }
}

#[async_trait]
impl SmtpSender for FakeSmtp {
    async fn send(
        &self,
        _connection: &app::models::MailerConnection,
        message: &CampaignMessage,
    ) -> Result<(), MailError> {
        self.messages.lock().unwrap().push(message.clone());

        match self.failure.lock().unwrap().clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// An SMTP verifier that counts its calls.
#[derive(Default)]
pub struct FakeVerifier {
    pub calls: Mutex<u32>,
    pub failure: Mutex<Option<MailError>>,
}

impl FakeVerifier {
    pub fn install(app: &Application) -> Arc<Self> {
        let fake = Arc::new(Self::default());

        app.swap_as(Arc::clone(&fake) as Arc<dyn SmtpVerifier>);

        fake
    }
}

#[async_trait]
impl SmtpVerifier for FakeVerifier {
    async fn verify(&self, _connection: &app::models::MailerConnection) -> Result<(), MailError> {
        *self.calls.lock().unwrap() += 1;

        match self.failure.lock().unwrap().clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// An active connection that reads and sends as sender@example.com, a campaign running through it,
/// and the email it sent to ada@example.com.
pub struct SentEmail {
    pub team: Team,
    pub connection: MailerConnection,
    pub campaign: Campaign,
    pub step: CampaignStep,
    pub contact: Contact,
    pub recipient: Recipient,
    pub email: CampaignEmail,
}

pub async fn sent_email() -> laravel::Result<SentEmail> {
    let team = Team::factory().create().await?;

    let connection = connection(
        &team,
        MailerType::Smtp,
        json!({
            "host": "smtp.example.com",
            "port": 587,
            "username": "mailer-user",
            "password": "secret",
            "encryption": "tls",
            "from_email": "sender@example.com",
            "from_name": "Sender",
            "email": "sender@example.com",
            "imap_host": "imap.example.com",
            "imap_port": 993,
            "imap_encryption": "ssl",
            "imap_username": "mailer-user",
            "imap_password": "imap-secret",
        }),
    )
    .await?;

    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        timezone: "UTC",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(connection.id),
        started_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let step = create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        subject: "Hello",
        body: "<p>Hi</p>",
    })
    .await?;

    let contact = create!(Contact {
        team_id: team.id,
        name: "Ada Lovelace",
    })
    .await?;

    create!(ContactIdentity {
        team_id: team.id,
        contact_id: contact.id,
        identity_type: ContactIdentityType::Email,
        normalized_value: "ada@example.com",
    })
    .await?;

    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
        status: RecipientStatus::Active,
    })
    .await?;

    let email = sent(&campaign, &step, &recipient, &connection, "sent-message-id@example.com").await?;

    Ok(SentEmail {
        team,
        connection,
        campaign,
        step,
        contact,
        recipient,
        email,
    })
}

/// A sent email of the step to the recipient through the connection.
pub async fn sent(
    campaign: &Campaign,
    step: &CampaignStep,
    recipient: &Recipient,
    connection: &MailerConnection,
    message_id: &str,
) -> laravel::Result<CampaignEmail> {
    create!(CampaignEmail {
        campaign_id: campaign.id,
        campaign_step_id: step.id,
        recipient_id: recipient.id,
        mailer_connection_id: Some(connection.id),
        tracker: CampaignEmail::new_tracker(),
        message_id,
        status: EmailStatus::Sent,
        dispatched_at: Some(laravel::now().timestamp()),
    })
    .await
}

/// One email handed to the mailer.
#[derive(Clone, Debug)]
pub struct SentMail {
    pub connection: MailerConnection,
    pub to: String,
    pub to_name: Option<String>,
    pub subject: String,
    pub html: String,
    pub headers: Vec<(String, String)>,
    pub thread: Option<EmailThread>,
}

impl SentMail {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Runs while a send is in flight, with the number of emails sent so far, and may fail the send.
pub type WhileSending = Arc<dyn Fn(usize) -> BoxFuture<'static, Result<(), MailError>> + Send + Sync>;

/// A campaign mailer that keeps what it is given and answers with what it is told to.
#[derive(Default)]
pub struct RecordingMailer {
    pub sent: Mutex<Vec<SentMail>>,
    pub error: Mutex<Option<MailError>>,
    pub result: Mutex<SendResult>,
    while_sending: Mutex<Option<WhileSending>>,
}

impl RecordingMailer {
    /// Swap this mailer in for the campaign mailer.
    pub fn install(app: &Application) -> Arc<Self> {
        let mailer = Arc::new(Self::default());

        app.swap_as(Arc::clone(&mailer) as Arc<dyn CampaignMailer>);

        mailer
    }

    pub fn fail_with(&self, error: MailError) {
        *self.error.lock().unwrap() = Some(error);
    }

    pub fn answer_with(&self, result: SendResult) {
        *self.result.lock().unwrap() = result;
    }

    pub fn while_sending(&self, hook: WhileSending) {
        *self.while_sending.lock().unwrap() = Some(hook);
    }

    pub fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

    pub fn recipients(&self) -> Vec<String> {
        self.sent.lock().unwrap().iter().map(|mail| mail.to.clone()).collect()
    }

    pub fn mail(&self, index: usize) -> SentMail {
        self.sent.lock().unwrap()[index].clone()
    }
}

#[async_trait]
impl CampaignMailer for RecordingMailer {
    async fn send(&self, connection: &MailerConnection, mail: &OutgoingMail<'_>) -> Result<SendResult, MailError> {
        if let Some(error) = self.error.lock().unwrap().clone() {
            return Err(error);
        }

        let sent = {
            let mut sent = self.sent.lock().unwrap();

            sent.push(SentMail {
                connection: connection.clone(),
                to: mail.to.to_owned(),
                to_name: mail.to_name.map(str::to_owned),
                subject: mail.subject.to_owned(),
                html: mail.html.to_owned(),
                headers: mail.headers.to_vec(),
                thread: mail.thread.cloned(),
            });

            sent.len()
        };

        let hook = self.while_sending.lock().unwrap().clone();

        if let Some(hook) = hook {
            hook(sent).await?;
        }

        Ok(self.result.lock().unwrap().clone())
    }
}
