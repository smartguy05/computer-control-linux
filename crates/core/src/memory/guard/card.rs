//! Payment card numbers: a known issuer prefix with a length that issuer uses,
//! and the Luhn check. Luhn alone is not enough: every IMEI passes it, and so
//! do about one in ten long order or reference numbers.
//!
//! A card is looked for at every digit group: one unbroken run of 13 to 19
//! digits, or groups joined only by whitespace or hyphens in the shapes cards
//! are printed in (4-4-4-4, 4-6-5, …). So "4111 1111 1111 1111 12/28" (a card
//! and its expiry) or a phone number before a card still finds the card, but a
//! phone number and a ZIP code typed together do not make one. A single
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

/// How card numbers are printed when split into groups: 4-4-4-4 (most cards),
/// 4-4-4-4-1 to 4-4-4-4-3 (19 digits), 4-4-4-1 (13-digit Visa), 4-6-5 (Amex)
/// and 4-6-4 (Diners). Other groups of digits are not joined into a card, so a
/// phone number and a ZIP code typed together ("602-555-1236 85001-1234") are
/// not one.
const SHAPES: &[&[usize]] = &[
    &[4, 4, 4, 4],
    &[4, 4, 4, 4, 1],
    &[4, 4, 4, 4, 2],
    &[4, 4, 4, 4, 3],
    &[4, 4, 4, 1],
    &[4, 6, 5],
    &[4, 6, 4],
];

/// The last group of the card that starts at group `i`, if one does: one
/// unbroken run of 13 to 19 digits, or groups joined only by whitespace or
/// hyphens in one of the [`SHAPES`]. The longest such card wins.
fn card_at(text: &str, g: &[Group], i: usize) -> Option<usize> {
    if is_card(&g[i].digits) {
        return Some(i);
    }
    SHAPES
        .iter()
        .filter(|shape| {
            let run = g.get(i..i + shape.len());
            run.is_some_and(|run| {
                run.iter()
                    .zip(shape.iter())
                    .all(|(g, n)| g.digits.len() == *n)
                    && run.windows(2).all(|p| joins(&text[p[0].end..p[1].start]))
                    && is_card(
                        &run.iter()
                            .flat_map(|g| g.digits.iter().copied())
                            .collect::<Vec<_>>(),
                    )
            })
        })
        .map(|shape| i + shape.len() - 1)
        .max()
}

/// The byte ranges of the card numbers in `text`, in order, not overlapping.
pub(super) fn card_spans(text: &str) -> Vec<(usize, usize)> {
    let g = groups(text);
    let mut spans = Vec::new();
    let mut i = 0;
    while i < g.len() {
        match card_at(text, &g, i) {
            Some(j) => {
                spans.push((g[i].start, g[j].end));
                i = j + 1;
            }
            None => i += 1,
        }
    }
    spans
}
