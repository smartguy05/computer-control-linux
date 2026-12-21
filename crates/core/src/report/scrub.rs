//! Redaction for problem reports: file paths and web addresses cut down
//! (`paths.rs`), `memory::guard::redact` (keys, card numbers, ID numbers) plus
//! keys hidden inside URLs and `name=value` pairs, the names of hidden apps,
//! and lengths cut to fit.

use crate::memory::guard::{self, Secret};

/// What a hidden app's name becomes.
pub(super) const HIDDEN: &str = "[a hidden app]";

/// Characters that can glue a key to other text (`?t=sk-…`, `token:"ghp_…"`).
const GLUE: &[char] = &[
    '/', '?', '&', '=', ':', ',', ';', '"', '\'', '(', ')', '<', '>', '[', ']', '{', '}', '`', '|',
];

/// `text` free of paths, secrets and the names in `hidden`.
pub(super) fn clean(text: &str, hidden: &[String]) -> String {
    let text = super::paths::without_paths(text);
    let text = guard::redact(&text);
    let text = keys_inside_words(&text);
    let mut text = guard::redact(&text);
    for name in hidden.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        text = replace_ignoring_case(&text, name, HIDDEN);
    }
    text
}

/// Whether `line` mentions one of the `hidden` apps (it is then left out whole:
/// the rest of it may be that app's window title or content).
pub(super) fn names_hidden(line: &str, hidden: &[String]) -> bool {
    let lower = line.to_lowercase();
    hidden
        .iter()
        .map(|n| n.trim().to_lowercase())
        .any(|n| !n.is_empty() && lower.contains(&n))
}

/// `text` cut to at most `max` characters at a word, with "…" when cut.
pub(super) fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let hard: String = text.chars().take(max.saturating_sub(1)).collect();
    let at_word = match hard.rfind(char::is_whitespace) {
        Some(i) if i > hard.len() / 2 => hard[..i].trim_end().to_string(),
        _ => hard,
    };
    format!("{at_word}…")
}

/// Keys glued to other text by URL or assignment punctuation, replaced.
fn keys_inside_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if guard::secret_value(token) == Some(Secret::Key) {
            out.push_str(Secret::Key.describe());
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for c in text.chars() {
        if c.is_whitespace() || GLUE.contains(&c) {
            flush(&mut token, &mut out);
            out.push(c);
        } else {
            token.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

fn replace_ignoring_case(text: &str, needle: &str, with: &str) -> String {
    let lower = text.to_lowercase();
    let needle = needle.to_lowercase();
    if lower.len() != text.len() || needle.is_empty() {
        // Lower-casing changed byte lengths (rare scripts): fall back to an
        // exact match so indices stay valid.
        return text.replace(&needle, with);
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (i, _) in lower.match_indices(&needle) {
        if i < copied {
            continue;
        }
        out.push_str(&text[copied..i]);
        out.push_str(with);
        copied = i + needle.len();
    }
    out.push_str(&text[copied..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_glued_into_urls_are_found() {
        let key = "sk-ant-api03-Zx9Qw8Er7Ty6Ui5Op4As3Df2Gh1Jk0Lz";
        let out = clean(&format!("open https://x.example/?t={key}&a=1"), &[]);
        assert!(!out.contains(key), "{out}");
        // The address keeps only its host (`paths.rs`).
        assert!(out.contains("https://x.example/…"), "{out}");
    }

    #[test]
    fn hidden_names_go_whatever_their_case() {
        let hidden = vec!["Signal".to_string()];
        assert_eq!(
            clean("open SIGNAL now", &hidden),
            format!("open {HIDDEN} now")
        );
        assert!(names_hidden("focused: signal - chat", &hidden));
        assert!(!names_hidden("focused: firefox", &hidden));
    }

    #[test]
    fn cutting_stops_at_a_word() {
        assert_eq!(cut("short", 10), "short");
        assert_eq!(cut("open the bank website now", 16), "open the bank…");
    }
}
