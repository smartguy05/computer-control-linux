//! Extract a JSON action from free-form model text.
//!
//! Models sometimes wrap JSON in markdown fences or add a sentence before it.
//! We take the first balanced top-level `{…}` object, respecting strings.

use crate::action::Action;
use crate::error::{CoreError, Result};
use crate::memory::guard;

/// Find the first balanced JSON object in `text`.
pub fn extract_json_object(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut start = None;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_string {
            match (escaped, b) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' if start.is_some() => in_string = true,
            b'{' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b'}' if start.is_some() => {
                depth -= 1;
                if depth == 0 {
                    return start.map(|s| &text[s..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parse and validate one action from model output.
///
/// A reply with no JSON at all is treated as a plain-text answer (`done`), because
/// some models ignore the format for conversational questions.
pub fn parse_action(text: &str) -> Result<Action> {
    let trimmed = text.trim();
    let Some(json) = extract_json_object(trimmed) else {
        if trimmed.is_empty() {
            return Err(CoreError::Parse("empty reply".into()));
        }
        return Ok(Action::done(trimmed));
    };
    // The error is logged, fed back to the model and may be shown, so any
    // secret value in the reply (or quoted by serde) is redacted first.
    let action: Action = serde_json::from_str(json)
        .map_err(|e| CoreError::Parse(guard::redact(&format!("{e} in {json}"))))?;
    action.validated().map_err(|e| match e {
        CoreError::InvalidAction(why) => CoreError::InvalidAction(guard::redact(&why)),
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::ActionKind;

    #[test]
    fn extracts_from_fenced_block() {
        let t = "Sure!\n```json\n{\"action\":\"done\",\"message\":\"hi {there}\"}\n```";
        assert_eq!(
            extract_json_object(t),
            Some("{\"action\":\"done\",\"message\":\"hi {there}\"}")
        );
    }

    #[test]
    fn handles_escaped_quotes_and_nesting() {
        let t = r#"{"action":"tool","name":"chart","args":{"title":"a \"b\" }"}} trailing"#;
        let a = parse_action(t).unwrap();
        assert_eq!(a.action, ActionKind::Tool);
        assert_eq!(a.args.unwrap()["title"], "a \"b\" }");
    }

    #[test]
    fn plain_text_becomes_done() {
        let a = parse_action("The capital is Paris.").unwrap();
        assert_eq!(a.action, ActionKind::Done);
        assert_eq!(a.message.as_deref(), Some("The capital is Paris."));
    }

    #[test]
    fn a_review_step_keeps_its_question() {
        let a = parse_action(
            r#"{"action":"click","x":0.9,"y":0.9,"review":true,"message":"Click Send","say":"Should I send the email to Sarah?"}"#,
        )
        .unwrap();
        assert_eq!(a.review, Some(true));
        assert_eq!(a.say.as_deref(), Some("Should I send the email to Sarah?"));
    }

    #[test]
    fn a_rejected_reply_never_holds_a_card_number() {
        for reply in [
            r#"{"action":"type","text":"4111 1111 1111 1111","pixels":"x"}"#,
            r#"{"action":"type","text":4111111111111111}"#,
            r#"{"action":"key","text":"4111 1111 1111 1111"}"#,
        ] {
            let e = parse_action(reply).unwrap_err().to_string();
            assert!(!e.contains("4111"), "{e}");
        }
    }

    #[test]
    fn empty_is_error() {
        assert!(parse_action("   ").is_err());
    }

    #[test]
    fn rejects_out_of_range_click() {
        assert!(parse_action(r#"{"action":"click","x":1.5,"y":0.2}"#).is_err());
    }
}
