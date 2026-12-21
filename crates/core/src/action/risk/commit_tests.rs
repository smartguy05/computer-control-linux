//! Tests for the second review of [`super::risk_level`]: more ways to commit
//! money, wipe data, install or hand over control, and the false alarms of a
//! typed number or "check out" fixed by context rather than by dropping words.

use super::{Danger, Risk, danger, risk_level, risky_review};
use crate::action::Action;

fn a(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn click(message: &str) -> Action {
    let mut c = a(r#"{"action":"click","x":0.5,"y":0.5}"#);
    c.message = Some(message.into());
    c
}

fn typed(text: &str, message: &str) -> Action {
    let mut t = a(r#"{"action":"type","text":"x"}"#);
    t.text = Some(text.into());
    if !message.is_empty() {
        t.message = Some(message.into());
    }
    t
}

/// Every message is High, and reviewed under `confirm = "risky"`.
fn high(messages: &[&str]) {
    for m in messages {
        assert_eq!(risk_level(&click(m), None), Risk::High, "{m}");
        assert!(risky_review(&click(m), None).is_some(), "{m}");
    }
}

fn normal(messages: &[&str]) {
    for m in messages {
        assert_eq!(risk_level(&click(m), None), Risk::Normal, "{m}");
    }
}

#[test]
fn more_ways_to_move_money_are_high() {
    high(&[
        "Click Confirm bid",
        "Click Submit bid",
        "Click Confirm booking",
        "Click Complete booking",
        "Book it",
        "Click Top up",
        "Click Top-up",
        "Click Add funds",
        "Click Add money",
        "Click Withdraw funds",
        "Click Withdraw",
        "Click Sell bitcoin",
        "Click Sell",
        "Click Swap",
        "Convert to bitcoin",
        "Click Tip the driver",
        "Click Start trial",
        "Click Try free for 30 days",
        "Click Give now",
        "Click Send gift card",
        "Click Send with Zelle",
        "Send with Venmo",
        "Send with Cash App",
    ]);
    // Money words alone, or swapping things that are not money, stay Normal.
    normal(&[
        "Swap languages",
        "Convert the document to PDF",
        "Open the gift card balance page",
        "Read the tip of the day",
        "Open the book",
    ]);
}

#[test]
fn wiping_data_is_high() {
    high(&[
        "Click Wipe the drive",
        "Click Clear data",
        "Click Clear all data",
        "Click Reset",
        "Click Remove everything",
        "Click Erase disk",
        "Click Delete volume",
        "Click Delete partition",
        "Click Format",
        "Reset the phone",
        "Reset settings",
    ]);
    normal(&["Clear the search box", "Remove the bold", "Reset zoom"]);
}

#[test]
fn extensions_flagged_downloads_and_handing_over_control_are_high() {
    high(&[
        "Click Add to Chrome",
        "Click Add to Firefox",
        "Click Add extension",
        "Click Keep anyway",
        "Click Run setup",
        "Open the setup file",
        "Click Allow to let them control your computer",
        "Click Take full control",
        "Click Accept the remote session",
        "Click Share screen",
        "Click Share your screen",
        "Click Share my screen",
    ]);
    normal(&["Click Add to basket", "Open the control panel"]);
}

#[test]
fn a_typed_number_is_an_amount_only_with_money_context() {
    let enter = a(r#"{"action":"key","text":"return"}"#);
    // A zip code, year or code, then Enter or Continue: not money.
    for (text, message) in [
        ("12345", "Type the zip code"),
        ("2024", "Type the year"),
        ("123456", "Type the code"),
        ("3", "Type the quantity"),
    ] {
        let t = typed(text, message);
        assert_eq!(
            risk_level(&enter, Some(&t)),
            Risk::Normal,
            "{message} Enter"
        );
        assert_eq!(
            risk_level(&click("Click Continue"), Some(&t)),
            Risk::Normal,
            "{message} Continue"
        );
    }
    // With money context, going on is sending it.
    for (text, message) in [
        ("500", "Type the amount"),
        ("250", "Type how much to send"),
        ("£500", ""),
        ("12.50", ""),
        ("1,250", ""),
        ("40", "Type the amount in dollars"),
    ] {
        let t = typed(text, message);
        assert_eq!(
            danger(&enter, Some(&t)),
            Some(Danger::Money),
            "{text} {message} Enter"
        );
        assert_eq!(
            risk_level(&click("Click Continue"), Some(&t)),
            Risk::High,
            "{text} {message} Continue"
        );
    }
    // A bare number, then a button that moves money, is still High.
    let bare = typed("500", "");
    for next in ["Click Send", "Click Transfer", "Click Pay"] {
        assert_eq!(risk_level(&click(next), Some(&bare)), Risk::High, "{next}");
    }
}

#[test]
fn check_out_is_a_purchase_only_at_the_basket() {
    high(&[
        "Check out",
        "Click Check out now",
        "Check out with PayPal",
        "Proceed to check out",
        "Check out your basket",
        "Check out cart",
    ]);
    normal(&["Click Check out this video", "Check out the news"]);
}

#[test]
fn order_payments_and_purchases_commit_unless_only_looked_at() {
    high(&[
        "Click Order",
        "Click the Order button",
        "Press Order",
        "Submit payments",
        "Make payments",
        "Confirm purchases",
        "Order",
    ]);
    normal(&[
        "Open your orders",
        "View payments",
        "Change the sort order",
        "Sort by order date",
        "Track your order",
        "Open order details",
        "Check the order status",
        "Click Order history",
        "Open the Payments folder",
        "Open Purchases",
        "Change the order of the slides",
    ]);
}
