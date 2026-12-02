#![allow(dead_code)]

use std::collections::HashMap;

use app::services::mail::{GmailApi, GmailMessage, GoogleGmailApi};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client::{self, Request};
use serde_json::{Value, json};

/// Encode text the way the Gmail API returns body data.
pub fn data(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(text)
}

/// A Gmail API message part.
pub fn part(mime_type: &str, text: Option<&str>, parts: Vec<Value>, headers: &[(&str, &str)], filename: &str) -> Value {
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

pub fn text_part(mime_type: &str, text: &str) -> Value {
    part(mime_type, Some(text), vec![], &[], "")
}

/// A part whose body Gmail stores as an attachment.
pub fn stored_part(mime_type: &str, attachment_id: &str, filename: &str) -> Value {
    json!({
        "mimeType": mime_type,
        "filename": filename,
        "headers": [],
        "body": { "attachmentId": attachment_id, "size": 120 },
    })
}

pub fn json_response(status: u16, body: Value) -> client::FakeResponse {
    client::response().status(status).json(body)
}

pub struct Fetched {
    pub message: GmailMessage,
    /// The path of every request made, in order.
    pub paths: Vec<String>,
}

/// Fetch a message through the adapter with the Gmail API answering the given payload and
/// attachment bodies.
pub async fn fetch(payload: Value, attachments: &[(&str, &str)]) -> Fetched {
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

pub fn bounce(status: &str, quoted_body: &str) -> Value {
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
