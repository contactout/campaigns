mod support;

use std::sync::{Arc, Mutex};

use app::models::{MailerConnection, MailerType, Team};
use app::services::mail::{
    CampaignMailer, MailErrorKind, NativeSmtpVerifier, OutgoingMail, SendFailureClassifier, SendFailureType,
    SmtpCampaignMailer, SmtpVerifier,
};
use laravel::testing::prelude::*;
use serde_json::json;
use support::mail::connection;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// How a scripted SMTP server answers the commands of one mail transaction.
#[derive(Clone)]
struct Script {
    greeting: &'static str,
    mail: &'static str,
    rcpt: &'static str,
    data: &'static str,
    end: &'static str,
}

impl Script {
    fn accepting() -> Self {
        Self {
            greeting: "220 mail.example.com ESMTP",
            mail: "250 2.1.0 Ok",
            rcpt: "250 2.1.5 Ok",
            data: "354 End data with <CR><LF>.<CR><LF>",
            end: "250 2.0.0 Ok: queued as ABC123",
        }
    }
}

/// A one-connection SMTP server on a free port. Everything the client sent is kept in the log.
async fn serve(script: Script) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&log);

    tokio::spawn(async move {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        writer
            .write_all(format!("{}\r\n", script.greeting).as_bytes())
            .await
            .unwrap();

        let mut line = String::new();

        loop {
            line.clear();

            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                return;
            }

            let command = line.trim_end().to_owned();
            seen.lock().unwrap().push(command.clone());

            let upper = command.to_ascii_uppercase();

            let reply = if upper.starts_with("EHLO") {
                "250-mail.example.com\r\n250 8BITMIME\r\n".to_owned()
            } else if upper.starts_with("MAIL FROM") {
                format!("{}\r\n", script.mail)
            } else if upper.starts_with("RCPT TO") {
                format!("{}\r\n", script.rcpt)
            } else if upper == "DATA" {
                writer
                    .write_all(format!("{}\r\n", script.data).as_bytes())
                    .await
                    .unwrap();

                if !script.data.starts_with("354") {
                    continue;
                }

                let mut body = String::new();

                loop {
                    line.clear();

                    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }

                    if line == ".\r\n" {
                        break;
                    }

                    body.push_str(&line);
                }

                seen.lock().unwrap().push(format!("BODY\n{body}"));

                format!("{}\r\n", script.end)
            } else if upper == "QUIT" {
                writer.write_all(b"221 Bye\r\n").await.unwrap();

                return;
            } else {
                "250 Ok\r\n".to_owned()
            };

            writer.write_all(reply.as_bytes()).await.unwrap();
        }
    });

    (port, log)
}

async fn smtp_connection(port: u16) -> laravel::Result<MailerConnection> {
    let team = Team::factory().create().await?;

    connection(
        &team,
        MailerType::Smtp,
        json!({
            "host": "127.0.0.1",
            "port": port,
            "encryption": "none",
            "from_email": "ada@example.com",
            "from_name": "Ada",
        }),
    )
    .await
}

#[laravel::test]
async fn a_message_is_delivered_through_one_smtp_transaction(_app: Application) -> laravel::Result<()> {
    let (port, log) = serve(Script::accepting()).await;
    let connection = smtp_connection(port).await?;

    let result = SmtpCampaignMailer
        .send(
            &connection,
            &OutgoingMail::new("to@example.com", "Hello there", "<p>Hi</p>").to_name(Some("Grace")),
        )
        .await
        .unwrap();

    let log = log.lock().unwrap().clone();

    assert!(log[0].starts_with("EHLO "), "{log:?}");
    assert_eq!(log[1], "MAIL FROM:<ada@example.com>");
    assert_eq!(log[2], "RCPT TO:<to@example.com>");
    assert_eq!(log[3], "DATA");

    let body = &log[4];
    let message_id = result.message_id.expect("a message id");

    assert!(body.contains("Subject: Hello there"), "{body}");
    assert!(body.contains("To: Grace <to@example.com>"), "{body}");
    assert!(body.contains(&format!("Message-ID: {message_id}")), "{body}");
    assert!(body.contains("multipart/alternative"), "{body}");
    assert_eq!(log.last().unwrap(), "QUIT");

    Ok(())
}

#[laravel::test]
async fn a_refused_recipient_is_the_recipients_fault(_app: Application) -> laravel::Result<()> {
    let (port, log) = serve(Script {
        rcpt: "550 5.1.1 <to@example.com>: Recipient address rejected: User unknown",
        ..Script::accepting()
    })
    .await;

    let error = SmtpCampaignMailer
        .send(
            &smtp_connection(port).await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap_err();

    assert_eq!(error.kind, MailErrorKind::Smtp { code: 550 });
    assert!(
        error
            .message
            .contains("Expected response code \"250/251/252\" but got code \"550\""),
        "{}",
        error.message
    );
    assert!(error.message.contains("User unknown"), "{}", error.message);
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Recipient);

    // The transaction is dropped without sending any content.
    assert!(!log.lock().unwrap().iter().any(|line| line == "DATA"));

    Ok(())
}

#[laravel::test]
async fn a_policy_refusal_at_rcpt_is_not_the_recipients_fault(_app: Application) -> laravel::Result<()> {
    let (port, _log) = serve(Script {
        rcpt: "554 5.7.1 <to@example.com>: Relay access denied",
        ..Script::accepting()
    })
    .await;

    let error = SmtpCampaignMailer
        .send(
            &smtp_connection(port).await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap_err();

    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Transient);

    Ok(())
}

#[laravel::test]
async fn the_same_code_after_mail_from_or_data_is_not_the_recipients_fault(_app: Application) -> laravel::Result<()> {
    for script in [
        Script {
            mail: "550 5.7.0 Sender rejected",
            ..Script::accepting()
        },
        Script {
            data: "554 5.6.0 Message content rejected",
            ..Script::accepting()
        },
        Script {
            end: "554 5.7.1 Spam message rejected",
            ..Script::accepting()
        },
    ] {
        let (port, _log) = serve(script).await;

        let error = SmtpCampaignMailer
            .send(
                &smtp_connection(port).await?,
                &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
            )
            .await
            .unwrap_err();

        assert!(
            matches!(error.kind, MailErrorKind::Smtp { code: 550 | 554 }),
            "{error:?}"
        );
        assert_eq!(
            SendFailureClassifier.classify(&error),
            SendFailureType::Transient,
            "{}",
            error.message
        );
    }

    Ok(())
}

#[laravel::test]
async fn a_temporary_refusal_is_transient(_app: Application) -> laravel::Result<()> {
    let (port, _log) = serve(Script {
        rcpt: "451 4.3.0 Try again later",
        ..Script::accepting()
    })
    .await;

    let error = SmtpCampaignMailer
        .send(
            &smtp_connection(port).await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap_err();

    assert_eq!(error.kind, MailErrorKind::Smtp { code: 451 });
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Transient);

    Ok(())
}

#[laravel::test]
async fn a_server_that_cannot_be_reached_is_a_transient_transport_failure(_app: Application) -> laravel::Result<()> {
    // Bind and drop to find a port nothing listens on.
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let error = SmtpCampaignMailer
        .send(
            &smtp_connection(port).await?,
            &OutgoingMail::new("to@example.com", "Hello", "<p>Hi</p>"),
        )
        .await
        .unwrap_err();

    assert_eq!(error.kind, MailErrorKind::Smtp { code: 0 });
    assert!(
        error
            .message
            .starts_with("Connection could not be established with host"),
        "{}",
        error.message
    );
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Transient);

    Ok(())
}

#[laravel::test]
async fn the_verifier_accepts_a_server_that_greets_with_a_2xx(_app: Application) -> laravel::Result<()> {
    let (port, _log) = serve(Script::accepting()).await;

    NativeSmtpVerifier.verify(&smtp_connection(port).await?).await.unwrap();

    Ok(())
}

#[laravel::test]
async fn the_verifier_rejects_a_server_without_a_valid_greeting(_app: Application) -> laravel::Result<()> {
    let (port, _log) = serve(Script {
        greeting: "554 No SMTP service here",
        ..Script::accepting()
    })
    .await;

    let error = NativeSmtpVerifier
        .verify(&smtp_connection(port).await?)
        .await
        .unwrap_err();

    assert_eq!(error.kind, MailErrorKind::Runtime);
    assert_eq!(
        error.message,
        format!("The SMTP server at tcp://127.0.0.1:{port} did not return a valid greeting.")
    );

    Ok(())
}

#[laravel::test]
async fn the_verifier_reports_a_refused_connection(_app: Application) -> laravel::Result<()> {
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let error = NativeSmtpVerifier
        .verify(&smtp_connection(port).await?)
        .await
        .unwrap_err();

    assert_eq!(
        error.message,
        format!("Could not connect to tcp://127.0.0.1:{port}: Connection refused")
    );

    Ok(())
}
