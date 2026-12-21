//! Payment card numbers: a known issuer prefix with a length that issuer uses,
//! and the Luhn check. Luhn alone is not enough: every IMEI passes it, and so
//! do about one in ten long order or reference numbers.
//!
//! A card is looked for in every window of digit groups that are joined only by
//! whitespace or hyphens, so "4111 1111 1111 1111 12/28" (a card and its
//! expiry) or a phone number before a card still finds the card. A single
//! unbroken run of more than 19 digits is not searched inside.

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

/// The number made by the first `n` digits.
fn prefix(digits: &[u32], n: usize) -> u32 {
    digits.iter().take(n).fold(0, |acc, d| acc * 10 + d)
}

/// Whether some card issuer starts its numbers like `digits` and uses that length.
fn issuer_fits(digits: &[u32]) -> bool {
    let len = digits.len();
    let p = |n| prefix(digits, n);
    match digits.first().copied() {
        // Visa.
        Some(4) => matches!(len, 13 | 16 | 19),
        // Mastercard (51-55, 2221-2720), Maestro (50, 56-58).
        Some(5) => {
            (51..=55).contains(&p(2)) && len == 16
                || matches!(p(2), 50 | 56..=58) && (13..=19).contains(&len)
        }
        Some(2) => (2221..=2720).contains(&p(4)) && len == 16,
        // Amex (34, 37), Diners (300-305, 36, 38, 39), JCB (3528-3589).
        Some(3) => {
            matches!(p(2), 34 | 37) && len == 15
                || ((300..=305).contains(&p(3)) || matches!(p(2), 36 | 38 | 39))
                    && (14..=19).contains(&len)
                || (3528..=3589).contains(&p(4)) && (16..=19).contains(&len)
        }
        // Discover (6011, 644-649, 65), UnionPay (62), Maestro (6304, 67xx), RuPay (60).
        Some(6) => {
            (p(4) == 6011 || (644..=649).contains(&p(3)) || matches!(p(2), 60 | 62 | 63 | 65 | 67))
                && (16..=19).contains(&len)
        }
        _ => false,
    }
}

/// Whether `digits` is a payment card number.
pub(super) fn is_card(digits: &[u32]) -> bool {
    (13..=19).contains(&digits.len()) && issuer_fits(digits) && luhn(digits)
}

/// A maximal run of ASCII digits: its byte range and digits.
struct Group {
    start: usize,
    end: usize,
    digits: Vec<u32>,
}

fn groups(text: &str) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    let mut current: Option<Group> = None;
    for (i, c) in text.char_indices() {
        match (
            c.to_digit(10).filter(|_| c.is_ascii_digit()),
            current.as_mut(),
        ) {
            (Some(d), Some(g)) => {
                g.digits.push(d);
                g.end = i + 1;
            }
            (Some(d), None) => {
                current = Some(Group {
                    start: i,
                    end: i + 1,
                    digits: vec![d],
                })
            }
            (None, _) => out.extend(current.take()),
        }
    }
    out.extend(current);
    out
}

/// Whether the text between two digit groups only separates parts of one number.
fn joins(gap: &str) -> bool {
    !gap.is_empty() && gap.chars().all(|c| c.is_whitespace() || c == '-')
}

/// The byte ranges of the card numbers in `text`, in order, not overlapping.
pub(super) fn card_spans(text: &str) -> Vec<(usize, usize)> {
    let g = groups(text);
    let mut spans = Vec::new();
    let mut i = 0;
    while i < g.len() {
        let mut digits: Vec<u32> = Vec::new();
        let mut found = None;
        for j in i..g.len() {
            if j > i && !joins(&text[g[j - 1].end..g[j].start]) {
                break;
            }
            digits.extend(&g[j].digits);
            if digits.len() > 19 {
                break;
            }
            if is_card(&digits) {
                found = Some(j);
            }
        }
        match found {
            Some(j) => {
                spans.push((g[i].start, g[j].end));
                i = j + 1;
            }
            None => i += 1,
        }
    }
    spans
}
