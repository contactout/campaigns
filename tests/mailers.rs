mod support;

use app::models::{MailerConnection, MailerType, Team};
use app::services::mail::{
    CampaignMailer, CampaignMailerResolver, EmailThread, GmailCampaignMailer, GoogleError, MailError, MailErrorKind,
    OutgoingMail, OutlookCampaignMailer, SendFailureClassifier, SendFailureType, SmtpCampaignMailer,
};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::mail::{FakeGmail, FakeSmtp, connection, oauth_settings};

async fn smtp_connection() -> laravel::Result<MailerConnection> {
    let team = Team::factory().create().await?;

    connection(
        &team,
        MailerType::Smtp,
        json!({
            "host": "smtp.example.com",
            "port": 587,
            "encryption": "tls",
            "from_email": "ada@example.com",
            "from_name": "Ada",
        }),
    )
    .await
}

async fn gmail_connection() -> laravel::Result<MailerConnection> {
    let team = Team::factory().create().await?;

    connection(&team, MailerType::Gmail, oauth_settings("ada@gmail.com")).await
}

async fn outlook_connection() -> laravel::Result<MailerConnection> {
    let team = Team::factory().create().await?;

    connection(&team, MailerType::Outlook, oauth_settings("ada@outlook.com")).await
}

fn json_response(status: u16, body: Value) -> client::FakeResponse {
    client::response().status(status).json(body)
}

#[laravel::test]
async fn smtp_mailer_replies_to_the_previous_message_when_threaded(app: Application) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);
    let connection = smtp_connection().await?;
    let thread = EmailThread {
        message_id: Some("first@example.com".to_owned()),
        ..EmailThread::default()
    };

    let result = SmtpCampaignMailer
        .send(
            &connection,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>").thread(Some(&thread)),
        )
        .await
        .unwrap();

    assert_eq!(smtp.messages.lock().unwrap().len(), 1);

    let mime = smtp.mime(0);

    assert!(mime.contains("In-Reply-To: <first@example.com>"), "{mime}");
    assert!(mime.contains("References: <first@example.com>"), "{mime}");

    let message_id = result.message_id.expect("a message id");

    assert!(message_id.starts_with('<') && message_id.ends_with('>') && message_id.contains('@'));
    assert!(mime.contains(&format!("Message-ID: {message_id}")), "{mime}");
    assert_eq!(result.thread_id, None);

    Ok(())
}

#[laravel::test]
async fn smtp_mailer_sends_both_alternatives_with_the_recipient_display_name(app: Application) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);
    let connection = smtp_connection().await?;

    SmtpCampaignMailer
        .send(
            &connection,
            &OutgoingMail::new(
                "ada@example.com",
                "Hello",
                r#"<p>Hi <a href="https://example.com/u">Unsubscribe</a></p><img src="https://example.com/pixel" width="1">"#,
            )
            .to_name(Some("Ada Lovelace")),
        )
        .await
        .unwrap();

    let message = smtp.messages.lock().unwrap()[0].clone();
    let mime = smtp.mime(0);

    assert_eq!(message.to_name.as_deref(), Some("Ada Lovelace"));
    assert_eq!(message.text, "Hi Unsubscribe <https://example.com/u>");
    assert!(message.html.contains("<img"));
    assert!(mime.contains("To: \"Ada Lovelace\" <ada@example.com>"), "{mime}");

    for expected in [
        "multipart/alternative;",
        "Content-Type: text/plain;",
        "Content-Type: text/html;",
    ] {
        assert!(mime.contains(expected), "{expected} in {mime}");
    }

    Ok(())
}

#[laravel::test]
async fn smtp_mailer_starts_a_new_conversation_without_a_thread_context(app: Application) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);

    SmtpCampaignMailer
        .send(
            &smtp_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap();

    let mime = smtp.mime(0);

    assert!(!mime.contains("In-Reply-To"), "{mime}");
    assert!(!mime.contains("References"), "{mime}");

    Ok(())
}

#[laravel::test]
async fn smtp_mailer_adds_the_extra_headers(app: Application) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);
    let headers = vec![
        ("List-Unsubscribe".to_owned(), "<https://example.com/u>".to_owned()),
        (
            "List-Unsubscribe-Post".to_owned(),
            "List-Unsubscribe=One-Click".to_owned(),
        ),
    ];

    SmtpCampaignMailer
        .send(
            &smtp_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>").headers(&headers),
        )
        .await
        .unwrap();

    let mime = smtp.mime(0);

    assert!(mime.contains("List-Unsubscribe: <https://example.com/u>"), "{mime}");
    assert!(
        mime.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click"),
        "{mime}"
    );

    Ok(())
}

#[laravel::test]
async fn smtp_failures_reach_the_caller_unchanged(app: Application) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);

    *smtp.failure.lock().unwrap() = Some(MailError::smtp("Failed to authenticate on SMTP server", 535));

    let error = SmtpCampaignMailer
        .send(
            &smtp_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap_err();

    assert_eq!(error.kind, MailErrorKind::Smtp { code: 535 });
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Connection);

    Ok(())
}

#[laravel::test]
async fn the_resolver_passes_the_recipient_name_to_the_mailer_for_every_connection_type(
    app: Application,
) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);
    let gmail = FakeGmail::install(&app);
    let http = client::fake().with("graph.microsoft.com/*", |request: &Request| -> client::FakeResponse {
        if request.url().ends_with("/me/messages") {
            json_response(201, json!({ "id": "graph-1" }))
        } else if request.method() == Method::GET {
            json_response(
                200,
                json!({ "internetMessageId": "<o@example.com>", "conversationId": "c" }),
            )
        } else {
            client::response().status(202)
        }
    });

    let mail = OutgoingMail::new("ada@example.com", "Hello", "<p>Hi</p>").to_name(Some("Ada Lovelace"));

    CampaignMailerResolver
        .send(&smtp_connection().await?, &mail)
        .await
        .unwrap();
    CampaignMailerResolver
        .send(&gmail_connection().await?, &mail)
        .await
        .unwrap();
    CampaignMailerResolver
        .send(&outlook_connection().await?, &mail)
        .await
        .unwrap();

    assert!(smtp.mime(0).contains("To: \"Ada Lovelace\" <ada@example.com>"));
    assert!(gmail.mime(0).contains("To: \"Ada Lovelace\" <ada@example.com>"));
    http.assert_sent(|request| {
        request.url() == "https://graph.microsoft.com/v1.0/me/messages"
            && request.data()["toRecipients"][0]["emailAddress"]["name"] == "Ada Lovelace"
    });

    Ok(())
}

#[laravel::test]
async fn the_resolved_mailer_is_the_one_the_container_hands_out(app: Application) -> laravel::Result<()> {
    let smtp = FakeSmtp::install(&app);

    let mailer = laravel::resolve::<dyn CampaignMailer>().await?;

    mailer
        .send(
            &smtp_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap();

    assert_eq!(smtp.messages.lock().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn outlook_campaign_mailer_creates_sends_and_returns_message_ids(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("graph.microsoft.com/*", |request: &Request| -> client::FakeResponse {
        let url = request.url();

        match (request.method().clone(), url) {
            (Method::POST, "https://graph.microsoft.com/v1.0/me/messages") => {
                json_response(201, json!({ "id": "graph-msg-1" }))
            }
            (Method::POST, "https://graph.microsoft.com/v1.0/me/messages/graph-msg-1/send") => {
                client::response().status(202)
            }
            (Method::GET, url) if url.starts_with("https://graph.microsoft.com/v1.0/me/messages/graph-msg-1") => {
                json_response(
                    200,
                    json!({ "internetMessageId": "<outlook-1@example.com>", "conversationId": "conv-1" }),
                )
            }
            _ => json_response(500, json!({ "error": "unexpected" })),
        }
    });

    let headers = vec![
        ("List-Unsubscribe".to_owned(), "<https://example.com/u>".to_owned()),
        (
            "List-Unsubscribe-Post".to_owned(),
            "List-Unsubscribe=One-Click".to_owned(),
        ),
    ];

    let result = OutlookCampaignMailer
        .send(
            &outlook_connection().await?,
            &OutgoingMail::new("recipient@example.com", "Hello", "<p>Hi</p>")
                .headers(&headers)
                .to_name(Some(r#"Ada "Lovelace" <CEO>"#)),
        )
        .await
        .unwrap();

    http.assert_sent(|request| {
        let data = request.data();

        request.url() == "https://graph.microsoft.com/v1.0/me/messages"
            && request.has_header("authorization", "Bearer access-token")
            && data["toRecipients"]
                == json!([{ "emailAddress": { "address": "recipient@example.com", "name": r#"Ada "Lovelace" <CEO>"# } }])
            && data["internetMessageHeaders"]
                == json!([
                    { "name": "List-Unsubscribe", "value": "<https://example.com/u>" },
                    { "name": "List-Unsubscribe-Post", "value": "List-Unsubscribe=One-Click" },
                ])
            && data["from"] == json!({ "emailAddress": { "address": "ada@outlook.com", "name": "Sender Name" } })
            && data["body"] == json!({ "contentType": "HTML", "content": "<p>Hi</p>" })
            && data["subject"] == "Hello"
    });

    assert_eq!(result.message_id.as_deref(), Some("<outlook-1@example.com>"));
    assert_eq!(result.thread_id.as_deref(), Some("conv-1"));
    assert_eq!(result.reply_to_id.as_deref(), Some("graph-msg-1"));

    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test]
async fn outlook_keeps_the_graph_id_when_reading_the_message_back_fails(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("graph.microsoft.com/*", |request: &Request| -> client::FakeResponse {
        match request.method().clone() {
            Method::GET => json_response(404, json!({ "error": { "code": "ErrorItemNotFound" } })),
            _ if request.url().ends_with("/me/messages") => json_response(201, json!({ "id": "graph-msg-1" })),
            _ => client::response().status(202),
        }
    });

    let result = OutlookCampaignMailer
        .send(
            &outlook_connection().await?,
            &OutgoingMail::new("recipient@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap();

    assert_eq!(result.message_id, None);
    assert_eq!(result.thread_id, None);
    assert_eq!(result.reply_to_id.as_deref(), Some("graph-msg-1"));

    Ok(())
}

#[laravel::test]
async fn outlook_campaign_mailer_creates_a_reply_in_the_previous_conversation(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with("graph.microsoft.com/*", |request: &Request| -> client::FakeResponse {
        let url = request.url();

        match (request.method().clone(), url) {
            (Method::POST, "https://graph.microsoft.com/v1.0/me/messages/reply-msg-1/createReply") => {
                json_response(201, json!({ "id": "graph-reply-1", "conversationId": "conv-1" }))
            }
            (Method::PATCH, "https://graph.microsoft.com/v1.0/me/messages/graph-reply-1") => {
                json_response(200, json!({ "id": "graph-reply-1" }))
            }
            (Method::POST, "https://graph.microsoft.com/v1.0/me/messages/graph-reply-1/send") => {
                client::response().status(202)
            }
            (Method::GET, url) if url.starts_with("https://graph.microsoft.com/v1.0/me/messages/graph-reply-1") => {
                json_response(
                    200,
                    json!({ "internetMessageId": "<outlook-reply@example.com>", "conversationId": "conv-1" }),
                )
            }
            _ => json_response(500, json!({ "error": "unexpected" })),
        }
    });

    let headers = vec![("List-Unsubscribe".to_owned(), "<https://example.com/u>".to_owned())];
    let thread = EmailThread {
        message_id: Some("<outlook-1@example.com>".to_owned()),
        thread_id: Some("conv-1".to_owned()),
        reply_to_id: Some("reply-msg-1".to_owned()),
    };

    let result = OutlookCampaignMailer
        .send(
            &outlook_connection().await?,
            &OutgoingMail::new("recipient@example.com", "Hello", "<p>Hi</p>")
                .headers(&headers)
                .thread(Some(&thread)),
        )
        .await
        .unwrap();

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "https://graph.microsoft.com/v1.0/me/messages/reply-msg-1/createReply"
    });
    http.assert_sent(|request| {
        let data = request.data();

        request.method() == Method::PATCH
            && request.url() == "https://graph.microsoft.com/v1.0/me/messages/graph-reply-1"
            && data["body"]["content"] == "<p>Hi</p>"
            && data.get("internetMessageHeaders").is_none()
    });

    assert_eq!(result.message_id.as_deref(), Some("<outlook-reply@example.com>"));
    assert_eq!(result.thread_id.as_deref(), Some("conv-1"));
    assert_eq!(result.reply_to_id.as_deref(), Some("graph-reply-1"));

    http.assert_sent_count(4);

    Ok(())
}

#[laravel::test]
async fn outlook_campaign_mailer_reports_the_graph_status_and_error_code_when_a_send_is_rejected(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        "graph.microsoft.com/v1.0/me/messages",
        json_response(
            400,
            json!({ "error": { "code": "ErrorInvalidRecipients", "message": "At least one recipient is not valid." } }),
        ),
    );

    let error = OutlookCampaignMailer
        .send(
            &outlook_connection().await?,
            &OutgoingMail::new("not-an-address", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap_err();

    assert_eq!(error.message, "Outlook message create failed.");
    assert_eq!(
        error.kind,
        MailErrorKind::Http {
            status: 400,
            error_code: Some("ErrorInvalidRecipients".to_owned()),
        }
    );
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Recipient);

    Ok(())
}

#[laravel::test]
async fn outlook_campaign_mailer_names_each_step_that_fails(_app: Application) -> laravel::Result<()> {
    let thread = EmailThread {
        reply_to_id: Some("reply-msg-1".to_owned()),
        ..EmailThread::default()
    };

    let _http = client::fake().with("graph.microsoft.com/*", |request: &Request| -> client::FakeResponse {
        match request.method().clone() {
            Method::PATCH => json_response(429, json!({ "error": { "code": "ApplicationThrottled" } })),
            _ => json_response(201, json!({ "id": "graph-reply-1" })),
        }
    });

    let error = OutlookCampaignMailer
        .send(
            &outlook_connection().await?,
            &OutgoingMail::new("recipient@example.com", "Hello", "<p>Hi</p>").thread(Some(&thread)),
        )
        .await
        .unwrap_err();

    assert_eq!(error.message, "Outlook reply update failed.");
    assert_eq!(
        error.kind,
        MailErrorKind::Http {
            status: 429,
            error_code: Some("ApplicationThrottled".to_owned()),
        }
    );

    Ok(())
}

#[laravel::test]
async fn gmail_campaign_mailer_puts_unsubscribe_headers_in_the_raw_message(app: Application) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);
    let headers = vec![
        ("List-Unsubscribe".to_owned(), "<https://example.com/u>".to_owned()),
        (
            "List-Unsubscribe-Post".to_owned(),
            "List-Unsubscribe=One-Click".to_owned(),
        ),
    ];

    GmailCampaignMailer
        .send(
            &gmail_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>")
                .headers(&headers)
                .to_name(Some("Ada Lovelace")),
        )
        .await
        .unwrap();

    let mime = gmail.mime(0);

    for expected in [
        "List-Unsubscribe: <https://example.com/u>",
        "List-Unsubscribe-Post: List-Unsubscribe=One-Click",
        "multipart/alternative;",
        "Content-Type: text/plain;",
        "To: \"Ada Lovelace\" <to@example.com>",
    ] {
        assert!(mime.contains(expected), "{expected} in {mime}");
    }

    Ok(())
}

#[laravel::test]
async fn gmail_campaign_mailer_files_a_follow_up_into_the_previous_conversation(
    app: Application,
) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);
    let thread = EmailThread {
        message_id: Some("<first@example.com>".to_owned()),
        thread_id: Some("gmail-thread-1".to_owned()),
        reply_to_id: None,
    };

    let result = GmailCampaignMailer
        .send(
            &gmail_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>").thread(Some(&thread)),
        )
        .await
        .unwrap();

    assert_eq!(gmail.sent.lock().unwrap()[0].1.as_deref(), Some("gmail-thread-1"));

    let mime = gmail.mime(0);

    assert!(mime.contains("In-Reply-To: <first@example.com>"), "{mime}");
    assert!(mime.contains("References: <first@example.com>"), "{mime}");

    let message_id = result.message_id.expect("a message id");

    assert!(message_id.starts_with('<') && message_id.ends_with('>'));
    assert!(mime.contains(&format!("Message-ID: {message_id}")), "{mime}");
    assert_eq!(result.thread_id.as_deref(), Some("thread-1"));

    Ok(())
}

#[laravel::test]
async fn gmail_campaign_mailer_starts_a_new_conversation_without_a_thread_context(
    app: Application,
) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);

    GmailCampaignMailer
        .send(
            &gmail_connection().await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap();

    assert_eq!(gmail.sent.lock().unwrap()[0].1, None);

    Ok(())
}

#[laravel::test]
async fn gmail_campaign_mailer_wraps_api_failures_but_not_runtime_ones(app: Application) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);
    let connection = gmail_connection().await?;
    let mail = OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>");

    let google = MailError::google(
        "{}",
        403,
        vec![GoogleError {
            reason: Some("rateLimitExceeded".to_owned()),
            message: None,
        }],
    );

    *gmail.send_failure.lock().unwrap() = Some(MailError::runtime("Gmail send failed: {}").with_previous(google));

    let error = GmailCampaignMailer.send(&connection, &mail).await.unwrap_err();

    // The Gmail API already wraps its own failures, so the mailer leaves them alone.
    assert_eq!(error.message, "Gmail send failed: {}");
    assert!(matches!(
        error.previous.as_deref().map(|previous| &previous.kind),
        Some(MailErrorKind::Google { status: 403, .. })
    ));
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Transient);

    *gmail.send_failure.lock().unwrap() = Some(MailError::authentication("expired"));

    let error = GmailCampaignMailer.send(&connection, &mail).await.unwrap_err();

    assert_eq!(error.message, "Gmail authentication or send failed.");
    assert_eq!(
        error.previous.as_deref().map(|previous| previous.message.as_str()),
        Some("expired")
    );
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Connection);

    Ok(())
}

#[laravel::test]
async fn mailers_refuse_connections_of_another_type(app: Application) -> laravel::Result<()> {
    FakeGmail::install(&app);
    let mail = OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>");

    let error = GmailCampaignMailer
        .send(&smtp_connection().await?, &mail)
        .await
        .unwrap_err();

    assert_eq!(error.message, "GmailCampaignMailer requires a Gmail connection.");

    let error = OutlookCampaignMailer
        .send(&gmail_connection().await?, &mail)
        .await
        .unwrap_err();

    assert_eq!(error.message, "OutlookCampaignMailer requires an Outlook connection.");

    Ok(())
}
