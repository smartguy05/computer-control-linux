//! What is asked aloud before a step runs (SPEC §4.1, §7). Pure text builders:
//! the voice confirmer (cc-assistant) speaks them.
//!
//! Every question prefers the step's own `say`, is specific enough to act on,
//! ends with a question mark, never reads out coordinates, and never reads out a
//! secret value found by [`crate::memory::guard::secret_value`] (it says "a
//! payment card number" instead, see [`crate::memory::guard::redact`]).

use crate::action::about::fetched;
use crate::action::risk::{DOWNLOAD_REASON, Danger, KEEP_REASON, Risk, SAVE_REASON, danger};
use crate::action::{Action, ActionKind};
use crate::memory::guard;

#[cfg(test)]
mod about_tests;
mod content;
mod describe;
#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod tests;

use describe::describe;
pub(crate) use describe::{chord_words, is_submit_after_typing};

/// Said when an answer was not understood, before asking again.
pub const NOT_CAUGHT: &str = "Sorry, I didn't catch that. Please say yes or no.";

/// Said when a step is skipped because the answer was no, unclear or missing.
pub const WONT_DO: &str = "Okay, I won't do that.";

/// Roughly how much typed text is read back before "…and N more words".
pub const READ_BACK_CHARS: usize = 200;

/// The question for a step under `confirm = "every"`. `previous` is the step
/// before it: for a submit after a `type`, the typed text is read back.
pub fn confirm_question(action: &Action, previous: Option<&Action>, risk: Risk) -> String {
    ask(action, previous, None, risk)
}

/// The question for a step held for review (`confirm = "risky"`), with the
/// reason it was held.
pub fn review_question(
    action: &Action,
    previous: Option<&Action>,
    reason: &str,
    risk: Risk,
) -> String {
    ask(action, previous, Some(reason), risk)
}

/// The question for a background task's step that waits for approval. Its
/// wording is the one cc-assistant has always used.
pub fn background_question(action: &Action) -> String {
    if let Some(q) = &action.say {
        return guard::redact(q);
    }
    match action.message.as_deref().map(str::trim) {
        Some(m) if !m.is_empty() => {
            let m = guard::redact(m.trim_end_matches('.'));
            format!("Your background task is ready to go on: {m}. Should I go ahead?")
        }
        _ => "Your background task needs your OK for its next step. Should I go ahead?".into(),
    }
}

/// Offered after a spoken question whose content was only its gist
/// ([`About::has_more`](crate::action::about::About::has_more)); "what is it"
/// is an Explain answer, which says [`About::full`](crate::action::about::About::full).
pub const OFFER_MORE: &str = "To hear all of it, say: what is it.";

/// Offered after "what is it" explained a command in plain words: only this
/// reads the command itself ([`is_read_command`]).
pub const OFFER_COMMAND: &str = "To hear the command itself, say: read the command.";

/// "Read the command", "what's the command", "say the command": he asks for
/// the command itself, which is otherwise never read out.
pub fn is_read_command(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let asks = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "read" | "say" | "tell" | "spell" | "what" | "what's" | "whats" | "which" | "hear"
        )
    });
    words.len() <= 8 && asks && words.iter().any(|w| w == "command" || w == "commands")
}

/// The question for a background task's step that waits for approval, short
/// and plain: what will happen and where (a command in plain words with every
/// warning its whole command earns, never read out), the typed text's gist
/// ("a password" for a password), and [`OFFER_MORE`] when there is more to
/// hear. The step's own `say` is never spoken (it is on the card's step).
pub fn background_review_question(
    action: &Action,
    previous: Option<&Action>,
    about: &crate::action::about::About,
) -> String {
    content::background(action, previous, about, true)
}

/// [`background_review_question`] asked again after "what is it" said the
/// whole content: without [`OFFER_MORE`].
pub fn background_review_reask(
    action: &Action,
    previous: Option<&Action>,
    about: &crate::action::about::About,
) -> String {
    content::background(action, previous, about, false)
}

/// The question for showing a hidden app: "Signal is hidden. Should I show it
/// until we're done?"
pub fn reveal_question(app: &str) -> String {
    format!("{app} is hidden. Should I show it until we're done?")
}

/// The one extra question at High risk after a bare yes: "To be sure: should I
/// buy it? Say 'yes, buy it'.", with the verb from [`step_verb`].
pub fn explicit_question(action: &Action, previous: Option<&Action>) -> String {
    let verb = step_verb(action, previous);
    format!("To be sure: should I {verb} it? Say 'yes, {verb} it'.")
}

/// The action word for a step, as said in [`explicit_question`]: "buy", "pay",
/// "send", "delete", "install", "allow", or "continue" when the wording names
/// none of them (only Normal steps: a High step always has a danger). It is
/// always one of [`super::approve::step_verbs`], so
/// [`super::approve::interpret_for`] accepts "yes, buy it" at High risk.
pub fn step_verb(action: &Action, previous: Option<&Action>) -> &'static str {
    danger(action, previous).map_or("continue", Danger::verb)
}

/// Typed text as it is read back: whitespace collapsed, up to about 200
/// characters in whole words, then "…and N more words". A secret value is not
/// read out at all.
pub fn read_back(text: &str) -> String {
    let safe = guard::redact(text);
    let words: Vec<&str> = safe.split_whitespace().collect();
    let mut head = String::new();
    let mut said = 0;
    for w in &words {
        let len = head.chars().count() + usize::from(!head.is_empty()) + w.chars().count();
        if len > READ_BACK_CHARS {
            break;
        }
        if !head.is_empty() {
            head.push(' ');
        }
        head.push_str(w);
        said += 1;
    }
    if said == 0 && !words.is_empty() {
        // One very long word: say its start.
        head = words[0].chars().take(READ_BACK_CHARS).collect();
        said = 1;
    }
    match words.len() - said {
        0 => head,
        1 => format!("{head}…and 1 more word"),
        n => format!("{head}…and {n} more words"),
    }
}

/// Builds every step question: the step's `say` (made a question if it is not
/// one) or a description, the reason it was held, the typed text read back for
/// a submit, and for High risk a warning and "Should I buy it?".
fn ask(action: &Action, previous: Option<&Action>, reason: Option<&str>, risk: Risk) -> String {
    // A download he did not ask for: one plain question, never the model's.
    let ours = [DOWNLOAD_REASON, SAVE_REASON, KEEP_REASON];
    if risk == Risk::Normal
        && (reason.is_some_and(|r| ours.contains(&r)) || action.action == ActionKind::Tool)
        && let Some(q) = fetched::question(action, previous)
    {
        return q;
    }
    if let Some(q) = lets_in_question(action, previous) {
        return q;
    }
    let about = crate::action::about::about(action, previous, None);
    let typed = is_submit_after_typing(action, previous)
        .then(|| content::typed_line(&about))
        .flatten();
    let mut parts: Vec<String> = Vec::new();
    if let Some(t) = &typed {
        parts.push(t.clone());
    }
    let more = content::offer(&about);
    let high = (risk == Risk::High)
        .then(|| danger(action, previous))
        .flatten();
    if let Some(say) = action
        .say
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let say = guard::redact(say);
        if say.ends_with('?') && parts.is_empty() {
            return say;
        }
        parts.extend(more);
        parts.push(say.clone());
        if !say.ends_with('?') {
            parts.push(closing(action, previous, high, risk));
        }
        return parts.join(" ");
    }
    let what = if action.action == ActionKind::Type {
        content::typing_words(&about)
    } else {
        describe(action)
    };
    if typed.is_none() || action.message.is_some() {
        parts.push(format!("Next I'll {what}."));
    }
    let reason = reason
        .map(|r| guard::redact(r.trim()))
        .filter(|r| !r.is_empty() && !same_words(r, action.message.as_deref().unwrap_or("")));
    if let Some(r) = reason {
        parts.push(end_sentence(&r));
    }
    if let Some(d) = high
        && !parts.iter().any(|p| p.contains(d.warning()))
    {
        parts.push(d.warning().to_string());
    }
    parts.extend(more);
    parts.push(closing(action, previous, high, risk));
    parts.join(" ")
}

/// The question for a high-risk step that gets a tool for remote access, or
/// opens a program's own link: never in the model's words (SPEC §5.4).
fn lets_in_question(action: &Action, previous: Option<&Action>) -> Option<String> {
    let d = danger(action, previous)?;
    let what = fetched::words(action, previous, "this file")?;
    let what = match action.action {
        ActionKind::Tool => what,
        // The button by its name, but never an address read aloud.
        _ if d == Danger::RemoteAccess => Some(describe(action))
            .filter(|w| !w.contains(['/', '\\']))
            .unwrap_or(what),
        _ => return None,
    };
    Some(format!(
        "Next I'll {what}. {} Should I {} it?",
        d.warning(),
        d.verb()
    ))
}

/// The yes/no question that ends a built question.
fn closing(action: &Action, previous: Option<&Action>, high: Option<Danger>, risk: Risk) -> String {
    if let Some(d) = high {
        return format!("Should I {} it?", d.verb());
    }
    if risk == Risk::High {
        return "This may be hard to undo. Should I go ahead?".into();
    }
    let command = matches!(
        crate::action::about::about(action, previous, None).stake,
        Some(crate::action::about::Stake::Command(_))
    );
    match action.action {
        ActionKind::Type => "Should I type it?".into(),
        _ if command => "Should I run it?".into(),
        _ if is_submit_after_typing(action, previous) => "Should I send it?".into(),
        _ => "Should I go ahead?".into(),
    }
}

fn end_sentence(s: &str) -> String {
    if s.ends_with(['.', '!', '?']) {
        s.to_string()
    } else {
        format!("{s}.")
    }
}

/// Whether two lines say the same words (the reason is often the message).
fn same_words(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    norm(a) == norm(b)
}
