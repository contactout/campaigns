//! The user agent stored against a tracking event.
//!
//! The `email_opens` and `link_clicks` columns are `varchar(255)`, and mail clients routinely send
//! user agents longer than that.

/// The most characters the tracking columns accept.
pub const MAX_LENGTH: usize = 255;

/// Appended to a user agent that had to be cut short.
const TRUNCATION_MARKER: &str = "...";

/// Trim the user agent and cut it to the length the column accepts.
///
/// The marker counts inside the limit, as in PHP's `Str::limit`, which cuts by display width and
/// then appends the marker.
pub fn normalize(user_agent: Option<&str>) -> Option<String> {
    let user_agent = php_trim(user_agent.unwrap_or_default());

    if user_agent.is_empty() {
        return None;
    }

    let limit = MAX_LENGTH - TRUNCATION_MARKER.len();

    if width(user_agent) <= limit {
        return Some(user_agent.to_owned());
    }

    let mut kept = String::new();
    let mut used = 0;

    for character in user_agent.chars() {
        let next = used + character_width(character);

        if next > limit {
            break;
        }

        used = next;
        kept.push(character);
    }

    Some(format!("{}{TRUNCATION_MARKER}", kept.trim_end_matches(PHP_WHITESPACE)))
}

const PHP_WHITESPACE: [char; 6] = [' ', '\t', '\n', '\r', '\0', '\x0B'];

fn php_trim(text: &str) -> &str {
    text.trim_matches(PHP_WHITESPACE)
}

/// PHP's `mb_strwidth`: East Asian wide and fullwidth characters take two columns.
fn width(text: &str) -> usize {
    text.chars().map(character_width).sum()
}

fn character_width(character: char) -> usize {
    match u32::from(character) {
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_user_agents_are_dropped() {
        assert_eq!(normalize(None), None);
        assert_eq!(normalize(Some("  \t\n ")), None);
    }

    #[test]
    fn short_user_agents_are_trimmed_only() {
        assert_eq!(normalize(Some("  MailClient/1.0 ")).as_deref(), Some("MailClient/1.0"));
    }

    #[test]
    fn long_user_agents_fit_the_column_with_the_marker() {
        let normalized = normalize(Some(&"a".repeat(600))).unwrap();

        assert_eq!(normalized.len(), MAX_LENGTH);
        assert!(normalized.ends_with("..."));
        assert_eq!(normalize(Some(&"a".repeat(255))).unwrap().len(), MAX_LENGTH);
    }

    #[test]
    fn the_cut_counts_wide_characters_twice_and_trims_trailing_space() {
        let wide = "漢".repeat(200);
        let normalized = normalize(Some(&wide)).unwrap();

        assert_eq!(normalized.chars().count(), 126 + 3);

        let spaced = format!("{} tail", "a".repeat(251));

        assert_eq!(normalize(Some(&spaced)).unwrap(), format!("{}...", "a".repeat(251)));
    }
}
