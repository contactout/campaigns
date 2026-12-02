//! PHP's HTML escaping, so rendered mail matches the PHP application byte for byte.

use std::borrow::Cow;

/// Laravel's `e()`: `htmlspecialchars` with `ENT_QUOTES | ENT_SUBSTITUTE` that encodes what it
/// has already encoded.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            other => escaped.push(other),
        }
    }

    escaped
}

/// `html_entity_decode` with `ENT_QUOTES | ENT_HTML5`.
pub fn decode(text: &str) -> Cow<'_, str> {
    html_escape::decode_html_entities(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_matches_php() {
        assert_eq!(
            escape(r#"Tom <Ops> & "Co" 'x' &amp;"#),
            "Tom &lt;Ops&gt; &amp; &quot;Co&quot; &#039;x&#039; &amp;amp;"
        );
    }

    #[test]
    fn decode_matches_php() {
        assert_eq!(
            decode("R&amp;D &lt;1&gt; &quot;x&quot; &#039;y&#039; &nope;"),
            "R&D <1> \"x\" 'y' &nope;"
        );
    }
}
