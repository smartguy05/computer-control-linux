//! The word lists behind the money dangers: buying, paying and moving money.
//! Matched with [`super::words`]'s whole-word helpers.

/// Buying something. The word "order" is judged by `commit::orders` ("Click
/// Order" is High, "sort order" is not) and "check out" by
/// `commit::checks_out`; the nouns ("purchase", "purchases") do not count in a
/// clause that only looks ("View purchases").
pub(super) const PURCHASE: &[&str] = &[
    "buy",
    "buying",
    "purchase",
    "purchases",
    "purchasing",
    "checkout",
    "place order",
    "place an order",
    "place your order",
    "order now",
    "order it",
    "order this",
    "order one",
    "complete order",
    "complete your order",
    "submit order",
    "submit your order",
    "confirm order",
    "confirm your order",
    "donate",
    "donating",
    "donation",
    "subscribe",
    "subscribing",
    "place bid",
    "place a bid",
    "bid now",
    "add a tip",
    "add tip",
    "leave a tip",
    "free trial",
    "upgrade to",
    "upgrade now",
    "upgrade your plan",
    "renew",
    "book now",
    "book it",
    "book this",
    "confirm booking",
    "confirm your booking",
    "complete booking",
    "complete your booking",
    "confirm reservation",
    "complete reservation",
    "confirm bid",
    "confirm your bid",
    "submit bid",
    "submit your bid",
    "start trial",
    "start your trial",
    "try free",
    "try it free",
    "try for free",
    "give now",
    "give today",
    "give monthly",
    "tip the",
    "tip your",
    "give a tip",
    "send a tip",
    "reserve",
    "rent",
];

/// Wording that puts money into or takes it out of an account by itself.
pub(super) const FUNDS: &[&str] = &[
    "top up",
    "top-up",
    "add funds",
    "add money",
    "add cash",
    "add credit",
    "load money",
    "load funds",
];

/// Bare buttons that move money ("Click Sell").
pub(super) const MONEY_BUTTONS: &[&str] = &["sell", "swap", "withdraw", "convert"];

/// Paying for something.
pub(super) const PAYMENT: &[&str] = &[
    "pay",
    "paying",
    "payment",
    "payments",
    "pay now",
    "make a payment",
];

/// Nouns that name a payment or purchase rather than making one: they do not
/// count in a clause that only goes somewhere or looks ("View payments").
pub(super) const PAGE_NOUNS: &[&str] = &["payment", "payments", "purchase", "purchases"];

/// Verbs that move money when an amount or the word money goes with them.
pub(super) const MONEY_VERBS: &[&str] = &[
    "send",
    "sending",
    "transfer",
    "transferring",
    "wire",
    "wiring",
    "sell",
    "selling",
    "swap",
    "convert",
    "exchange",
    "withdraw",
];

/// Verbs that move money on their own, unless the wording is about files.
pub(super) const TRANSFER: &[&str] = &[
    "transfer",
    "transferring",
    "wire",
    "wiring",
    "withdraw",
    "withdrawal",
];

/// Things that are transferred without money moving.
pub(super) const NOT_MONEY: &[&str] = &[
    "file",
    "files",
    "photo",
    "photos",
    "picture",
    "pictures",
    "data",
    "folder",
    "contacts",
    "music",
    "videos",
    "video",
    "documents",
    "call",
    "phone",
];

/// Wording that goes on to the next screen, after an amount was typed.
pub(super) const MOVE_ON: &[&str] = &[
    "send", "transfer", "confirm", "continue", "next", "submit", "pay", "ok", "okay", "proceed",
];

/// Words that name money.
pub(super) const MONEY: &[&str] = &[
    "money",
    "funds",
    "cash",
    "pounds",
    "dollars",
    "euros",
    "quid",
    "bitcoin",
    "btc",
    "ethereum",
    "crypto",
    "gift card",
    "gift cards",
    "zelle",
    "venmo",
    "cash app",
    "paypal",
];

/// Currency symbols that start an amount ("£42.50").
const CURRENCY: &[char] = &['£', '$', '€', '¥', '₹'];

/// An amount of money: a currency symbol right before a digit.
pub(super) fn has_amount(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if CURRENCY.contains(&c) && chars.peek().is_some_and(char::is_ascii_digit) {
            return true;
        }
    }
    false
}

/// Typed text that is only an amount of money: digits with an optional
/// currency symbol, thousands commas and decimals ("500", "£1,250.00").
pub(super) fn is_amount(typed: &str) -> bool {
    let t = typed.trim();
    let t = t.strip_prefix(CURRENCY).unwrap_or(t).trim_start();
    t.chars().next().is_some_and(|c| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}
