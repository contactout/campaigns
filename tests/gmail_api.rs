mod support;

use std::collections::HashMap;

use app::services::mail::{
    GmailApi, GmailMessage, GoogleGmailApi, MailErrorKind, SendFailureClassifier, SendFailureType,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

/// Encode text the way the Gmail API returns body data.
fn data(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(text)
}

/// A Gmail API message part.
fn part(mime_type: &str, text: Option<&str>, parts: Vec<Value>, headers: &[(&str, &str)], filename: &str) -> Value {
    json!({
        "mimeType": mime_type,
        "filename": filename,
        "headers": headers.iter().map(|(name, value)| json!({ "name": name, "value": value })).collect::<Vec<_>>(),
        "body": match text {
            Some(text) => json!({ "size": text.len(), "data": data(text) }),
            None => json!({ "size": 0 }),
        },
        "parts": parts,
    })
}

fn text_part(mime_type: &str, text: &str) -> Value {
    part(mime_type, Some(text), vec![], &[], "")
}

/// A part whose body Gmail stores as an attachment.
fn stored_part(mime_type: &str, attachment_id: &str, filename: &str) -> Value {
    json!({
        "mimeType": mime_type,
        "filename": filename,
        "headers": [],
        "body": { "attachmentId": attachment_id, "size": 120 },
    })
}

fn json_response(status: u16, body: Value) -> client::FakeResponse {
    client::response().status(status).json(body)
}

struct Fetched {
    message: GmailMessage,
    /// The path of every request made, in order.
    paths: Vec<String>,
}

/// Fetch a message through the adapter with the Gmail API answering the given payload and
/// attachment bodies.
async fn fetch(payload: Value, attachments: &[(&str, &str)]) -> Fetched {
    let message = json!({
        "id": "gmail-id",
        "threadId": "gmail-thread",
        "snippet": "Address not found Your message wasn&#39;t delivered to ada@example.com",
        "internalDate": "1700000000000",
        "payload": payload,
    });

    let attachments: HashMap<String, String> = attachments
        .iter()
        .map(|(id, text)| ((*id).to_owned(), (*text).to_owned()))
        .collect();

    let http = client::fake().with(
        "gmail.googleapis.com/*",
        move |request: &Request| -> client::FakeResponse {
            match request.url().split_once("/attachments/") {
                Some((_, id)) => match attachments.get(id) {
                    Some(text) => json_response(200, json!({ "size": text.len(), "data": data(text) })),
                    None => json_response(404, json!({ "error": { "code": 404 } })),
                },
                None => json_response(200, message.clone()),
            }
        },
    );

    let message = GoogleGmailApi
        .get_message("access-token", "gmail-id")
        .await
        .unwrap()
        .expect("the message exists");

    let paths = http
        .sent()
        .iter()
        .map(|request| {
            let url = request.url().to_string();
            let path = url.trim_start_matches("https://gmail.googleapis.com");

            path.split('?').next().unwrap().to_owned()
        })
        .collect();

    Fetched { message, paths }
}

fn bounce(status: &str, quoted_body: &str) -> Value {
    part(
        "multipart/report",
        None,
        vec![
            part(
                "multipart/alternative",
                None,
                vec![
                    text_part(
                        "text/plain",
                        "** Address not found **\r\n\r\nYour message wasn't delivered to ada@example.com.\r\n",
                    ),
                    text_part("text/html", "<html><body>Address not found</body></html>"),
                ],
                &[],
                "",
            ),
            text_part(
                "message/delivery-status",
                &format!(
                    "Reporting-MTA: dns; googlemail.com\r\n\r\nFinal-Recipient: rfc822; ada@example.com\r\nAction: failed\r\nStatus: {status}\r\n"
                ),
            ),
            part(
                "message/rfc822",
                None,
                vec![part(
                    "text/plain",
                    Some(quoted_body),
                    vec![],
                    &[
                        ("From", "Sender <sender@example.com>"),
                        ("To", "ada@example.com"),
                        ("Subject", "Hello"),
                        ("Message-ID", "<sent-message-id@example.com>"),
                    ],
                    "",
                )],
                &[],
                "",
            ),
        ],
        &[
            ("From", "Mail Delivery Subsystem <mailer-daemon@googlemail.com>"),
            ("Subject", "Delivery Status Notification (Failure)"),
            ("Message-ID", "<bounce-id@mx.google.com>"),
        ],
        "",
    )
}

#[laravel::test]
async fn a_multipart_bounce_is_read_from_its_parts_instead_of_the_snippet(_app: Application) {
    let text = fetch(bounce("5.1.1", "Hi Ada"), &[]).await.message.text.unwrap();

    for expected in [
        "Your message wasn't delivered to ada@example.com.",
        "Status: 5.1.1",
        "Content-Type: message/rfc822\nFrom: Sender <sender@example.com>",
        "Message-ID: <sent-message-id@example.com>",
    ] {
        assert!(text.contains(expected), "{expected} in {text}");
    }

    assert!(!text.contains("<html>"), "{text}");
    assert!(text.find("Status: 5.1.1").unwrap() < text.find("Content-Type: message/rfc822").unwrap());
}

#[laravel::test]
async fn the_message_headers_become_the_inbound_fields(_app: Application) {
    let message = fetch(bounce("5.1.1", "Hi Ada"), &[]).await.message;

    assert_eq!(message.message_id, "<bounce-id@mx.google.com>");
    assert_eq!(message.from_email.as_deref(), Some("mailer-daemon@googlemail.com"));
    assert_eq!(message.subject, "Delivery Status Notification (Failure)");
    assert_eq!(message.in_reply_to, None);
    assert!(message.references.is_empty());
    assert_eq!(
        message.received_at,
        Some(Timestamp::from_millisecond(1_700_000_000_000).unwrap())
    );
}

#[laravel::test]
async fn reply_threading_headers_are_split_and_trimmed(_app: Application) {
    let message = fetch(
        part(
            "text/plain",
            Some("Sounds great."),
            vec![],
            &[
                ("From", "Ada <ADA@Example.com>"),
                ("Message-ID", "<reply@example.com>"),
                ("In-Reply-To", "  <sent@example.com> "),
                ("References", "<a@example.com>\r\n <b@example.com>  <sent@example.com>"),
            ],
            "",
        ),
        &[],
    )
    .await
    .message;

    assert_eq!(message.in_reply_to.as_deref(), Some("<sent@example.com>"));
    assert_eq!(
        message.references,
        ["<a@example.com>", "<b@example.com>", "<sent@example.com>"]
    );
    assert_eq!(message.from_email.as_deref(), Some("ada@example.com"));
}

#[laravel::test]
async fn a_message_without_headers_falls_back_to_its_id_and_the_snippet(_app: Application) {
    let message = fetch(
        json!({ "mimeType": "multipart/mixed", "headers": [], "parts": [] }),
        &[],
    )
    .await
    .message;

    assert_eq!(message.message_id, "gmail-id");
    assert_eq!(message.from_email, None);
    assert_eq!(message.subject, "");
    assert_eq!(
        message.text.as_deref(),
        Some("Address not found Your message wasn&#39;t delivered to ada@example.com")
    );
}

#[laravel::test]
async fn a_bare_address_in_from_is_used_when_it_is_valid(_app: Application) {
    for (from, expected) in [
        ("Ada@Example.com", Some("ada@example.com")),
        ("not an address", None),
        ("", None),
    ] {
        let message = fetch(part("text/plain", Some("Hi"), vec![], &[("From", from)], ""), &[])
            .await
            .message;

        assert_eq!(message.from_email.as_deref(), expected, "{from}");
    }
}

#[laravel::test]
async fn a_bounce_returning_only_the_original_headers_keeps_them_in_the_text(_app: Application) {
    let message = fetch(
        part(
            "multipart/report",
            None,
            vec![
                text_part(
                    "text/plain",
                    "Delivery to the following recipient failed permanently:\r\n\r\n    someone-else@example.org\r\n",
                ),
                text_part(
                    "message/delivery-status",
                    "Final-Recipient: rfc822; someone-else@example.org\r\nAction: failed\r\nStatus: 5.1.1\r\n",
                ),
                text_part(
                    "text/rfc822-headers",
                    "From: sender@example.com\r\nMessage-ID: <sent-message-id@example.com>\r\nSubject: Hello\r\n",
                ),
            ],
            &[
                ("From", "MAILER-DAEMON@example.org"),
                ("Subject", "Undelivered Mail Returned to Sender"),
            ],
            "",
        ),
        &[],
    )
    .await
    .message;

    let text = message.text.unwrap();

    assert!(
        text.contains("Content-Type: text/rfc822-headers\nFrom: sender@example.com"),
        "{text}"
    );
    assert!(text.contains("Message-ID: <sent-message-id@example.com>"), "{text}");
}

#[laravel::test]
async fn attachments_and_parts_without_a_body_are_left_out_of_the_message_text(_app: Application) {
    let message = fetch(
        part(
            "multipart/mixed",
            None,
            vec![
                text_part("text/plain", "Sounds great, let us talk."),
                json!({ "mimeType": "text/plain" }),
                part(
                    "text/csv",
                    Some("email\r\nbob@example.com"),
                    vec![],
                    &[],
                    "contacts.csv",
                ),
            ],
            &[("From", "ada@example.com"), ("Subject", "Re: Hello")],
            "",
        ),
        &[],
    )
    .await
    .message;

    assert_eq!(message.text.as_deref(), Some("Sounds great, let us talk."));
}

#[laravel::test]
async fn report_parts_gmail_stored_as_attachments_are_fetched_in_order(_app: Application) {
    let fetched = fetch(
        part(
            "multipart/report",
            None,
            vec![
                text_part(
                    "text/plain",
                    "Delivery to the following recipient failed permanently.\r\n",
                ),
                stored_part("message/delivery-status", "dsn-attachment", ""),
                stored_part("text/rfc822-headers", "headers-attachment", ""),
            ],
            &[
                ("From", "Mail Delivery Subsystem <mailer-daemon@googlemail.com>"),
                ("Subject", "Delivery Status Notification (Failure)"),
            ],
            "",
        ),
        &[
            (
                "dsn-attachment",
                "Final-Recipient: rfc822; ada@example.com\r\nAction: failed\r\nStatus: 5.1.1\r\n",
            ),
            (
                "headers-attachment",
                "From: sender@example.com\r\nMessage-ID: <sent-message-id@example.com>\r\n",
            ),
        ],
    )
    .await;

    assert_eq!(
        fetched.paths,
        [
            "/gmail/v1/users/me/messages/gmail-id",
            "/gmail/v1/users/me/messages/gmail-id/attachments/dsn-attachment",
            "/gmail/v1/users/me/messages/gmail-id/attachments/headers-attachment",
        ]
    );

    let text = fetched.message.text.unwrap();

    assert!(
        text.contains("failed permanently.\r\n\nFinal-Recipient: rfc822; ada@example.com"),
        "{text}"
    );
    assert!(
        text.contains("Status: 5.1.1\r\n\nContent-Type: text/rfc822-headers\nFrom: sender@example.com"),
        "{text}"
    );
}

#[laravel::test]
async fn an_attachment_gmail_no_longer_has_reads_as_empty(_app: Application) {
    let fetched = fetch(
        part(
            "multipart/mixed",
            None,
            vec![
                text_part("text/plain", "Hello there."),
                stored_part("text/plain", "gone", ""),
            ],
            &[],
            "",
        ),
        &[],
    )
    .await;

    assert_eq!(fetched.paths.len(), 2);
    assert_eq!(fetched.message.text.as_deref(), Some("Hello there."));
}

#[laravel::test]
async fn a_file_attached_with_a_filename_is_never_fetched(_app: Application) {
    let fetched = fetch(
        part(
            "multipart/mixed",
            None,
            vec![
                text_part("text/plain", "Sounds great, let us talk."),
                stored_part("text/plain", "notes-attachment", "notes.txt"),
                stored_part("text/rfc822-headers", "headers-attachment", "headers.txt"),
            ],
            &[("From", "ada@example.com"), ("Subject", "Re: Hello")],
            "",
        ),
        &[],
    )
    .await;

    assert_eq!(fetched.paths, ["/gmail/v1/users/me/messages/gmail-id"]);
    assert_eq!(
        fetched.message.text.as_deref(),
        Some("Sounds great, let us talk.\nContent-Type: text/rfc822-headers")
    );
}

#[laravel::test]
async fn a_single_part_message_is_still_read_from_its_top_level_body(_app: Application) {
    let message = fetch(
        part(
            "text/plain",
            Some("Sounds great, let us talk."),
            vec![],
            &[("From", "Ada <ada@example.com>"), ("Subject", "Re: Hello")],
            "",
        ),
        &[],
    )
    .await
    .message;

    assert_eq!(message.text.as_deref(), Some("Sounds great, let us talk."));
    assert_eq!(message.from_email.as_deref(), Some("ada@example.com"));
}

#[laravel::test]
async fn a_message_gmail_no_longer_has_is_none(_app: Application) {
    let _http = client::fake().with(
        "gmail.googleapis.com/*",
        json_response(404, json!({ "error": { "code": 404 } })),
    );

    assert_eq!(GoogleGmailApi.get_message("token", "gone").await.unwrap(), None);
}

#[laravel::test]
async fn other_fetch_failures_are_wrapped_with_the_google_error(_app: Application) {
    let _http = client::fake().with(
        "gmail.googleapis.com/*",
        json_response(
            500,
            json!({ "error": { "code": 500, "errors": [{ "reason": "backendError", "message": "Backend Error" }] } }),
        ),
    );

    let error = GoogleGmailApi.get_message("token", "id").await.unwrap_err();

    assert!(
        error.message.starts_with("Gmail message fetch failed: {"),
        "{}",
        error.message
    );
    assert!(matches!(
        error.previous.as_deref().map(|previous| &previous.kind),
        Some(MailErrorKind::Google { status: 500, errors }) if errors[0].reason.as_deref() == Some("backendError")
    ));
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Transient);
}

#[laravel::test]
async fn sending_posts_the_raw_message_into_the_thread(_app: Application) {
    let http = client::fake().with(
        "gmail.googleapis.com/gmail/v1/users/me/messages/send",
        json_response(200, json!({ "id": "sent-1", "threadId": "thread-9" })),
    );

    let sent = GoogleGmailApi
        .send_raw("access", "cmF3", Some("thread-1"))
        .await
        .unwrap();

    assert_eq!((sent.id.as_str(), sent.thread_id.as_str()), ("sent-1", "thread-9"));

    GoogleGmailApi.send_raw("access", "cmF3", None).await.unwrap();

    http.assert_sent(|request| {
        request.url() == "https://gmail.googleapis.com/gmail/v1/users/me/messages/send"
            && request.has_header("authorization", "Bearer access")
            && request.data() == json!({ "raw": "cmF3", "threadId": "thread-1" })
    });
    http.assert_sent(|request| request.data() == json!({ "raw": "cmF3" }));
}

#[laravel::test]
async fn a_rejected_send_carries_the_google_reasons_the_classifier_reads(_app: Application) {
    for (status, reason, expected) in [
        (403, "rateLimitExceeded", SendFailureType::Transient),
        (403, "insufficientPermissions", SendFailureType::Connection),
        (401, "authError", SendFailureType::Connection),
    ] {
        let _http = client::fake().with(
            "gmail.googleapis.com/*",
            json_response(
                status,
                json!({ "error": { "errors": [{ "reason": reason, "message": "no" }] } }),
            ),
        );

        let error = GoogleGmailApi.send_raw("access", "cmF3", None).await.unwrap_err();

        assert!(error.message.starts_with("Gmail send failed: "), "{}", error.message);
        assert_eq!(SendFailureClassifier.classify(&error), expected, "{status} {reason}");
    }
}

#[laravel::test]
async fn an_unreachable_gmail_is_a_transient_failure(_app: Application) {
    let _http = client::fake().with("gmail.googleapis.com/*", client::failed_connection());

    let error = GoogleGmailApi.send_raw("access", "cmF3", None).await.unwrap_err();

    assert!(error.message.starts_with("Gmail send failed: "), "{}", error.message);
    assert_eq!(SendFailureClassifier.classify(&error), SendFailureType::Transient);
}

#[laravel::test]
async fn the_profile_email_comes_from_the_profile_endpoint(_app: Application) {
    let http = client::fake().with(
        "gmail.googleapis.com/gmail/v1/users/me/profile",
        json_response(200, json!({ "emailAddress": "ada@gmail.com" })),
    );

    assert_eq!(
        GoogleGmailApi.get_profile_email("access").await.unwrap(),
        "ada@gmail.com"
    );

    http.assert_sent_count(1);

    let _http = client::fake().with("gmail.googleapis.com/*", json_response(200, json!({})));

    assert_eq!(
        GoogleGmailApi.get_profile_email("access").await.unwrap_err().message,
        "Gmail profile did not include an email address."
    );
}

#[laravel::test]
async fn listing_returns_the_ids_and_the_next_page_token(_app: Application) {
    let http = client::fake().with(
        "gmail.googleapis.com/gmail/v1/users/me/messages*",
        json_response(
            200,
            json!({ "messages": [{ "id": "a" }, { "id": "" }, { "id": "b" }], "nextPageToken": "page-2" }),
        ),
    );

    let page = GoogleGmailApi
        .list_message_ids("access", "is:unread -from:me", Some("page-1"), 25)
        .await
        .unwrap();

    assert_eq!(page.ids, ["a", "b"]);
    assert_eq!(page.next_page_token.as_deref(), Some("page-2"));

    http.assert_sent(|request| {
        let url = request.url().to_string();

        url.contains("q=is%3Aunread+-from%3Ame")
            || url.contains("q=is%3Aunread%20-from%3Ame")
            || url.contains("q=is:unread")
    });
    http.assert_sent(|request| request.url().contains("maxResults=25") && request.url().contains("pageToken=page-1"));

    let _http = client::fake().with("gmail.googleapis.com/*", json_response(200, json!({})));
    let page = GoogleGmailApi.list_message_ids("access", "q", None, 100).await.unwrap();

    assert!(page.ids.is_empty());
    assert_eq!(page.next_page_token, None);
}
