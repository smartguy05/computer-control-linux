//! How a saved memory is confirmed aloud: one short sentence
//! (`cc_core::spoken`); all of it is shown (`Learned::detail`). A memory is
//! said whole, or with "and more", or not at all: a part passed off as the
//! whole could be the wrong advice.

use cc_core::memory::{Entry, Kind, guard};
use cc_core::spoken::{MAX_WORDS, fact};

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// "`start` `what`." within the limit, or `without` when it cannot be said
/// in that room.
fn line(start: &str, what: &str, without: &str) -> String {
    fact(what, MAX_WORDS - words(start))
        .map_or_else(|| without.to_string(), |what| format!("{start} {what}."))
}

/// Said when what was kept is too long to say without cutting it.
const KEPT: &str = "I'll remember that, and all of it is on your screen.";

/// What to say about the memories just kept. It comes after the reply, sometimes
/// seconds later, so it must name them: "that" alone would point at nothing.
/// Several are all named only while they fit; else the first, and how many more.
pub(super) fn spoken(kept: &[(Entry, Option<String>)], changed: bool) -> String {
    if let Some((r, _)) = kept.iter().find(|(e, _)| e.kind == Kind::Routine) {
        // Not cut: these are the words he must say.
        return format!("Got it. Just say \"{}\".", r.name);
    }
    let said: Option<Vec<&str>> = kept
        .iter()
        .map(|(_, say)| {
            let say = say.as_deref()?.trim().trim_end_matches('.');
            let say = say.strip_prefix("that ").unwrap_or(say);
            (!say.is_empty() && !guard::is_secret(say)).then_some(say)
        })
        .collect();
    let (start, without) = match (changed, said.is_some()) {
        (true, _) => (
            "Okay, I've updated my memory:",
            "Okay, I've updated my memory, and it is on your screen.",
        ),
        (false, true) => ("I'll remember that", KEPT),
        // No usable wording: the stored lines, as they are.
        (false, false) => ("I'll remember this:", KEPT),
    };
    let (all, joint) = match said {
        Some(said) => (
            said.into_iter().map(str::to_string).collect::<Vec<_>>(),
            ", and that ",
        ),
        None => (kept.iter().map(|(e, _)| e.line()).collect(), ", and: "),
    };
    let whole = all.join(joint);
    if words(start) + words(&whole) <= MAX_WORDS {
        return line(start, &whole, without);
    }
    let first = all.first().map_or("", String::as_str);
    let more = match all.len().saturating_sub(1) {
        0 => return line(start, first, without),
        1 => "and one more thing".to_string(),
        n => format!("and {n} more things"),
    };
    // The first one only whole: "and more, and 2 more things" is no help.
    let room = MAX_WORDS - words(start) - words(&more);
    match fact(first, room).filter(|_| words(first) <= room) {
        Some(first) => format!("{start} {first}, {more}."),
        None => without.to_string(),
    }
}

/// What to say about one forgotten memory.
pub(super) fn forgotten(one: &Entry) -> String {
    line(
        "Okay, forgotten:",
        &one.line(),
        "Okay, I've forgotten that, and what it was is on your screen.",
    )
}
