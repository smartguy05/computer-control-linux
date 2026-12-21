//! Tests for payment card detection: an issuer prefix, a matching length and the
//! Luhn check, wherever the number sits among other digits.

use super::{Secret, redact, secret_value};

#[test]
fn every_issuer_is_found() {
    for card in [
        "4111111111111111",    // Visa 16
        "4222222222222",       // Visa 13
        "4111111111111111110", // Visa 19
        "5555555555554444",    // Mastercard 51-55
        "2223003122003222",    // Mastercard 2221-2720
        "378282246310005",     // Amex 37
        "6011111111111117",    // Discover
        "3530111333300000",    // JCB
        "36227206271667",      // Diners
        "6200000000000005",    // UnionPay
    ] {
        assert_eq!(secret_value(card), Some(Secret::Card), "{card}");
    }
}

#[test]
fn luhn_alone_is_not_a_card() {
    for s in [
        // IMEIs pass the Luhn check by design.
        "490154203237518",
        "IMEI 356938035643809",
        // A Luhn-valid Amazon order number.
        "112-1234567-1234565",
        // Luhn-valid, but no issuer starts so.
        "1234567890000007",
        "860000000000009",
        "9900000000000002",
        // An issuer prefix with the wrong length for it.
        "411111111111116",
        "3411111111111110",
        "511111111111115",
    ] {
        assert_eq!(secret_value(s), None, "{s}");
        assert_eq!(redact(s), s, "{s}");
    }
}

#[test]
fn a_card_is_found_when_an_expiry_or_cvv_follows() {
    for s in [
        "4111 1111 1111 1111 12/28",
        "4111 1111 1111 1111 12 28 123",
        "4111 1111 1111 1111 - 123",
        "4111111111111111 123",
        "exp 12/28 4111 1111 1111 1111",
        "07700 900123 4111 1111 1111 1111",
        "4111\t1111\t1111\t1111",
        "4111\n1111\n1111\n1111",
    ] {
        assert_eq!(secret_value(s), Some(Secret::Card), "{s:?}");
        let safe = redact(s);
        assert!(!safe.contains("4111"), "{s:?} -> {safe:?}");
        assert_eq!(secret_value(&safe), None, "{s:?} -> {safe:?}");
    }
    assert_eq!(
        redact("4111 1111 1111 1111 12/28"),
        "a payment card number 12/28"
    );
}

#[test]
fn keys_are_redacted_after_any_whitespace() {
    for s in [
        "My key is\nsk-proj-abcdefgh12345678",
        "key\tsk-proj-abcdefgh12345678",
        "key\r\nsk-proj-abcdefgh12345678\tnow",
        "key\u{a0}sk-proj-abcdefgh12345678",
    ] {
        assert!(secret_value(s).is_some(), "{s:?}");
        let safe = redact(s);
        assert!(!safe.contains("sk-proj"), "{s:?} -> {safe:?}");
    }
    // Separators are kept as they were.
    assert_eq!(
        redact("key\tsk-proj-abcdefgh12345678\nnow"),
        "key\tan access key\nnow"
    );
}

/// A small xorshift generator, so the cases are the same on every run.
fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn redacted_text_never_holds_a_secret() {
    let parts = [
        "4111 1111 1111 1111",
        "4111111111111111",
        "5555-5555-5555-4444",
        "sk-proj-abcdefgh12345678",
        "123-45-6789",
        "12/28",
        "123",
        "07700 900123",
        " ",
        "\n",
        "\t",
        "-",
        "card",
        "é",
        "🙂",
        ".",
    ];
    let mut state = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..4000 {
        let n = 1 + (next(&mut state) % 7) as usize;
        let text: String = (0..n)
            .map(|_| parts[(next(&mut state) % parts.len() as u64) as usize])
            .collect();
        let safe = redact(&text);
        assert_eq!(secret_value(&safe), None, "{text:?} -> {safe:?}");
    }
}

#[test]
fn contact_details_typed_together_are_not_a_card() {
    for s in [
        "602-555-1236 85001-1234",
        "602-555-1236\n85001-1234",
        "tel 602-555-1236 85001-1234",
        "(602) 555-1236 85001-1234",
        "602 555 1236 85001 1234",
        "6025551236 85001",
        "07700 900123 SW1A 1AA",
    ] {
        assert_eq!(secret_value(s), None, "{s:?}");
        assert_eq!(redact(s), s, "{s:?}");
    }
}

#[test]
fn only_card_shaped_groups_are_joined() {
    for s in [
        "4111 1111 1111 1111",
        "4111-1111-1111-1111",
        "3782 822463 10005",       // Amex 4-6-5
        "3622 720627 1667",        // Diners 4-6-4
        "4222 2222 2222 2",        // Visa 13 as 4-4-4-1
        "4111 1111 1111 1111 110", // Visa 19 as 4-4-4-4-3
    ] {
        assert_eq!(secret_value(s), Some(Secret::Card), "{s:?}");
    }
    // Groups no card is printed in are not joined into one.
    for s in [
        "41 11 11 11 11 11 11 11",
        "411 111 111 111 1111",
        "41111 11111 111111",
    ] {
        assert_eq!(secret_value(s), None, "{s:?}");
    }
}
