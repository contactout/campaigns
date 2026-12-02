mod support;

use app::models::{MailerType, Team};
use app::services::mail::{EmailThread, build_message};
use laravel::testing::prelude::*;
use mail_parser::MessageParser;
use support::mail;

async fn connection() -> laravel::Result<app::models::MailerConnection> {
    let team = Team::factory().create().await?;

    mail::connection(&team, MailerType::Smtp, mail::smtp_settings()).await
}

#[laravel::test]
async fn the_message_carries_html_and_plain_text_alternatives(_app: Application) -> laravel::Result<()> {
    let connection = connection().await?;
    let html = "<p>Hello Zoë &amp; Ada<br>Welcome!</p><p><a href=\"https://example.com/?a=1&amp;b=2\">Our site</a></p>";

    let message = build_message(
        &connection,
        "ada@example.com",
        "Hello",
        html,
        &[],
        None,
        Some("Zoë, Ada"),
    )?;
    let wire = String::from_utf8_lossy(&message.formatted()).into_owned();

    assert!(message.text.contains("Hello Zoë & Ada\nWelcome!"));
    assert!(message.text.contains("Our site <https://example.com/?a=1&b=2>"));
    assert!(!message.text.contains("<p>"));
    assert_eq!(message.html, html);
    assert_eq!(message.to_name.as_deref(), Some("Zoë, Ada"));
    assert!(wire.contains("multipart/alternative;"));
    assert!(wire.contains("Content-Type: text/plain;"));
    assert!(wire.contains("Content-Type: text/html;"));
    assert!(wire.contains("From: \"From Name\" <from@example.com>"), "{wire}");

    Ok(())
}

#[laravel::test]
async fn display_names_with_quotes_brackets_and_backslashes_survive_unchanged(
    _app: Application,
) -> laravel::Result<()> {
    let connection = connection().await?;

    for name in ["Ada <CEO>", "Ada \"The Countess\" L", "Ada \\ L", "Zoë, Ada"] {
        let message = build_message(
            &connection,
            "ada@example.com",
            "Hello",
            "<p>Hi</p>",
            &[],
            None,
            Some(name),
        )?;
        let wire = message.formatted();
        let parsed = MessageParser::default().parse(&wire).expect("the message parses");
        let to = parsed.to().and_then(|to| to.first()).expect("a recipient");

        assert_eq!(to.name(), Some(name));
        assert_eq!(to.address(), Some("ada@example.com"));
    }

    Ok(())
}

#[laravel::test]
async fn extra_headers_and_thread_headers_are_added(_app: Application) -> laravel::Result<()> {
    let connection = connection().await?;
    let headers = vec![
        (
            "List-Unsubscribe".to_owned(),
            "<https://example.com/unsubscribe/1>".to_owned(),
        ),
        (
            "List-Unsubscribe-Post".to_owned(),
            "List-Unsubscribe=One-Click".to_owned(),
        ),
    ];
    let thread = EmailThread {
        message_id: Some("previous@example.com".to_owned()),
        ..EmailThread::default()
    };

    let message = build_message(
        &connection,
        "ada@example.com",
        "Re: Hello",
        "<p>Hi</p>",
        &headers,
        Some(&thread),
        None,
    )?;
    let wire = String::from_utf8_lossy(&message.formatted()).into_owned();

    assert!(
        wire.contains("List-Unsubscribe: <https://example.com/unsubscribe/1>"),
        "{wire}"
    );
    assert!(
        wire.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click"),
        "{wire}"
    );
    assert!(wire.contains("In-Reply-To: <previous@example.com>"), "{wire}");
    assert!(wire.contains("References: <previous@example.com>"), "{wire}");
    assert!(wire.contains(&format!("Message-ID: {}", message.message_id)), "{wire}");

    // A message id that already has brackets is not wrapped twice.
    let thread = EmailThread {
        message_id: Some("<previous@example.com>".to_owned()),
        ..EmailThread::default()
    };
    let message = build_message(
        &connection,
        "ada@example.com",
        "Re: Hello",
        "<p>Hi</p>",
        &[],
        Some(&thread),
        None,
    )?;

    assert!(String::from_utf8_lossy(&message.formatted()).contains("In-Reply-To: <previous@example.com>\r\n"));

    Ok(())
}

#[laravel::test]
async fn a_thread_without_a_message_id_adds_no_thread_headers(_app: Application) -> laravel::Result<()> {
    let connection = connection().await?;
    let thread = EmailThread {
        thread_id: Some("provider-thread".to_owned()),
        ..EmailThread::default()
    };

    let message = build_message(
        &connection,
        "ada@example.com",
        "Hello",
        "<p>Hi</p>",
        &[],
        Some(&thread),
        None,
    )?;
    let wire = String::from_utf8_lossy(&message.formatted()).into_owned();

    assert!(!wire.contains("In-Reply-To"));
    assert!(!wire.contains("References"));

    Ok(())
}

#[laravel::test]
async fn an_invalid_recipient_address_is_an_error(_app: Application) -> laravel::Result<()> {
    let connection = connection().await?;

    assert!(build_message(&connection, "not an address", "Hello", "<p>Hi</p>", &[], None, None).is_err());

    Ok(())
}
