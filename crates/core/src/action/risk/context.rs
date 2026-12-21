//! Context that changes what a step's wording means: looking at payments is not
//! paying, a card form's submit is, and a bare "Run" button runs a program.

use super::words::{any, has};

/// Verbs that go somewhere or look at something without committing to it.
const LOOKING_VERBS: &[&str] = &[
    "open", "view", "show", "go", "see", "find", "track", "sort", "look", "browse", "search",
    "read", "filter", "list", "display",
];

/// Words that only say how the step is done ("Click Open payment").
const POINTING: &[&str] = &["click", "press", "tap", "select", "choose", "double", "on"];

/// Wording that names the fields of a payment card form, on the typing step.
const CARD_FORM: &[&str] = &[
    "card number",
    "card",
    "cvv",
    "cvc",
    "cvv2",
    "security code",
    "expiry",
    "expiration",
    "exp date",
    "name on the card",
    "name on card",
    "billing",
    "sort code",
    "account number",
    "iban",
];

/// The clauses of lowercase wording: split at punctuation, new lines, "and"
/// and "then", so "View basket and check out" judges "check out" on its own.
pub(super) fn clauses(w: &str) -> Vec<String> {
    w.split(['.', ',', ';', '\n', '!', '?'])
        .flat_map(|part| {
            let mut out = vec![String::new()];
            for word in part.split_whitespace() {
                if matches!(word, "and" | "then") {
                    out.push(String::new());
                } else {
                    let last = out.last_mut().expect("never empty");
                    if !last.is_empty() {
                        last.push(' ');
                    }
                    last.push_str(word);
                }
            }
            out
        })
        .filter(|c| !c.is_empty())
        .collect()
}

/// Whether a clause goes somewhere or looks at something ("open payment",
/// "click view your purchase"): its first word, after pointing words, is a
/// looking verb. Commit phrases in it ("go to checkout") still count; only the
/// nouns "payment" and "purchase" lose their meaning of paying.
pub(super) fn is_looking(clause: &str) -> bool {
    clause
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .find(|w| !POINTING.contains(w))
        .is_some_and(|w| LOOKING_VERBS.contains(&w))
}

/// Whether the typing step's wording names a payment card form field.
pub(super) fn is_card_form(typing_wording: &str) -> bool {
    any(typing_wording, CARD_FORM)
}

/// A bare "Run" button ("Click Run", "Run"), as on Windows SmartScreen or an
/// "Open File - Security Warning". "Run the spell check" is not one.
pub(super) fn is_bare_run(w: &str) -> bool {
    let words: Vec<&str> = w
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !POINTING.contains(w))
        .collect();
    matches!(words.as_slice(), ["run"] | ["run", "button"]) && has(w, "run")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_into_clauses() {
        assert_eq!(
            clauses("view basket and check out"),
            ["view basket", "check out"]
        );
        assert_eq!(clauses("show more, then buy now"), ["show more", "buy now"]);
        assert!(clauses(" , .").is_empty());
    }

    #[test]
    fn looking_clauses() {
        assert!(is_looking("open payment"));
        assert!(is_looking("click view your purchase"));
        assert!(!is_looking("confirm payment"));
        assert!(!is_looking("complete purchase"));
        assert!(!is_looking(""));
    }

    #[test]
    fn bare_run() {
        assert!(is_bare_run("click run"));
        assert!(is_bare_run("run"));
        assert!(!is_bare_run("run the spell check"));
        assert!(!is_bare_run("click running"));
    }
}
