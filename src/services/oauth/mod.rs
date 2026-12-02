//! OAuth clients for the Gmail and Outlook mailer connections.

pub mod google;
pub mod microsoft;
mod token;

use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

pub use token::OAuthTokenManager;

/// What a successful authorization code exchange yields: the tokens plus who they belong to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchange {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// When the access token expires, as an ISO 8601 timestamp.
    pub expires_at: String,
    pub scope: Option<String>,
    pub email: String,
    pub name: Option<String>,
    pub provider_user_id: String,
}

/// A refreshed access token. The provider may not rotate the refresh token, so the old one is kept
/// when it sends none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refreshed {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: String,
    pub scope: Option<String>,
}

/// The access token's expiry for a token endpoint's `expires_in`, which defaults to an hour.
pub(crate) fn expires_at(expires_in: Option<&Value>) -> String {
    let seconds = match expires_in {
        Some(Value::Number(number)) => number.as_f64().map(|seconds| seconds as i64),
        Some(Value::String(text)) => text.trim().parse::<f64>().ok().map(|seconds| seconds as i64),
        _ => None,
    }
    .unwrap_or(3600);

    let expiry = laravel::now()
        .timestamp()
        .checked_add(seconds.seconds())
        .unwrap_or_else(|_| laravel::now().timestamp());

    iso8601(expiry)
}

/// A timestamp the way PHP's `toIso8601String` writes it.
pub(crate) fn iso8601(timestamp: Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

/// A JSON field as text, for fields the provider sends as a string or a number. Null and missing
/// fields are `None`.
pub(crate) fn string_field(payload: &Value, key: &str) -> Option<String> {
    match payload.get(key)? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// A JSON field as text, unless it is missing or empty the way PHP's `empty()` counts it.
pub(crate) fn filled_field(payload: &Value, key: &str) -> Option<String> {
    string_field(payload, key).filter(|text| !text.is_empty() && text != "0")
}

/// Whether a configured value is present and not blank.
pub(crate) fn filled(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|value| !value.trim().is_empty())
}

/// A query string the way PHP's `http_build_query` writes one.
pub(crate) fn query_string(pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", url_encode(name), url_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn url_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => encoded.push(byte as char),
            b' ' => encoded.push('+'),
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }

    encoded
}
