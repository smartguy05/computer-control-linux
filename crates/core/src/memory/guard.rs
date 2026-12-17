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

fn has_card_or_ssn(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || c == ' ' || c == '-'))
        .any(|run| {
            let d: Vec<u32> = run.chars().filter_map(|c| c.to_digit(10)).collect();
            let groups: Vec<usize> = run.trim().split('-').map(str::len).collect();
            (13..=19).contains(&d.len()) && luhn(&d) || groups == [3, 2, 4]
        })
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
}
