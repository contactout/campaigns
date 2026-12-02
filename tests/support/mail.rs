#![allow(dead_code)]

use app::models::{
    Campaign, CampaignEmail, CampaignStep, Contact, ContactIdentity, ContactIdentityType, EmailStatus,
    MailerConnection, MailerConnectionStatus, MailerType, Recipient, Team,
};
use laravel::model::create;
use serde_json::{Value, json};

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
