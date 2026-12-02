use super::MailError;
use super::gmail::GmailApi;
use super::smtp::SmtpVerifier;
use crate::models::{MailerConnection, MailerType};
use crate::services::oauth::{OAuthTokenManager, microsoft};

/// Probe a connection: reach the SMTP server, or fetch the profile behind the OAuth token.
///
/// This only tells whether the connection works. Recording the outcome on the connection is the
/// caller's job.
pub async fn verify_connection(connection: &MailerConnection) -> Result<(), MailError> {
    match connection.mailer_type {
        MailerType::Smtp => laravel::resolve::<dyn SmtpVerifier>().await?.verify(connection).await,
        MailerType::Gmail => {
            let access_token = OAuthTokenManager.access_token(connection).await?;

            laravel::resolve::<dyn GmailApi>()
                .await?
                .get_profile_email(&access_token)
                .await
                .map(|_| ())
        }
        MailerType::Outlook => {
            let access_token = OAuthTokenManager.access_token(connection).await?;

            microsoft::profile(&access_token).await.map(|_| ())
        }
    }
}
