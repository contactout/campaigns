mod support;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use app::models::{MailerConnection, MailerType, Team};
use app::services::mail::{
    GmailApi, GmailMailboxReader, GmailMessage, GmailPage, GmailSent, ImapMailboxReader, MailError, MailboxBatch,
    MailboxReader, MailboxReaderResolver, OutlookMailboxReader,
};
use async_trait::async_trait;
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;
use support::mail::{FakeGmail, connection, oauth_settings};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

fn at(time: &str) -> Timestamp {
    time.parse().unwrap()
}

async fn oauth_connection(mailer_type: MailerType) -> laravel::Result<MailerConnection> {
    let team = Team::factory().create().await?;

    connection(&team, mailer_type, oauth_settings("ada@example.com")).await
}

fn ids(batch: &MailboxBatch) -> Vec<&str> {
    batch
        .messages
        .iter()
        .map(|message| message.message_id.as_str())
        .collect()
}

/// A Gmail API serving pages of message ids, newest first.
#[derive(Default)]
struct PagedGmail {
    pages: Vec<Vec<&'static str>>,
    failing_id: Option<&'static str>,
    fail_list: bool,
    vanished: Vec<&'static str>,
    received_at: HashMap<&'static str, &'static str>,
    page_tokens: Mutex<Vec<Option<String>>>,
    fetched: Mutex<Vec<String>>,
    queries: Mutex<Vec<String>>,
}

impl PagedGmail {
    fn install(app: &Application, gmail: PagedGmail) -> Arc<Self> {
        let gmail = Arc::new(gmail);

        app.swap_as(Arc::clone(&gmail) as Arc<dyn GmailApi>);

        gmail
    }
}

#[async_trait]
impl GmailApi for PagedGmail {
    async fn send_raw(&self, _: &str, _: &str, _: Option<&str>) -> Result<GmailSent, MailError> {
        unreachable!("readers never send")
    }

    async fn get_profile_email(&self, _: &str) -> Result<String, MailError> {
        Ok("ada@example.com".to_owned())
    }

    async fn list_message_ids(
        &self,
        _access_token: &str,
        query: &str,
        page_token: Option<&str>,
        _max_results: u32,
    ) -> Result<GmailPage, MailError> {
        if self.fail_list {
            return Err(MailError::runtime("Gmail message list failed: timeout"));
        }

        self.page_tokens.lock().unwrap().push(page_token.map(str::to_owned));
        self.queries.lock().unwrap().push(query.to_owned());

        let index = page_token.map_or(0, |token| token.parse::<usize>().unwrap());

        Ok(GmailPage {
            ids: self.pages[index].iter().map(|id| (*id).to_owned()).collect(),
            next_page_token: (index + 1 < self.pages.len()).then(|| (index + 1).to_string()),
        })
    }

    async fn get_message(&self, _access_token: &str, message_id: &str) -> Result<Option<GmailMessage>, MailError> {
        self.fetched.lock().unwrap().push(message_id.to_owned());

        if self.failing_id == Some(message_id) {
            return Err(MailError::runtime("Gmail message fetch failed: 503"));
        }

        if self.vanished.contains(&message_id) {
            return Ok(None);
        }

        let received = self
            .received_at
            .get(message_id)
            .copied()
            .unwrap_or("2026-03-01T07:00:00Z");

        Ok(Some(GmailMessage {
            message_id: format!("<{message_id}@mail.gmail.com>"),
            from_email: Some("someone@example.com".to_owned()),
            received_at: Some(at(received)),
            ..GmailMessage::default()
        }))
    }
}

#[laravel::test]
async fn the_gmail_reader_lists_every_page_and_fetches_all_messages_when_they_fit_the_limit(
    app: Application,
) -> laravel::Result<()> {
    let gmail = PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec!["d", "c"], vec!["b"], vec!["a"]],
            ..PagedGmail::default()
        },
    );

    let batch = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T06:00:00Z")),
            10,
            None,
            &[],
        )
        .await
        .unwrap();

    assert_eq!(
        ids(&batch),
        [
            "<a@mail.gmail.com>",
            "<b@mail.gmail.com>",
            "<c@mail.gmail.com>",
            "<d@mail.gmail.com>"
        ]
    );
    assert!(!batch.has_more);
    assert_eq!(batch.messages[0].received_at, Some(at("2026-03-01T07:00:00Z")));
    assert_eq!(batch.messages[0].mailbox_id.as_deref(), Some("a"));
    assert_eq!(
        *gmail.page_tokens.lock().unwrap(),
        [None, Some("1".to_owned()), Some("2".to_owned())]
    );

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_fetches_only_the_oldest_messages_up_to_the_limit(app: Application) -> laravel::Result<()> {
    let gmail = PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec!["e", "d", "c"], vec!["b", "a"]],
            ..PagedGmail::default()
        },
    );

    let batch = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T06:00:00Z")),
            2,
            None,
            &[],
        )
        .await
        .unwrap();

    assert_eq!(ids(&batch), ["<a@mail.gmail.com>", "<b@mail.gmail.com>"]);
    assert!(batch.has_more);
    assert_eq!(*gmail.fetched.lock().unwrap(), ["a", "b"]);

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_skips_a_message_deleted_after_it_was_listed(app: Application) -> laravel::Result<()> {
    PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec!["c", "b", "a"]],
            vanished: vec!["b"],
            ..PagedGmail::default()
        },
    );

    let batch = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T06:00:00Z")),
            10,
            None,
            &[],
        )
        .await
        .unwrap();

    assert_eq!(ids(&batch), ["<a@mail.gmail.com>", "<c@mail.gmail.com>"]);
    assert!(!batch.has_more);

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_widens_its_search_to_whole_seconds_and_drops_what_falls_outside_the_window(
    app: Application,
) -> laravel::Result<()> {
    let gmail = PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec!["after", "in", "early"]],
            received_at: HashMap::from([
                ("early", "2026-03-01T06:59:59.500Z"),
                ("in", "2026-03-01T07:00:00.250Z"),
                ("after", "2026-03-01T07:00:01Z"),
            ]),
            ..PagedGmail::default()
        },
    );

    let since = at("2026-03-01T07:00:00Z");
    let before = since.checked_add(1.second()).unwrap();

    let batch = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(since),
            10,
            Some(before),
            &[],
        )
        .await
        .unwrap();

    assert_eq!(
        *gmail.queries.lock().unwrap(),
        [format!(
            "after:{} -from:me before:{}",
            since.as_second() - 1,
            since.as_second() + 1
        )]
    );
    assert_eq!(ids(&batch), ["<in@mail.gmail.com>"]);
    assert_eq!(batch.messages[0].mailbox_id.as_deref(), Some("in"));
    assert!(!batch.has_more);

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_rounds_a_fractional_upper_bound_up_to_the_next_second(
    app: Application,
) -> laravel::Result<()> {
    let gmail = PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec![]],
            ..PagedGmail::default()
        },
    );

    let before = at("2026-03-01T07:00:00.500Z");

    GmailMailboxReader
        .fetch(&oauth_connection(MailerType::Gmail).await?, None, 10, Some(before), &[])
        .await
        .unwrap();

    assert_eq!(
        *gmail.queries.lock().unwrap(),
        [format!("is:unread -from:me before:{}", before.as_second() + 1)]
    );

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_does_not_let_mail_from_before_the_cursor_fill_the_batch(
    app: Application,
) -> laravel::Result<()> {
    let early: Vec<&'static str> = (1..=150)
        .map(|n| &*Box::leak(format!("early-{n}").into_boxed_str()))
        .collect();
    let mut listing = vec!["y", "x"];
    listing.extend(early.iter().rev());

    let mut received_at: HashMap<&'static str, &'static str> =
        early.iter().map(|id| (*id, "2026-03-01T06:59:59.500Z")).collect();
    received_at.insert("x", "2026-03-01T07:00:10Z");
    received_at.insert("y", "2026-03-01T07:00:20Z");

    PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![listing],
            received_at,
            ..PagedGmail::default()
        },
    );

    let batch = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T07:00:00Z")),
            100,
            None,
            &[],
        )
        .await
        .unwrap();

    assert_eq!(ids(&batch), ["<x@mail.gmail.com>", "<y@mail.gmail.com>"]);
    assert!(!batch.has_more);

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_skips_already_processed_ids_without_fetching_them(app: Application) -> laravel::Result<()> {
    let gmail = PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec!["c", "b", "a"]],
            ..PagedGmail::default()
        },
    );

    let batch = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T06:00:00Z")),
            1,
            None,
            &["a".to_owned()],
        )
        .await
        .unwrap();

    assert_eq!(ids(&batch), ["<b@mail.gmail.com>"]);
    assert!(batch.has_more);
    assert_eq!(*gmail.fetched.lock().unwrap(), ["b"]);

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_fails_instead_of_returning_an_empty_mailbox_when_listing_fails(
    app: Application,
) -> laravel::Result<()> {
    PagedGmail::install(
        &app,
        PagedGmail {
            fail_list: true,
            ..PagedGmail::default()
        },
    );

    let error = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T06:00:00Z")),
            10,
            None,
            &[],
        )
        .await
        .unwrap_err();

    assert!(error.message.contains("Gmail message list failed"), "{}", error.message);

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_fails_instead_of_skipping_a_message_it_could_not_fetch(
    app: Application,
) -> laravel::Result<()> {
    PagedGmail::install(
        &app,
        PagedGmail {
            pages: vec![vec!["c", "b", "a"]],
            failing_id: Some("b"),
            ..PagedGmail::default()
        },
    );

    let error = GmailMailboxReader
        .fetch(
            &oauth_connection(MailerType::Gmail).await?,
            Some(at("2026-03-01T06:00:00Z")),
            10,
            None,
            &[],
        )
        .await
        .unwrap_err();

    assert!(
        error.message.contains("Gmail message fetch failed"),
        "{}",
        error.message
    );

    Ok(())
}

#[laravel::test]
async fn the_gmail_reader_excludes_the_connections_own_sent_mail_from_the_poll(
    app: Application,
) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);
    let connection = oauth_connection(MailerType::Gmail).await?;
    let since = at("2026-01-01T00:00:00Z");

    GmailMailboxReader
        .fetch(&connection, Some(since), 100, None, &[])
        .await
        .unwrap();
    GmailMailboxReader
        .fetch(&connection, None, 100, None, &[])
        .await
        .unwrap();

    assert_eq!(
        *gmail.queries.lock().unwrap(),
        [
            format!("after:{} -from:me", since.as_second() - 1),
            "is:unread -from:me".to_owned()
        ]
    );

    Ok(())
}

#[laravel::test]
async fn readers_return_an_empty_batch_for_a_connection_that_cannot_be_read(app: Application) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);
    let team = Team::factory().create().await?;

    let mut no_tokens = oauth_settings("ada@example.com");
    no_tokens["access_token"] = json!("");
    no_tokens["refresh_token"] = json!("");

    let blank = connection(&team, MailerType::Gmail, no_tokens.clone()).await?;
    let outlook_blank = connection(&team, MailerType::Outlook, no_tokens).await?;
    let wrong_type = oauth_connection(MailerType::Outlook).await?;

    assert!(
        GmailMailboxReader
            .fetch(&blank, None, 10, None, &[])
            .await
            .unwrap()
            .messages
            .is_empty()
    );
    assert!(
        GmailMailboxReader
            .fetch(&wrong_type, None, 10, None, &[])
            .await
            .unwrap()
            .messages
            .is_empty()
    );
    assert!(
        OutlookMailboxReader
            .fetch(&outlook_blank, None, 10, None, &[])
            .await
            .unwrap()
            .messages
            .is_empty()
    );
    assert!(gmail.queries.lock().unwrap().is_empty());

    Ok(())
}

fn decoded(url: &str) -> String {
    let spaced = url.replace('+', " ");
    let bytes = spaced.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(byte) = spaced
                .get(index + 1..index + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            index += 3;

            continue;
        }

        out.push(bytes[index]);
        index += 1;
    }

    String::from_utf8(out).unwrap()
}

/// A fake Graph serving two pages of inbox messages, oldest first.
fn fake_graph() -> client::HttpFake {
    client::fake().with("graph.microsoft.com/*", |request: &Request| -> client::FakeResponse {
        let body = if request.url().contains("skiptoken=page2") {
            json!({ "value": [
                { "internetMessageId": "<three@outlook.com>", "receivedDateTime": "2026-03-01T07:02:00Z" },
            ] })
        } else {
            json!({
                "value": [
                    { "internetMessageId": "<one@outlook.com>", "receivedDateTime": "2026-03-01T07:00:00Z" },
                    { "internetMessageId": "<two@outlook.com>", "receivedDateTime": "2026-03-01T07:01:00Z" },
                ],
                "@odata.nextLink": "https://graph.microsoft.com/v1.0/me/mailFolders/inbox/messages?$skiptoken=page2",
            })
        };

        client::response().status(200).json(body)
    })
}

fn requested(http: &client::HttpFake) -> Vec<String> {
    http.sent().iter().map(|request| decoded(request.url())).collect()
}

#[laravel::test]
async fn the_outlook_reader_follows_next_links_oldest_first_when_the_messages_fit_the_limit(
    _app: Application,
) -> laravel::Result<()> {
    let http = fake_graph();
    let since = at("2026-03-01T06:00:00Z");

    let batch = OutlookMailboxReader
        .fetch(
            &oauth_connection(MailerType::Outlook).await?,
            Some(since),
            10,
            None,
            &[],
        )
        .await
        .unwrap();

    assert_eq!(
        ids(&batch),
        ["<one@outlook.com>", "<two@outlook.com>", "<three@outlook.com>"]
    );
    assert!(!batch.has_more);
    assert_eq!(batch.messages[2].received_at, Some(at("2026-03-01T07:02:00Z")));

    let requests = requested(&http);

    assert_eq!(requests.len(), 2);
    assert!(requests[0].contains("$orderby=receivedDateTime asc"), "{}", requests[0]);
    assert!(requests[0].contains("$top=10"), "{}", requests[0]);
    assert!(
        requests[0].contains("$filter=receivedDateTime ge 2026-03-01T06:00:00+00:00"),
        "{}",
        requests[0]
    );
    assert_eq!(
        requests[1],
        "https://graph.microsoft.com/v1.0/me/mailFolders/inbox/messages?$skiptoken=page2"
    );

    Ok(())
}

#[laravel::test]
async fn the_outlook_reader_stops_at_the_limit_and_reports_that_more_mail_is_waiting(
    _app: Application,
) -> laravel::Result<()> {
    let http = fake_graph();

    let batch = OutlookMailboxReader
        .fetch(
            &oauth_connection(MailerType::Outlook).await?,
            Some(at("2026-03-01T06:00:00Z")),
            2,
            None,
            &[],
        )
        .await
        .unwrap();

    assert_eq!(ids(&batch), ["<one@outlook.com>", "<two@outlook.com>"]);
    assert!(batch.has_more);
    assert_eq!(http.sent().len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_outlook_reader_reads_a_bounded_window_and_skips_ids_already_processed_while_paging(
    _app: Application,
) -> laravel::Result<()> {
    let http = fake_graph();
    let since = at("2026-03-01T07:00:00Z");
    let before = since.checked_add(1.second()).unwrap();

    let batch = OutlookMailboxReader
        .fetch(
            &oauth_connection(MailerType::Outlook).await?,
            Some(since),
            2,
            Some(before),
            &["<one@outlook.com>".to_owned()],
        )
        .await
        .unwrap();

    assert_eq!(ids(&batch), ["<two@outlook.com>", "<three@outlook.com>"]);
    assert!(!batch.has_more);

    let requests = requested(&http);

    assert_eq!(requests.len(), 2);
    assert!(
        requests[0].contains(
            "$filter=receivedDateTime ge 2026-03-01T07:00:00+00:00 and receivedDateTime lt 2026-03-01T07:00:01+00:00"
        ),
        "{}",
        requests[0]
    );

    Ok(())
}

#[laravel::test]
async fn the_outlook_reader_fails_instead_of_returning_an_empty_mailbox_when_graph_fails(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        "graph.microsoft.com/*",
        client::response()
            .status(503)
            .json(json!({ "error": { "code": "ServiceUnavailable" } })),
    );

    let error = OutlookMailboxReader
        .fetch(
            &oauth_connection(MailerType::Outlook).await?,
            Some(at("2026-03-01T06:00:00Z")),
            10,
            None,
            &[],
        )
        .await
        .unwrap_err();

    assert_eq!(error.message, "Outlook mailbox read failed.");
    assert_eq!(
        error.kind,
        app::services::mail::MailErrorKind::Http {
            status: 503,
            error_code: Some("ServiceUnavailable".to_owned()),
        }
    );

    Ok(())
}

#[laravel::test]
async fn the_outlook_reader_builds_inbound_messages_from_graph_fields(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "graph.microsoft.com/*",
        client::response().status(200).json(json!({ "value": [
            {
                "id": "graph-1",
                "internetMessageId": "<reply@outlook.com>",
                "subject": "Re: Hello",
                "from": { "emailAddress": { "address": "Ada@Example.COM" } },
                "body": { "content": "<p>Sounds great</p>" },
                "bodyPreview": "Sounds great",
                "receivedDateTime": "2026-03-01T07:00:00Z",
                "internetMessageHeaders": [
                    { "name": "In-Reply-To", "value": " <sent@example.com> " },
                    { "name": "References", "value": "<a@example.com>\r\n <sent@example.com>" },
                    { "name": "", "value": "ignored" },
                ],
            },
            { "id": "graph-2", "bodyPreview": "Preview only" },
            "not a message",
        ] })),
    );

    let batch = OutlookMailboxReader
        .fetch(&oauth_connection(MailerType::Outlook).await?, None, 10, None, &[])
        .await
        .unwrap();

    assert_eq!(batch.messages.len(), 2);

    let reply = &batch.messages[0];

    assert_eq!(reply.message_id, "<reply@outlook.com>");
    assert_eq!(reply.in_reply_to.as_deref(), Some("<sent@example.com>"));
    assert_eq!(reply.references, ["<a@example.com>", "<sent@example.com>"]);
    assert_eq!(reply.from_email.as_deref(), Some("ada@example.com"));
    assert_eq!(reply.subject, "Re: Hello");
    assert_eq!(reply.text.as_deref(), Some("<p>Sounds great</p>"));
    assert_eq!(reply.mailbox_id, None);

    let preview = &batch.messages[1];

    assert_eq!(preview.message_id, "graph-2");
    assert_eq!(preview.text.as_deref(), Some("Preview only"));
    assert_eq!(preview.from_email, None);

    Ok(())
}

#[laravel::test]
async fn the_resolver_reads_through_the_reader_for_the_connection_type(app: Application) -> laravel::Result<()> {
    let gmail = FakeGmail::install(&app);

    MailboxReaderResolver
        .fetch(&oauth_connection(MailerType::Gmail).await?, None, 10, None, &[])
        .await
        .unwrap();

    assert_eq!(gmail.queries.lock().unwrap().len(), 1);

    let http = client::fake().with(
        "graph.microsoft.com/*",
        client::response().status(200).json(json!({ "value": [] })),
    );

    MailboxReaderResolver
        .fetch(&oauth_connection(MailerType::Outlook).await?, None, 10, None, &[])
        .await
        .unwrap();

    http.assert_sent_count(1);

    // An SMTP connection with no IMAP host has no mailbox to read.
    let team = Team::factory().create().await?;
    let smtp = connection(&team, MailerType::Smtp, support::mail::smtp_settings()).await?;

    assert!(
        MailboxReaderResolver
            .fetch(&smtp, None, 10, None, &[])
            .await
            .unwrap()
            .messages
            .is_empty()
    );

    Ok(())
}

/// A scripted IMAP server: it logs in anyone with the right password and serves fixed messages.
async fn imap_server(messages: Vec<(u32, String)>, password: &'static str) -> (u16, Arc<Mutex<Vec<String>>>) {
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

        writer.write_all(b"* OK IMAP4rev1 ready\r\n").await.unwrap();

        let mut line = String::new();

        loop {
            line.clear();

            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                return;
            }

            let command = line.trim_end().to_owned();
            seen.lock().unwrap().push(command.clone());

            let mut words = command.splitn(3, ' ');
            let tag = words.next().unwrap_or_default().to_owned();
            let name = words.next().unwrap_or_default().to_ascii_uppercase();
            let rest = words.next().unwrap_or_default().to_owned();

            let reply = match name.as_str() {
                "CAPABILITY" => format!("* CAPABILITY IMAP4rev1\r\n{tag} OK CAPABILITY completed\r\n"),
                "LOGIN" if rest.contains(password) => format!("{tag} OK LOGIN completed\r\n"),
                "LOGIN" => format!("{tag} NO [AUTHENTICATIONFAILED] Invalid credentials\r\n"),
                "SELECT" => format!(
                    "* {} EXISTS\r\n* 0 RECENT\r\n* FLAGS (\\Seen)\r\n* OK [UIDVALIDITY 1] ok\r\n{tag} OK [READ-WRITE] SELECT completed\r\n",
                    messages.len()
                ),
                "UID" if rest.to_ascii_uppercase().starts_with("SEARCH") => {
                    let found = messages
                        .iter()
                        .map(|(uid, _)| uid.to_string())
                        .collect::<Vec<_>>()
                        .join(" ");

                    format!("* SEARCH {found}\r\n{tag} OK SEARCH completed\r\n")
                }
                "UID" if rest.to_ascii_uppercase().starts_with("FETCH") => {
                    let wanted: Vec<u32> = rest
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or_default()
                        .split(',')
                        .filter_map(|uid| uid.parse().ok())
                        .collect();

                    // Servers may answer in any order.
                    let mut reply = String::new();

                    for (index, (uid, raw)) in messages.iter().enumerate().rev() {
                        if wanted.contains(uid) {
                            reply.push_str(&format!(
                                "* {} FETCH (UID {uid} BODY[] {{{}}}\r\n{raw})\r\n",
                                index + 1,
                                raw.len()
                            ));
                        }
                    }

                    reply.push_str(&format!("{tag} OK FETCH completed\r\n"));

                    reply
                }
                "LOGOUT" => {
                    writer
                        .write_all(format!("* BYE bye\r\n{tag} OK LOGOUT completed\r\n").as_bytes())
                        .await
                        .unwrap();

                    return;
                }
                _ => format!("{tag} BAD unknown command\r\n"),
            };

            writer.write_all(reply.as_bytes()).await.unwrap();
        }
    });

    (port, log)
}

async fn imap_connection(port: u16, password: &str) -> laravel::Result<MailerConnection> {
    let team = Team::factory().create().await?;

    connection(
        &team,
        MailerType::Smtp,
        json!({
            "host": "smtp.example.com",
            "port": 587,
            "encryption": "tls",
            "from_email": "ada@example.com",
            "imap_host": "127.0.0.1",
            "imap_port": port,
            "imap_encryption": "none",
            "imap_username": "ada",
            "imap_password": password,
        }),
    )
    .await
}

const REPLY: &str = "From: Ada <Ada@Example.com>\r\nTo: me@example.com\r\nSubject: Re: Hello\r\nMessage-ID: <reply-1@example.com>\r\nIn-Reply-To: <sent-1@example.com>\r\nReferences: <first@example.com>\r\n <sent-1@example.com>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nSounds great.\r\n";

const HTML_ONLY: &str = "From: bounce@example.org\r\nSubject: Undelivered\r\nMessage-ID: <html-1@example.org>\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Delivery failed</p>\r\n";

const ALTERNATIVE: &str = "From: Grace <grace@example.com>\r\nSubject: Hello\r\nMessage-ID: <alt-1@example.com>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nPlain words\r\n--b1\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Html words</p>\r\n--b1--\r\n";

#[laravel::test]
async fn the_imap_reader_reads_unread_mail_without_marking_it_seen(_app: Application) -> laravel::Result<()> {
    let (port, log) = imap_server(
        vec![
            (7, ALTERNATIVE.to_owned()),
            (4, REPLY.to_owned()),
            (9, HTML_ONLY.to_owned()),
        ],
        "secret",
    )
    .await;

    let batch = ImapMailboxReader
        .fetch(&imap_connection(port, "secret").await?, None, 100, None, &[])
        .await
        .unwrap();

    assert!(!batch.has_more);
    assert_eq!(
        ids(&batch),
        ["<reply-1@example.com>", "<alt-1@example.com>", "<html-1@example.org>"]
    );

    let reply = &batch.messages[0];

    assert_eq!(reply.in_reply_to.as_deref(), Some("<sent-1@example.com>"));
    assert_eq!(reply.references, ["<first@example.com>", "<sent-1@example.com>"]);
    assert_eq!(reply.from_email.as_deref(), Some("Ada@Example.com"));
    assert_eq!(reply.subject, "Re: Hello");
    assert_eq!(reply.text.as_deref().map(str::trim), Some("Sounds great."));

    assert_eq!(batch.messages[1].text.as_deref().map(str::trim), Some("Plain words"));
    assert_eq!(batch.messages[2].text, None);

    let log = log.lock().unwrap().clone();

    assert!(log.iter().any(|line| line.contains("SEARCH UNSEEN")), "{log:?}");
    assert!(log.iter().any(|line| line.contains("BODY.PEEK[]")), "{log:?}");
    assert!(log.iter().any(|line| line.contains("UID FETCH 4,7,9")), "{log:?}");
    assert!(
        log.iter().any(|line| line.contains("LOGIN") && line.contains("ada")),
        "{log:?}"
    );

    Ok(())
}

#[laravel::test]
async fn the_imap_reader_searches_by_date_when_given_a_cursor(_app: Application) -> laravel::Result<()> {
    let (port, log) = imap_server(vec![(1, REPLY.to_owned())], "secret").await;

    ImapMailboxReader
        .fetch(
            &imap_connection(port, "secret").await?,
            Some(at("2026-03-01T06:00:00Z")),
            100,
            None,
            &[],
        )
        .await
        .unwrap();

    assert!(
        log.lock()
            .unwrap()
            .iter()
            .any(|line| line.contains("SEARCH SINCE 01-Mar-2026"))
    );

    Ok(())
}

#[laravel::test]
async fn the_imap_reader_fails_when_the_server_refuses_the_login(_app: Application) -> laravel::Result<()> {
    let (port, _log) = imap_server(vec![], "secret").await;

    let error = ImapMailboxReader
        .fetch(&imap_connection(port, "wrong").await?, None, 100, None, &[])
        .await
        .unwrap_err();

    assert!(
        error
            .message
            .starts_with(&format!("IMAP request to 127.0.0.1:{port} failed")),
        "{}",
        error.message
    );

    Ok(())
}

#[laravel::test]
async fn the_imap_reader_fails_when_the_server_cannot_be_reached(_app: Application) -> laravel::Result<()> {
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let error = ImapMailboxReader
        .fetch(&imap_connection(port, "secret").await?, None, 100, None, &[])
        .await
        .unwrap_err();

    assert!(error.message.contains("failed"), "{}", error.message);

    Ok(())
}

#[laravel::test]
async fn the_imap_reader_has_nothing_to_read_without_an_imap_host(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let smtp = connection(&team, MailerType::Smtp, support::mail::smtp_settings()).await?;

    let batch = ImapMailboxReader.fetch(&smtp, None, 100, None, &[]).await.unwrap();

    assert!(batch.messages.is_empty() && !batch.has_more);

    Ok(())
}
