//! The answer to "why?" / "what will happen?" during a spoken approval: a fixed
//! line built from the step itself. Read-only: it only says what the step will
//! do and why it was held; it never acts and never reads out a secret or
//! coordinates.
//!
//! Todo (SPEC §4.1 step 4): one short read-only model call ("what's on the
//! screen?"). It must fail closed: a timeout or error falls back to this line.

use cc_core::Action;

/// "This step will click the Buy now button. It was held because it pays money.
/// I haven't done it yet." Built from the step's `message` (or `say`), the
/// reason it was held, and the typed text for a submit; secret values redacted.
pub fn explanation(action: &Action, previous: Option<&Action>, reason: Option<&str>) -> String {
    let _ = (action, previous, reason);
    todo!("approve::explanation")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn it_says_what_the_step_does_and_why_it_was_held() {
        let a = step(r#"{"action":"click","x":0.42,"y":0.77,"message":"Click Buy now"}"#);
        let line = explanation(&a, None, Some("it buys something"));
        assert!(line.to_lowercase().contains("buy now"), "{line}");
        assert!(line.contains("it buys something"), "{line}");
        assert!(
            !line.contains("0.42") && !line.contains("0.77"),
            "no coordinates: {line}"
        );
        assert!(
            !line.trim_end().ends_with('?'),
            "the question follows it: {line}"
        );
    }

    #[test]
    fn a_step_without_words_still_gets_a_line() {
        let a = step(r#"{"action":"click","x":0.5,"y":0.5}"#);
        assert!(!explanation(&a, None, None).trim().is_empty());
    }

    #[test]
    fn typed_text_is_read_back_for_a_submit_and_secrets_are_never_read() {
        let typed = step(r#"{"action":"type","text":"See you on Sunday"}"#);
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let line = explanation(&enter, Some(&typed), None);
        assert!(line.contains("See you on Sunday"), "{line}");

        let a =
            step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Pay with 4111 1111 1111 1111"}"#);
        let line = explanation(&a, None, None);
        assert!(!line.contains("4111"), "{line}");
    }
}
