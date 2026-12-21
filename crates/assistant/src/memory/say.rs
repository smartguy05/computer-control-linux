//! How a saved memory is confirmed aloud.

use cc_core::memory::{Entry, Kind, guard};

/// Longest memory said back, in characters; the pill shows all of it.
const MAX_SAY: usize = 160;

/// What to say about the memories just kept. It comes after the reply, sometimes
/// seconds later, so it must name them: "that" alone would point at nothing.
pub(super) fn spoken(kept: &[(Entry, Option<String>)], changed: bool) -> String {
    if let Some((r, _)) = kept.iter().find(|(e, _)| e.kind == Kind::Routine) {
        return format!("Got it. Just say \"{}\".", r.name);
    }
    let said: Option<Vec<String>> = kept
        .iter()
        .map(|(_, say)| {
            let say = say.as_deref()?.trim().trim_end_matches('.');
            let say = say.strip_prefix("that ").unwrap_or(say);
            (!say.is_empty() && say.chars().count() <= MAX_SAY && !guard::is_secret(say))
                .then(|| format!("that {say}"))
        })
        .collect();
    let start = if changed {
        "Okay, I've updated my memory"
    } else {
        "I'll remember"
    };
    match said {
        Some(said) if changed => {
            format!("{start}: {}.", said.join(", and ").replacen("that ", "", 1))
        }
        Some(said) => format!("{start} {}.", said.join(", and ")),
        // No usable wording: the stored lines, as they are.
        None => format!(
            "{start}{} {}",
            if changed { ":" } else { " this:" },
            kept.iter()
                .map(|(e, _)| e.line())
                .collect::<Vec<_>>()
                .join(". ")
        ),
    }
}
