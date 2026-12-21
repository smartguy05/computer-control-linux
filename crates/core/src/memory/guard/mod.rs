//! Keeps secrets out of memory, whatever the model asks to save, and finds
//! secret values (card numbers, ID numbers, keys) in typed and spoken text.

mod card;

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

/// Whether a maximal run of digits and hyphens is an ID number shaped
/// `123-45-6789`.
fn is_id_number(run: &str) -> bool {
    let groups: Vec<&str> = run.split('-').collect();
    groups.iter().map(|g| g.len()).eq([3, 2, 4])
}

/// The byte ranges of the ID numbers in `text`: maximal runs of ASCII digits
/// and hyphens shaped `123-45-6789`.
fn id_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    let ends = text
        .char_indices()
        .map(|(i, c)| (i, c.is_ascii_digit() || c == '-'))
        .chain(std::iter::once((text.len(), false)));
    for (i, part) in ends {
        match (part, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if is_id_number(&text[s..i]) {
                    spans.push((s, i));
                }
                start = None;
            }
            _ => {}
        }
    }
    spans
}

fn has_id_number(text: &str) -> bool {
    !id_spans(text).is_empty()
}

fn has_card_or_ssn(text: &str) -> bool {
    !card::card_spans(text).is_empty() || has_id_number(text)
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
    /// A payment card number (an issuer's prefix and length, and the Luhn check).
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
    if !card::card_spans(text).is_empty() {
        // A card number outranks anything else in the same text.
        Some(Secret::Card)
    } else if has_id_number(text) {
        Some(Secret::IdNumber)
    } else {
        text.split_whitespace()
            .any(looks_like_key)
            .then_some(Secret::Key)
    }
}

/// `text` with every secret value replaced by its description ("Should I enter
/// a payment card number?"), so it is safe to say aloud or show. Text without
/// one comes back unchanged. It finds what [`secret_value`] finds, in the same
/// way: cards in any window of digit groups, ID numbers in runs of digits and
/// hyphens, and keys between any whitespace.
pub fn redact(text: &str) -> String {
    if secret_value(text).is_none() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, end) in card::card_spans(text) {
        out.push_str(&text[copied..start]);
        out.push_str(Secret::Card.describe());
        copied = end;
    }
    out.push_str(&text[copied..]);
    let out = redact_runs(&out);
    // Keys and tokens, word by word, keeping every separator as it was.
    out.split_inclusive(char::is_whitespace)
        .map(|piece| {
            let word = piece.trim_end_matches(char::is_whitespace);
            if looks_like_key(word) {
                format!("{}{}", Secret::Key.describe(), &piece[word.len()..])
            } else {
                piece.to_string()
            }
        })
        .collect()
}

/// How much of `text`, a message still being written, can be redacted and
/// shown now: everything before the tail whose secrets may still change as more
/// arrives. That tail is the last word (it may be the start of a key), and
/// before it any words that are only digits and hyphens, and the word before
/// those if it ends in a digit or hyphen ("card:4111 1111 …"): the groups of a
/// card number still being written. [`redact`] of the part before it gives the
/// same text whatever comes next, so it can be streamed piece by piece.
pub fn settled_len(text: &str) -> usize {
    let is_part = |c: char| c.is_ascii_digit() || c == '-';
    // Words with their start, newest first.
    let mut words = text
        .split_inclusive(char::is_whitespace)
        .scan(0, |at, piece| {
            let start = *at;
            *at += piece.len();
            Some((start, piece))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .peekable();
    let mut settled = text.len();
    // The last word, unless whitespace already ended it.
    if let Some(&(start, piece)) = words.peek()
        && !piece.ends_with(char::is_whitespace)
    {
        settled = start;
        words.next();
    }
    for (start, piece) in words {
        let word = piece.trim_end_matches(char::is_whitespace);
        if !word.is_empty() && word.chars().all(is_part) {
            settled = start;
        } else {
            if word.ends_with(is_part) {
                settled = start;
            }
            break;
        }
    }
    settled
}

/// `text` with each ID number replaced by its description.
fn redact_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, end) in id_spans(text) {
        out.push_str(&text[copied..start]);
        out.push_str(Secret::IdNumber.describe());
        copied = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Whether `text` seems to hold a password, key, card number or similar.
pub fn is_secret(text: &str) -> bool {
    let lower = text.to_lowercase();
    WORDS.iter().any(|w| lower.contains(w))
        || has_card_or_ssn(text)
        || text.split_whitespace().any(looks_like_key)
}

#[cfg(test)]
mod card_tests;
#[cfg(test)]
mod tests;
