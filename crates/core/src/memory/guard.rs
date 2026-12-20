//! Keeps secrets out of memory, whatever the model asks to save.

const WORDS: [&str; 12] = [
    "password",
    "passwd",
    "passcode",
    "passphrase",
    "api key",
    "secret key",
    "access token",
    "private key",
    "pin is",
    "pin code",
    "cvv",
    "social security",
];

const KEY_PREFIXES: [&str; 8] = [
    "sk-",
    "ghp_",
    "gho_",
    "xox",
    "AKIA",
    "AIza",
    "eyJ",
    "-----BEGIN",
];

/// The digits of a payment card pass the Luhn check.
fn luhn(digits: &[u32]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| match i % 2 {
            0 => *d,
            _ if d * 2 > 9 => d * 2 - 9,
            _ => d * 2,
        })
        .sum();
    sum.is_multiple_of(10)
}

/// What a run of digits, spaces and hyphens is: a card number (13 to 19 digits
/// that pass the Luhn check) or an ID number shaped `123-45-6789`.
fn number_secret(run: &str) -> Option<Secret> {
    let d: Vec<u32> = run.chars().filter_map(|c| c.to_digit(10)).collect();
    let groups: Vec<usize> = run.trim().split('-').map(str::len).collect();
    if (13..=19).contains(&d.len()) && luhn(&d) {
        Some(Secret::Card)
    } else if groups == [3, 2, 4] {
        Some(Secret::IdNumber)
    } else {
        None
    }
}

fn is_number_char(c: char) -> bool {
    c.is_ascii_digit() || c == ' ' || c == '-'
}

fn has_card_or_ssn(text: &str) -> bool {
    text.split(|c: char| !is_number_char(c))
        .any(|run| number_secret(run).is_some())
}

/// A long run of mixed letters and digits, as keys and tokens are. Paths are not.
fn looks_like_key(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
    KEY_PREFIXES
        .iter()
        .any(|p| w.starts_with(p) && w.len() >= 12)
        || w.len() >= 24
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_+=".contains(c))
            && w.chars().filter(char::is_ascii_digit).count() >= 4
            && w.chars().any(|c| c.is_ascii_alphabetic())
            && !w.contains("--")
            && w.split(['-', '_']).any(|part| part.len() >= 16)
}

/// A secret value found in text (not just a word like "password").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Secret {
    /// A payment card number (13 to 19 digits that pass the Luhn check).
    Card,
    /// A US social security number shape (`123-45-6789`).
    IdNumber,
    /// An API key or access token.
    Key,
}

impl Secret {
    /// What it is, in words, for the model and the user ("a payment card number").
    pub fn describe(self) -> &'static str {
        match self {
            Self::Card => "a payment card number",
            Self::IdNumber => "an ID number",
            Self::Key => "an access key",
        }
    }
}

/// The secret value `text` holds, if any: a card number, an ID number or a key.
/// Unlike [`is_secret`] it ignores words such as "password", so ordinary prose
/// ("I forgot my password") passes; used on typed text and on what is spoken.
pub fn secret_value(text: &str) -> Option<Secret> {
    let numbers = text
        .split(|c: char| !is_number_char(c))
        .filter_map(number_secret);
    let mut found: Option<Secret> = None;
    for s in numbers {
        // A card number outranks an ID number in the same text.
        if s == Secret::Card {
            return Some(s);
        }
        found = Some(s);
    }
    found.or_else(|| {
        text.split_whitespace()
            .any(looks_like_key)
            .then_some(Secret::Key)
    })
}

/// `text` with every secret value replaced by its description ("Should I enter
/// a payment card number?"), so it is safe to say aloud or show. Text without
/// one comes back unchanged.
pub fn redact(text: &str) -> String {
    if secret_value(text).is_none() {
        return text.to_string();
    }
    // Numbers first: each maximal run of digits, spaces and hyphens is checked
    // as a whole, exactly as `secret_value` does.
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        match number_secret(run) {
            Some(s) => {
                let lead = &run[..run.len() - run.trim_start().len()];
                let trail = &run[run.trim_end().len()..];
                out.push_str(lead);
                out.push_str(s.describe());
                out.push_str(trail);
            }
            None => out.push_str(run),
        }
        run.clear();
    };
    for c in text.chars() {
        if is_number_char(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    // Then keys and tokens, word by word.
    out.split(' ')
        .map(|w| {
            if looks_like_key(w) {
                Secret::Key.describe()
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `text` seems to hold a password, key, card number or similar.
pub fn is_secret(text: &str) -> bool {
    let lower = text.to_lowercase();
    WORDS.iter().any(|w| lower.contains(w))
        || has_card_or_ssn(text)
        || text.split_whitespace().any(looks_like_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_secrets() {
        for s in [
            "The wifi password is hunter2",
            "my PIN is 4421",
            "key sk-proj-abcdefgh12345678",
            "card 4111 1111 1111 1111",
            "ssn 123-45-6789",
            "token 9f8e7d6c5b4a39281706f5e4d3c2b1a0",
        ] {
            assert!(is_secret(s), "{s}");
        }
    }

    #[test]
    fn leaves_ordinary_facts_alone() {
        for s in [
            "The budget is ~/Documents/Budget 2026.xlsx",
            "Dentist's number is 303-555-0142",
            "Likes flights before 10 and after 2026-12-20",
            "The project folder is ~/Code/computer-control/computer-control-linux",
            "Order number 1234567890123",
        ] {
            assert!(!is_secret(s), "{s}");
        }
    }

    #[test]
    fn finds_card_numbers_in_any_spacing() {
        for s in [
            "4111 1111 1111 1111",
            "4111-1111-1111-1111",
            "4111111111111111",
            "my card is 5500 0000 0000 0004 thanks",
        ] {
            assert_eq!(secret_value(s), Some(Secret::Card), "{s}");
        }
        assert!(Secret::Card.describe().contains("card number"));
    }

    #[test]
    fn finds_id_numbers_and_keys() {
        assert_eq!(secret_value("123-45-6789"), Some(Secret::IdNumber));
        assert_eq!(secret_value("sk-proj-abcdefgh12345678"), Some(Secret::Key));
        for s in [Secret::Card, Secret::IdNumber, Secret::Key] {
            assert!(!s.describe().is_empty());
        }
    }

    #[test]
    fn ordinary_numbers_and_words_are_not_secret_values() {
        for s in [
            // Fails the Luhn check by one digit.
            "4111 1111 1111 1112",
            "Call me on 07700 900123",
            "+44 7700 900123",
            "Dentist's number is 303-555-0142",
            "Order number 1234567890123",
            "Meet at 10:30 on 2026-12-20",
            "Flight BA 2490, seat 14C",
            "The total is £1,234.56",
            // Words alone are a prompt rule, not a typed-text block.
            "I forgot my password, can you reset it?",
            "What is a PIN code?",
            "",
        ] {
            assert_eq!(secret_value(s), None, "{s}");
        }
    }

    #[test]
    fn redact_replaces_only_the_secret() {
        assert_eq!(
            redact("Should I enter 4111 1111 1111 1111?"),
            "Should I enter a payment card number?"
        );
        assert_eq!(
            redact("Use key sk-proj-abcdefgh12345678 now"),
            "Use key an access key now"
        );
        assert_eq!(redact("ssn 123-45-6789."), "ssn an ID number.");
        for s in [
            "Call 07700 900123",
            "Pay £42.50 to Tesco",
            "",
            "héllo  wörld",
        ] {
            assert_eq!(redact(s), s);
        }
    }

    #[test]
    fn every_secret_value_is_a_secret() {
        for s in [
            "4111 1111 1111 1111",
            "123-45-6789",
            "token 9f8e7d6c5b4a39281706f5e4d3c2b1a0",
        ] {
            assert!(secret_value(s).is_some(), "{s}");
            assert!(is_secret(s), "{s}");
        }
    }
}
