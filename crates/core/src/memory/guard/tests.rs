//! Tests for the memory guard and secret values.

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
