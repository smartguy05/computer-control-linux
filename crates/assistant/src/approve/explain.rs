//! The answer to "why?" / "what will happen?" during a spoken approval: a fixed
//! line built from the step itself. Read-only: it only says what the step will
//! do and why it was held; it never acts and never reads out a secret or
//! coordinates.
//!
//! Todo (SPEC §4.1 step 4): one short read-only model call ("what's on the
//! screen?"). It must fail closed: a timeout or error falls back to this line.

use cc_core::Action;
use cc_core::action::ActionKind;
use cc_core::action::about::{About, Stake, about};
use cc_core::memory::guard;

/// "This step will click the Buy now button. It was held because it pays money.
/// I haven't done it yet." Built from the step's `message` (or `say`), the
/// reason it was held, and the typed text for a submit; secret values redacted.
pub fn explanation(action: &Action, previous: Option<&Action>, reason: Option<&str>) -> String {
    explanation_about(action, previous, reason, &about(action, previous, None))
}

/// [`explanation`] with what the step is for already known (a background
/// step's [`About`], with the place that makes its Enter run a command).
pub fn explanation_about(
    action: &Action,
    previous: Option<&Action>,
    reason: Option<&str>,
    about: &About,
) -> String {
    // A command in plain words with its warnings, never its own wording or the
    // reason it was held (both may be the model's), and never the command.
    if let Some(plain) = about.plain() {
        let mut parts = vec![plain.detail];
        parts.extend(about.warnings().into_iter().map(String::from));
        parts.push("I haven't done it yet.".into());
        parts.push(cc_core::session::question::OFFER_COMMAND.into());
        return parts.join(" ");
    }
    let mut parts = vec![format!("This step will {}.", what(action, previous, about))];
    if let Some(r) = reason.map(str::trim).filter(|r| !r.is_empty()) {
        let r = guard::redact(r);
        parts.push(format!(
            "It was held because {}.",
            r.trim_end_matches(['.', '!', '?'])
        ));
    }
    parts.push("I haven't done it yet.".into());
    parts.join(" ")
}

/// What the step does, in words: its own description, the typed text for a
/// `type` or a submit after one (in full up to the card's bound,
/// `About::full`: the answer to "what is it"; "a password" for a password),
/// or its kind. Never coordinates or secrets.
fn what(action: &Action, previous: Option<&Action>, about: &About) -> String {
    let content = || match about.stake {
        Some(Stake::Password) => "a password".to_string(),
        _ => format!("\u{201c}{}\u{201d}", about.full().unwrap_or_default()),
    };
    let command = matches!(about.stake, Some(Stake::Command(_)));
    if action.action == ActionKind::Type {
        return match about.stake {
            Some(Stake::Password) => "type a password".into(),
            _ if command => format!("type the command {}", content()),
            _ => format!("type {}", content()),
        };
    }
    let described = [&action.message, &action.say]
        .into_iter()
        .flatten()
        .map(|t| t.trim())
        .find(|t| !t.is_empty())
        .map(|t| lower_first(guard::redact(t).trim_end_matches(['.', '!', '?'])));
    let submitted = previous.is_some_and(|p| {
        action.action == ActionKind::Key
            && p.action == ActionKind::Type
            && is_enter(action.text.as_deref().unwrap_or(""))
    });
    let sends = if command {
        format!("running the command {}", content())
    } else {
        format!("sending what I typed: {}", content())
    };
    match (described, submitted) {
        (Some(d), true) => format!("{d}, {sends}"),
        (None, true) => format!("press Enter, {sends}"),
        (Some(d), false) => d,
        (None, false) => match action.action {
            ActionKind::Click => "click on the screen".into(),
            ActionKind::Scroll => "scroll the page".into(),
            ActionKind::Key => "press a key".into(),
            _ => "do the next step".into(),
        },
    }
}

fn is_enter(chord: &str) -> bool {
    chord
        .to_lowercase()
        .split('+')
        .any(|k| matches!(k.trim(), "return" | "enter" | "kp_enter"))
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        // Keep "I" and acronyms ("OK") as they are.
        Some(f) if c.clone().next().is_some_and(char::is_lowercase) => {
            f.to_lowercase().chain(c).collect()
        }
        _ => s.to_string(),
    }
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

    fn typed(text: &str, message: &str) -> Action {
        Action {
            action: ActionKind::Type,
            text: Some(text.into()),
            message: Some(message.into()),
            ..Action::default()
        }
    }

    #[test]
    fn a_password_is_never_read_out() {
        let t = typed("s3cret-Pass", "Type the password");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        for line in [
            explanation(&enter, Some(&t), None),
            explanation(&t, None, None),
        ] {
            assert!(!line.contains("s3cret"), "{line}");
            assert!(line.contains("a password"), "{line}");
        }
    }

    #[test]
    fn what_is_it_says_the_content_up_to_the_cards_bound() {
        use cc_core::action::about::{CARD_CHARS, about};
        // Longer than the old 200-character read-back, within the card's bound.
        let text = format!("{} end", "lovely day ".repeat(20));
        assert!(text.chars().count() > 200 && text.chars().count() < CARD_CHARS);
        let t = typed(&text, "Type the reply");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let line = explanation(&enter, Some(&t), None);
        let full = about(&enter, Some(&t), None).full().unwrap();
        assert!(line.contains(&full), "{line}");
        assert!(line.contains("end"), "{line}");
    }

    #[test]
    fn a_command_is_explained_in_plain_words_and_read_only_on_request() {
        // B2: "what is it" read the command in full before.
        let t = typed("rm -rf ~/old", "Type the command");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let line = explanation(&enter, Some(&t), Some("Pressing Enter will submit it."));
        assert!(line.starts_with("It will delete old."), "{line}");
        assert!(line.contains("It deletes files."), "{line}");
        assert!(!line.contains("rm -rf"), "{line}");
        assert!(
            line.contains(cc_core::session::question::OFFER_COMMAND),
            "{line}"
        );
        // The model's wording never describes a command.
        let t = typed("frobnicate", "Type a harmless command");
        let line = explanation(&enter, Some(&t), None);
        assert!(!line.contains("harmless"), "{line}");
        assert!(line.contains("cannot describe simply"), "{line}");
    }
}
