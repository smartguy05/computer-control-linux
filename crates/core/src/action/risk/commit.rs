//! Context rules for committing words that are also everyday words: "order" (a
//! button, or the sort order), "check out" (the basket, or a video), a typed
//! number (an amount, or a zip code), and bare buttons ("Sell", "Reset").

use super::money::{MOVE_ON, is_amount};
use super::words::{any, has};

/// Words after "check out" that still mean the basket ("check out now").
const CHECKOUT_NEXT: &[&str] = &[
    "now", "cart", "basket", "bag", "trolley", "securely", "with", "as", "here", "button", "your",
    "my", "the",
];

/// What may follow "check out the …" and still be the basket.
const CHECKOUT_THE: &[&str] = &["cart", "basket", "bag", "trolley", "order"];

/// The words of a clause, lowercase, without punctuation.
fn words(clause: &str) -> Vec<&str> {
    clause
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Whether a clause checks out a basket: "check out" with nothing after it or
/// a basket word ("check out now", "check out with PayPal", "check out your
/// basket"), not "check out this video".
pub(super) fn checks_out(clause: &str) -> bool {
    let w = words(clause);
    w.windows(2)
        .enumerate()
        .filter(|(_, p)| p == &["check", "out"])
        .any(|(i, _)| match w.get(i + 2) {
            None => true,
            Some(&("your" | "my" | "the")) => {
                w.get(i + 3).is_none_or(|next| CHECKOUT_THE.contains(next))
            }
            Some(next) => CHECKOUT_NEXT.contains(next),
        })
}

/// Words before "order" that make it an arrangement ("sort order").
const ORDER_BEFORE: &[&str] = &[
    "sort",
    "alphabetical",
    "reverse",
    "in",
    "chronological",
    "random",
    "date",
    "word",
    "running",
    "your",
    "my",
];

/// Words after "order" that make it a page to look at ("order history").
const ORDER_AFTER: &[&str] = &[
    "of",
    "by",
    "history",
    "details",
    "detail",
    "date",
    "status",
    "number",
    "summary",
    "list",
    "page",
    "info",
    "information",
    "tracking",
    "confirmation",
    "records",
];

/// Whether a clause orders something: the word "order" that is not an
/// arrangement ("sort order", "in order", "the order of the slides") and not a
/// page about an order ("order history", "your order").
pub(super) fn orders(clause: &str) -> bool {
    let w = words(clause);
    w.iter().enumerate().any(|(i, word)| {
        *word == "order"
            && (i == 0 || !ORDER_BEFORE.contains(&w[i - 1]))
            && w.get(i + 1).is_none_or(|next| !ORDER_AFTER.contains(next))
    })
}

/// Words that only say how a button is pressed.
const POINTING: &[&str] = &["click", "press", "tap", "select", "choose", "on", "the"];

/// A button whose whole label is one of `labels` ("Click Sell", "Reset", "the
/// Format button"), perhaps with "now".
pub(super) fn is_bare(w: &str, labels: &[&str]) -> bool {
    let rest: Vec<&str> = words(w)
        .into_iter()
        .filter(|w| !POINTING.contains(w) && !matches!(*w, "button" | "now"))
        .collect();
    matches!(rest.as_slice(), [one] if labels.contains(one))
}

/// Typing-step wording that says a number is money ("Type the amount").
const AMOUNT_WORDS: &[&str] = &[
    "amount", "how much", "pay", "send", "transfer", "donate", "money", "price", "tip", "dollars",
    "pounds", "euros", "funds", "cash", "sum",
];

/// Next-step wording that moves money by itself ("Click Send").
const MOVES_MONEY: &[&str] = &["send", "transfer", "pay", "wire", "donate", "withdraw"];

/// A number that looks like money by itself: a currency symbol, pence or cents
/// ("12.50") or thousands ("1,250").
fn money_shaped(typed: &str) -> bool {
    let t = typed.trim();
    let decimals = t
        .rsplit_once('.')
        .is_some_and(|(_, d)| d.len() == 2 && d.chars().all(|c| c.is_ascii_digit()));
    t.starts_with(['£', '$', '€', '¥', '₹']) || decimals || t.contains(',')
}

/// Whether going on (`next`, the lowercase wording of the step after typing,
/// or Enter when `enter`) sends `typed` as an amount of money. A bare number is
/// only money with context: a money shape ("£500", "12.50"), typing wording
/// about money ("Type the amount"), or a next step that moves money ("Click
/// Send"). A zip code, year or code, then Enter or Continue, is not.
pub(super) fn sends_amount(typed: &str, typing_wording: &str, next: &str, enter: bool) -> bool {
    let goes_on = enter || any(next, MOVE_ON);
    is_amount(typed)
        && goes_on
        && (money_shaped(typed)
            || any(typing_wording, AMOUNT_WORDS)
            || typing_wording.contains(['£', '$', '€'])
            || any(next, MOVES_MONEY))
}

/// Whether a clause lets someone control the computer ("allow them to control
/// your computer", "let him take control").
pub(super) fn lets_control(clause: &str) -> bool {
    has(clause, "control") && (has(clause, "let") || has(clause, "allow"))
        || has(clause, "full control")
}
