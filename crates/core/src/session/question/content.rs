//! The content at stake in a spoken question ([`About`]): its gist, a command
//! in full up to the card's bound, "a password" for a password, and
//! [`super::OFFER_MORE`] when there is more to hear.

use super::{OFFER_MORE, closing};
use crate::action::Action;
use crate::action::about::{About, Place, Stake, UNUSUAL_SITE, fetched};
use crate::action::risk::{Fetch, KEEP_REASON, Risk, danger, fetch_of, risk_level};
use crate::memory::guard;
use crate::spoken::MAX_WORDS;

/// The typed content as read back before a submit: "I've typed: “…”.", "I've
/// typed a command. It will list the files here." with its warnings, "I've
/// typed a password."; `None` for anything else.
pub(super) fn typed_line(about: &About) -> Option<String> {
    let gist = about.gist()?;
    Some(match about.stake.as_ref()? {
        Stake::Text(_) => format!("I've typed: {}", quoted(&gist)),
        Stake::Command(_) => {
            let mut line = format!("I've typed a command. It will {gist}.");
            for w in about.warnings() {
                line.push(' ');
                line.push_str(w);
            }
            line
        }
        Stake::Password => "I've typed a password.".into(),
        Stake::Label(_) => return None,
    })
}

/// A `type` step's text as said after "Next I'll …": "type “…”", "type a
/// command that will …", "type a password".
pub(super) fn typing_words(about: &About) -> String {
    match (about.stake.as_ref(), about.gist()) {
        (Some(Stake::Password), _) => "type a password".into(),
        (Some(Stake::Command(_)), Some(g)) => format!("type a command that will {g}"),
        (_, Some(g)) => format!("type \u{201c}{}\u{201d}", trim_stop(&g)),
        _ => "type some text".into(),
    }
}

/// [`OFFER_MORE`] when the question said only the gist.
pub(super) fn offer(about: &About) -> Option<String> {
    about.has_more().then(|| OFFER_MORE.to_string())
}

/// How a background question ends at normal risk.
const LET_IT: &str = "Shall I let it?";

/// See [`super::background_review_question`]; `offer`: [`OFFER_MORE`] when
/// there is more to hear (not after "what is it" said it all).
///
/// Short and plain (B2): what the step does ([`About::title`] with its
/// place; for a command its plain words and every warning its whole command
/// earns), the typed text's gist, and the question. The step's own `say` is
/// never spoken: the model, and the page it reads, must not choose the words
/// he hears before he approves.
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
    let mut parts: Vec<String> = Vec::new();
    // Past the browser's warning, perhaps: he may not see the screen it is on.
    let flagged = fetch_of(action, previous) == Some(Fetch::Flagged);
    if flagged {
        parts.push(KEEP_REASON.into());
        let what = fetched::words(action, previous, "it").unwrap_or_else(|| "keep it".into());
        parts.push(format!("Your background task wants to {what}."));
        parts.extend(high.map(|d| d.warning().to_string()));
    } else if let Some(plain) = about.plain() {
        parts.push(format!("Your background task wants to {}.", plain.sentence));
        parts.extend(about.warnings().into_iter().map(String::from));
    } else if about.what.trim().is_empty() {
        parts.push("Your background task needs your OK for its next step.".into());
    } else {
        let what =
            fetched_plainly(action, previous, about).unwrap_or_else(|| lower_first(&about.title()));
        let content = about
            .gist()
            .filter(|_| about.is_typed())
            .map(|g| quoted(&guard::redact(&g)));
        parts.push(match content {
            Some(c) => format!("Your background task wants to {what}: {c}"),
            None => format!("Your background task wants to {what}."),
        });
        if let Some(d) = high {
            parts.push(d.warning().to_string());
        }
        if offer_more {
            parts.extend(offer(about));
        }
    }
    parts.push(if risk == Risk::High {
        closing(action, previous, high, risk)
    } else {
        LET_IT.into()
    });
    parts.join(" ")
}

/// A download as a background question says it, where the step's own words
/// hold an address or a path, or are too long to listen to.
fn fetched_plainly(action: &Action, previous: Option<&Action>, about: &About) -> Option<String> {
    let title = about.title();
    let room = MAX_WORDS
        - "Your background task wants to. Shall I let it?"
            .split(' ')
            .count();
    let spells = title.contains(['/', '\\', '~']) || title.contains("www.");
    if !spells && title.split_whitespace().count() <= room {
        return None;
    }
    let words = fetched::words(action, previous, "a file")?;
    let words = match &about.place {
        Some(Place::Site(site)) if !words.contains(" from ") => format!("{words} from {site}"),
        _ => words,
    };
    if words.split_whitespace().count() <= room {
        return Some(words);
    }
    Some(
        words
            .replace(UNUSUAL_SITE, "an unusual site")
            .replace(" a file from ", " something from "),
    )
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
