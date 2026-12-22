//! The content at stake in a spoken question ([`About`]): its gist, a command
//! in full up to the card's bound, "a password" for a password, and
//! [`super::OFFER_MORE`] when there is more to hear.

use super::{OFFER_MORE, background_question, closing, end_sentence};
use crate::action::Action;
use crate::action::about::{About, Stake};
use crate::action::risk::{Risk, danger, risk_level};
use crate::memory::guard;

/// The typed content as read back before a submit: "I've typed: “…”.",
/// "I've typed the command: “…”.", "I've typed a password."; `None` for
/// anything else.
pub(super) fn typed_line(about: &About) -> Option<String> {
    let gist = about.gist()?;
    Some(match about.stake.as_ref()? {
        Stake::Text(_) => format!("I've typed: {}", quoted(&gist)),
        Stake::Command(_) => format!("I've typed the command: {}", quoted(&gist)),
        Stake::Password => "I've typed a password.".into(),
        Stake::Label(_) => return None,
    })
}

/// A `type` step's text as said after "Next I'll …": "type “…”", "type the
/// command “…”", "type a password".
pub(super) fn typing_words(about: &About) -> String {
    match (about.stake.as_ref(), about.gist()) {
        (Some(Stake::Password), _) => "type a password".into(),
        (Some(Stake::Command(_)), Some(g)) => {
            format!("type the command \u{201c}{}\u{201d}", trim_stop(&g))
        }
        (_, Some(g)) => format!("type \u{201c}{}\u{201d}", trim_stop(&g)),
        _ => "type some text".into(),
    }
}

/// [`OFFER_MORE`] when the question said only the gist.
pub(super) fn offer(about: &About) -> Option<String> {
    about.has_more().then(|| OFFER_MORE.to_string())
}

/// See [`super::background_review_question`]; `offer`: [`OFFER_MORE`] when
/// there is more to hear (not after "what is it" said it all).
pub(super) fn background(
    action: &Action,
    previous: Option<&Action>,
    about: &About,
    offer_more: bool,
) -> String {
    let risk = risk_level(action, previous);
    let high = (risk == Risk::High)
        .then(|| danger(action, previous))
        .flatten();
    let close = if risk == Risk::High {
        closing(action, previous, high, risk)
    } else if matches!(about.stake, Some(Stake::Command(_))) {
        "Should I run it?".into()
    } else {
        "Should I go ahead?".into()
    };
    let content = about
        .gist()
        .filter(|_| about.is_typed())
        .map(|g| quoted(&g));
    let mut parts: Vec<String> = Vec::new();
    // The step's own `say` rarely says where: "From your background task on
    // ubuntu.com:" before it.
    let lead = about
        .place
        .as_ref()
        .map(|p| format!("From your background task {}:", p.words()));
    if let Some(say) = action
        .say
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let say = guard::redact(say);
        let said_already = about
            .gist()
            .filter(|_| content.is_some())
            .is_none_or(|g| say.contains(trim_stop(&g)));
        parts.extend(lead);
        if said_already && say.ends_with('?') {
            parts.push(say);
            return parts.join(" ");
        }
        parts.push(end_sentence(&say));
        if let Some(c) = content.filter(|_| !said_already) {
            parts.push(format!("It says: {c}"));
        }
    } else if about.what.trim().is_empty() {
        return background_question(action);
    } else {
        let what = lower_first(&about.title());
        parts.push(match content {
            Some(c) => format!("Your background task wants to {what}: {c}"),
            None => format!("Your background task wants to {what}."),
        });
    }
    if offer_more {
        parts.extend(offer(about));
    }
    parts.push(close);
    parts.join(" ")
}

/// `text` in quotes as the end of a sentence: “Sunday.” or “Sunday”.
fn quoted(text: &str) -> String {
    if text.ends_with(['.', '!', '?']) {
        format!("\u{201c}{text}\u{201d}")
    } else {
        format!("\u{201c}{text}\u{201d}.")
    }
}

fn trim_stop(s: &str) -> &str {
    s.trim_end_matches('.')
}

/// "Press Enter …" → "press Enter …"; "OK" and "AnyDesk" stay as they are.
fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => {
            a.to_lowercase().chain(s.chars().skip(1)).collect()
        }
        _ => s.to_string(),
    }
}
