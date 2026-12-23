//! His own facts said back to him (a reminder's words, a memory): a part of
//! one can say the opposite of the whole ("Do not take the blue pills" of
//! "… with grapefruit juice"), so it is never passed off as all of it.

use super::{abbreviates, count, odd};

/// Said after a part, so he knows there is more.
const MORE: &str = "and more";
/// Fewest words of a part worth saying.
const MIN_PART: usize = 2;

/// Words that turn what stands around them: without them it means something
/// else.
const TURNS: [&str; 20] = [
    "not", "no", "never", "none", "nor", "neither", "cannot", "without", "except", "unless",
    "until", "till", "if", "only", "but", "instead", "rather", "or", "avoid", "stop",
];

/// Whether leaving `word` out changes what is said ("not", "except", "if").
pub fn changes_meaning(word: &str) -> bool {
    let w = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
        .replace('’', "'");
    TURNS.contains(&w.as_str()) || w.ends_with("n't")
}

/// `text` on one line without its closing punctuation; `None` when it is
/// empty or has something in it that cannot be said (a link, a path, a code).
pub(super) fn sayable(text: &str) -> Option<String> {
    if text.split_whitespace().any(|w| odd::kind(w).is_some()) {
        return None;
    }
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = line.trim_end_matches(['.', '!', '?', ',', ';', ':']);
    (!line.is_empty()).then(|| line.to_string())
}

/// `text` in at most `max` words: whole; else up to the end of a clause with
/// "and more"; else, or when a part could mean something else, `None` (say
/// that it is kept, not what it is). No full stop at its end.
pub fn fact(text: &str, max: usize) -> Option<String> {
    let whole = sayable(&odd::speakable(text))?;
    if count(&whole) <= max {
        return Some(whole);
    }
    let words: Vec<&str> = whole.split(' ').collect();
    if words.iter().any(|w| changes_meaning(w)) {
        return None;
    }
    let ends = |n: usize| {
        let (last, next) = (words[n - 1], words[n]);
        last.ends_with([',', ';'])
            || (last.ends_with(['.', '!', '?']) && !abbreviates(last, Some(next)))
            || matches!(next, "and" | "then")
    };
    let room = max.checked_sub(count(MORE))?;
    let n = (MIN_PART..=room).rev().find(|n| ends(*n))?;
    let part = words[..n].join(" ");
    let part = part.trim_end_matches([',', ';', '.', '!', '?']);
    Some(format!("{part}, {MORE}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fact_is_whole_or_says_there_is_more_or_is_left_out() {
        for (text, max, want) in [
            (
                "your doctor is Samuel L. Jackson.",
                12,
                Some("your doctor is Samuel L. Jackson"),
            ),
            (
                "your birthday is Jan. 5",
                12,
                Some("your birthday is Jan. 5"),
            ),
            (
                "you see Dr. Lee on Mondays and Dr. Smith on Thursdays at the clinic downtown",
                12,
                Some("you see Dr. Lee on Mondays, and more"),
            ),
            (
                "Call Sam. Then water the plants in the garden",
                7,
                Some("Call Sam, and more"),
            ),
            (
                "Do not take the blue pills with grapefruit juice or alcohol",
                8,
                None,
            ),
            (
                "you take the blue pills with breakfast and the white ones with dinner except on Sundays",
                12,
                None,
            ),
            (
                "you take one long walk around the lake every single morning",
                6,
                None,
            ),
            ("", 12, None),
        ] {
            assert_eq!(fact(text, max).as_deref(), want, "{text}");
        }
        assert_eq!(
            fact("the budget is ~/Documents/Budget.xlsx", 12).as_deref(),
            Some("the budget is a file")
        );
    }

    #[test]
    fn words_that_turn_a_sentence() {
        for w in ["not", "Don’t", "except", "won't,"] {
            assert!(changes_meaning(w), "{w}");
        }
        assert!(!changes_meaning("note"));
    }
}
