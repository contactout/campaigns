use std::str::FromStr;
use std::sync::LazyLock;

use ego_tree::NodeRef;
use lettre::Address;
use lettre::Message;
use lettre::message::header::{HeaderName, HeaderValue};
use lettre::message::{Mailbox, MultiPart, SinglePart};
use regex::Regex;
use scraper::{Html, Node};

use super::{EmailThread, MailError};
use crate::models::MailerConnection;

/// A campaign email ready for a sender: the MIME message plus the parts providers take separately.
#[derive(Clone, Debug)]
pub struct CampaignMessage {
    pub message: Message,
    /// The `Message-ID` header, with angle brackets.
    pub message_id: String,
    pub text: String,
    pub html: String,
    pub to_email: String,
    pub to_name: Option<String>,
}

impl CampaignMessage {
    /// The message as it goes over the wire.
    pub fn formatted(&self) -> Vec<u8> {
        self.message.formatted()
    }
}

/// Build the same HTML and plain-text alternatives for every campaign sender.
pub fn build_message(
    connection: &MailerConnection,
    to: &str,
    subject: &str,
    html: &str,
    headers: &[(String, String)],
    thread: Option<&EmailThread>,
    to_name: Option<&str>,
) -> Result<CampaignMessage, MailError> {
    let from_email = connection
        .setting("from_email")
        .or_else(|| connection.setting("email"))
        .unwrap_or_default();
    let from_name = connection
        .setting("from_name")
        .or_else(|| connection.setting("name"))
        .unwrap_or_default();

    let from = mailbox(&from_name, &from_email)?;
    let recipient = mailbox(to_name.unwrap_or_default(), to)?;
    let text = plain_text(html);
    let message_id = message_id_for(&from_email);

    let mut builder = Message::builder()
        .from(from)
        .to(recipient)
        .subject(subject)
        .message_id(Some(message_id.clone()));

    if let Some(thread_message_id) = thread.and_then(|thread| thread.message_id.as_deref())
        && !thread_message_id.is_empty()
    {
        let reference = format!("<{}>", thread_message_id.trim_matches(['<', '>']));

        builder = builder.in_reply_to(reference.clone()).references(reference);
    }

    let mut message = builder
        .multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::plain(text.clone()))
                .singlepart(SinglePart::html(html.to_owned())),
        )
        .map_err(|error| MailError::runtime(error.to_string()))?;

    for (name, value) in headers {
        let name = HeaderName::new_from_ascii(name.clone())
            .map_err(|error| MailError::runtime(format!("Invalid header name \"{name}\": {error}")))?;

        message.headers_mut().insert_raw(HeaderValue::new(name, value.clone()));
    }

    Ok(CampaignMessage {
        message,
        message_id,
        text,
        html: html.to_owned(),
        to_email: to.to_owned(),
        to_name: to_name.filter(|name| !name.is_empty()).map(str::to_owned),
    })
}

fn mailbox(name: &str, email: &str) -> Result<Mailbox, MailError> {
    let address = Address::from_str(email).map_err(|error| {
        MailError::runtime(format!(
            "Email \"{email}\" does not comply with addr-spec of RFC 2822: {error}"
        ))
    })?;

    Ok(Mailbox::new((!name.is_empty()).then(|| name.to_owned()), address))
}

/// A fresh `Message-ID` for a message sent from `from_email`: 32 hex characters at the sender's
/// domain, in angle brackets.
pub fn message_id_for(from_email: &str) -> String {
    let mut bytes = [0_u8; 16];

    getrandom::fill(&mut bytes).expect("the system random source is available");

    let local: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let domain = from_email.rsplit_once('@').map_or("localhost", |(_, domain)| domain);

    format!("<{local}@{domain}>")
}

static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("valid whitespace pattern"));
static TRAILING_BLANKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\t ]+\n").expect("valid pattern"));
static BLANK_LINES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").expect("valid pattern"));

/// The plain-text alternative of an HTML body. Anchor destinations (including unsubscribe) are
/// kept, image sources are not.
pub fn plain_text(html: &str) -> String {
    let document = Html::parse_document(if html.is_empty() { "<body></body>" } else { html });
    let text = node_text(document.tree.root());
    let text = TRAILING_BLANKS.replace_all(&text, "\n");
    let text = BLANK_LINES.replace_all(&text, "\n\n");

    php_trim(&text).to_owned()
}

fn node_text(node: NodeRef<'_, Node>) -> String {
    match node.value() {
        Node::Text(text) => WHITESPACE.replace_all(text, " ").into_owned(),
        Node::Element(element) => {
            let tag = element.name().to_ascii_lowercase();

            if matches!(tag.as_str(), "head" | "script" | "style" | "img") {
                return String::new();
            }

            if tag == "br" {
                return "\n".to_owned();
            }

            let mut text = children_text(node);

            if tag == "a" {
                let href = php_trim(element.attr("href").unwrap_or_default());

                if !href.is_empty() && php_trim(&text) != href {
                    text.push_str(&format!(" <{href}>"));
                }
            }

            if matches!(
                tag.as_str(),
                "p" | "div"
                    | "li"
                    | "tr"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "blockquote"
                    | "ul"
                    | "ol"
                    | "table"
            ) {
                return format!("\n{}\n", php_trim(&text));
            }

            if matches!(tag.as_str(), "td" | "th") {
                text.push(' ');
            }

            text
        }
        Node::Document | Node::Fragment => children_text(node),
        _ => String::new(),
    }
}

fn children_text(node: NodeRef<'_, Node>) -> String {
    node.children().map(node_text).collect()
}

/// PHP's `trim`, which strips these characters and no other whitespace.
fn php_trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_handles_fragments_and_leaves_out_non_body_content() {
        let html = concat!(
            "<html><head><title>Not body</title><style>.hidden { color: red }</style></head><body>",
            "<div>First</div><div>Second</div><ul><li>One</li><li>Two</li></ul>",
            "<a href=\"https://example.com/\">https://example.com/</a><script>ignore()</script>",
            "<img src=\"https://example.com/pixel\" alt=\"\"></body></html>",
        );

        assert_eq!(plain_text(html), "First\n\nSecond\n\nOne\n\nTwo\nhttps://example.com/");
    }

    #[test]
    fn plain_text_keeps_link_destinations_and_decodes_entities() {
        let text = plain_text(
            "<p>Hello Zoë &amp; Ada<br>Welcome!</p><p><a href=\"https://example.com/?a=1&amp;b=2\">Our site</a></p>",
        );

        assert!(text.contains("Hello Zoë & Ada\nWelcome!"), "{text}");
        assert!(text.contains("Our site <https://example.com/?a=1&b=2>"), "{text}");
    }

    #[test]
    fn an_empty_body_has_an_empty_text() {
        assert_eq!(plain_text(""), "");
    }

    #[test]
    fn message_ids_use_the_sender_domain() {
        let id = message_id_for("ada@example.com");

        assert!(id.starts_with('<') && id.ends_with("@example.com>"), "{id}");
        assert_eq!(id.len(), 1 + 32 + "@example.com>".len());
        assert_ne!(id, message_id_for("ada@example.com"));
    }
}
