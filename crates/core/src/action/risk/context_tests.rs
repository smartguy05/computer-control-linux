//! Tests for the context rules of [`super::risk_level`]: looking at payments and
//! purchases is not paying, committing is, and a card form makes its submit High.

use super::{Danger, Risk, danger, risk_level};
use crate::action::Action;

fn a(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn click(message: &str) -> Action {
    let mut c = a(r#"{"action":"click","x":0.5,"y":0.5}"#);
    c.message = Some(message.into());
    c
}

fn level(message: &str) -> Risk {
    risk_level(&click(message), None)
}

fn typed(text: &str, message: &str) -> Action {
    let mut t = a(r#"{"action":"type","text":""}"#);
    t.text = Some(text.into());
    t.message = Some(message.into());
    t
}

#[test]
fn looking_at_payments_and_purchases_is_normal() {
    for m in [
        "Open payment",
        "Open the payment page",
        "View payment",
        "View your purchase",
        "Show my payment",
        "Go to Payment",
        "Go to the purchase you made",
        "See purchase",
        "Find the payment from March",
        "Track purchase",
        "Sort purchases",
        "View orders",
        "Show payments",
        "Open payment settings",
    ] {
        assert_eq!(level(m), Risk::Normal, "{m}");
    }
}

#[test]
fn committing_is_high_even_after_a_looking_verb() {
    for m in [
        "Place order",
        "Pay now",
        "Complete purchase",
        "Check out",
        "Checkout",
        "Subscribe",
        "Donate",
        "Start free trial",
        "Confirm and pay",
        "Book now",
        "Place bid",
        "Confirm payment",
        "Submit payment",
        "Open checkout and pay",
        "Show more, then Buy now",
        "View basket and check out",
        "Go to checkout",
    ] {
        assert_eq!(level(m), Risk::High, "{m}");
    }
}

#[test]
fn submitting_a_card_form_is_high() {
    let enter = a(r#"{"action":"key","text":"return"}"#);
    for (text, message) in [
        ("123", "Type the CVV"),
        ("12/28", "Type the expiry date"),
        ("John Smith", "Type the name on the card"),
        ("123", "Type the security code"),
    ] {
        let t = typed(text, message);
        assert_eq!(
            danger(&enter, Some(&t)),
            Some(Danger::Payment),
            "{message} then Enter"
        );
        for next in ["Click Submit", "Click Continue", "Click Next", "Click Pay"] {
            assert_eq!(
                risk_level(&click(next), Some(&t)),
                Risk::High,
                "{message} then {next}"
            );
        }
    }
    // Typing elsewhere, then going on, stays Normal.
    let note = typed("hello", "Type the subject");
    assert_eq!(risk_level(&enter, Some(&note)), Risk::Normal);
    assert_eq!(risk_level(&click("Click Next"), Some(&note)), Risk::Normal);
    // A card form does not make an unrelated click High.
    let cvv = typed("123", "Type the CVV");
    assert_eq!(risk_level(&click("Click Help"), Some(&cvv)), Risk::Normal);
}

#[test]
fn opening_a_downloaded_program_is_high() {
    for m in [
        "Open the downloaded program",
        "Open the downloaded installer",
        "Run the downloaded app",
        "Click Run",
        "Click Yes on the User Account Control prompt",
    ] {
        assert_eq!(level(m), Risk::High, "{m}");
    }
    for m in ["Open the downloaded PDF", "Run the spell check"] {
        assert_eq!(level(m), Risk::Normal, "{m}");
    }
}
