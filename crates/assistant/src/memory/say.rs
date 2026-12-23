//! How a saved memory is confirmed aloud: one short sentence
//! (`cc_core::spoken`); all of it is shown (`Learned::detail`).

use cc_core::memory::{Entry, Kind, guard};
use cc_core::spoken::{MAX_WORDS, brief};

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// "`start` `what`." within the limit, what is remembered cut to fit.
fn line(start: &str, what: &str) -> String {
    let what = brief(what, MAX_WORDS - words(start));
    format!("{start} {what}")
}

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
    let start = match (changed, said.is_some()) {
        (true, _) => "Okay, I've updated my memory:",
        (false, true) => "I'll remember that",
        // No usable wording: the stored lines, as they are.
        (false, false) => "I'll remember this:",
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
        return line(start, &whole);
    }
    let first = all.first().map_or("", String::as_str);
    let more = match all.len().saturating_sub(1) {
        0 => return line(start, first),
        1 => "and one more thing".to_string(),
        n => format!("and {n} more things"),
    };
    let first = brief(first, MAX_WORDS - words(start) - words(&more));
    format!("{start} {}, {more}.", first.trim_end_matches('.'))
}

/// What to say about one forgotten memory.
pub(super) fn forgotten(one: &Entry) -> String {
    line("Okay, forgotten:", &one.line())
}
