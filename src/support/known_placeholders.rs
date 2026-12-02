//! Rejects `{{ tag }}` placeholders that match none of the team's merge fields, so a typo is never
//! sent as literal braces. Shared by template and campaign step saves.
use laravel::validation::{Field, Message, RuleError, ValidationRule};

use crate::support::merge_fields::MergeField;

pub struct KnownPlaceholders {
    known: Vec<String>,
    html: bool,
}

impl KnownPlaceholders {
    /// `allow_signature` accepts `{{signature}}`, and `html` decodes entities in tag names the way an
    /// HTML body stores them (`{{R&amp;D}}` is saved as `{{R&amp;amp;D}}`).
    pub fn new(fields: &[MergeField], allow_signature: bool, html: bool) -> Self {
        let mut known: Vec<String> = fields.iter().map(|field| field.name.to_ascii_lowercase()).collect();

        if allow_signature {
            known.push("signature".to_owned());
        }

        Self { known, html }
    }

    /// The distinct tag names in `value` that are not known, in order of appearance.
    pub fn unknown(&self, value: &str) -> Vec<String> {
        let mut unknown: Vec<String> = Vec::new();

        for name in tags(value) {
            let decoded = if self.html {
                decode_entities(name)
            } else {
                name.to_owned()
            };

            if !self.known.contains(&decoded.to_ascii_lowercase()) && !unknown.iter().any(|seen| seen == name) {
                unknown.push(name.to_owned());
            }
        }

        unknown
    }
}

impl ValidationRule for KnownPlaceholders {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        let unknown = self.unknown(value);

        if unknown.is_empty() {
            return Ok(());
        }

        let tags = unknown
            .iter()
            .map(|name| format!("{{{{{name}}}}}"))
            .collect::<Vec<_>>()
            .join(", ");

        Err(field
            .reject(Message::new("Unknown placeholders: :tags. Use the available contact fields.").with("tags", tags)))
    }
}

/// The trimmed text of every `{{ ... }}`, as PHP's `/\{\{\s*(.*?)\s*\}\}/s` matches them: any content up to
/// the first closing braces counts, not just well-formed names.
fn tags(value: &str) -> Vec<&str> {
    let mut tags = Vec::new();
    let mut rest = value;

    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];

        let Some(end) = after.find("}}") else {
            break;
        };

        tags.push(after[..end].trim());
        rest = &after[end + 2..];
    }

    tags
}

/// `html_entity_decode` for the entities an editor produces: the five HTML specials, `&nbsp;` and
/// numeric references.
fn decode_entities(value: &str) -> String {
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;

    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];

        let replacement = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let character = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => name.strip_prefix('#').and_then(|number| {
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };

                    char::from_u32(code)
                }),
            };

            character.map(|character| (character, end))
        });

        match replacement {
            Some((character, end)) => {
                decoded.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }

    decoded.push_str(rest);

    decoded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(names: &[&str]) -> Vec<MergeField> {
        names
            .iter()
            .map(|name| MergeField {
                name: (*name).to_owned(),
                label: (*name).to_owned(),
            })
            .collect()
    }

    #[test]
    fn it_finds_unknown_tags_once_each() {
        let rule = KnownPlaceholders::new(&fields(&["name", "Job Title"]), false, false);

        assert_eq!(
            rule.unknown("{{ NAME }} {{typo}} {{typo}} {{Job Title}} {{name!}}"),
            vec!["typo", "name!"]
        );
    }

    #[test]
    fn it_allows_the_signature_only_when_asked() {
        assert!(
            KnownPlaceholders::new(&[], true, true)
                .unknown("{{ Signature }}")
                .is_empty()
        );
        assert_eq!(
            KnownPlaceholders::new(&[], false, false).unknown("{{signature}}"),
            vec!["signature"]
        );
    }

    #[test]
    fn it_decodes_html_entities_in_a_body() {
        let rule = KnownPlaceholders::new(&fields(&["R&D", "Price <USD>", "a>b"]), false, true);

        assert!(
            rule.unknown("{{R&amp;D}} {{Price &lt;USD&gt;}} {{A&gt;B}} {{r&#38;d}}")
                .is_empty()
        );
        assert_eq!(rule.unknown("{{S&amp;D}}"), vec!["S&amp;D"]);
    }
}
