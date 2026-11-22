//! Text shaping for diagnostics shown in the UI.

use std::borrow::Cow;

/// At most `max_chars` characters, with an ellipsis when anything was cut.
pub fn truncate(text: &str, max_chars: usize) -> Cow<'_, str> {
    match text.char_indices().nth(max_chars) {
        None => Cow::Borrowed(text),
        Some((cut, _)) => Cow::Owned(format!("{}…", &text[..cut])),
    }
}

/// Error chains read as sentences once their first letter is a capital.
pub fn sentence_case(text: &str) -> Cow<'_, str> {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) if first.is_lowercase() => {
            Cow::Owned(first.to_uppercase().chain(characters).collect())
        }
        _ => Cow::Borrowed(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_borrowed_unchanged() {
        assert!(matches!(truncate("short", 10), Cow::Borrowed("short")));
    }

    #[test]
    fn truncation_counts_characters_not_bytes() {
        let text = "é".repeat(10);
        assert_eq!(truncate(&text, 4), "éééé…");
    }

    #[test]
    fn only_a_lowercase_start_is_rewritten() {
        assert_eq!(sentence_case("no payload"), "No payload");
        assert!(matches!(sentence_case("Already"), Cow::Borrowed("Already")));
        assert_eq!(sentence_case(""), "");
    }
}
