//! The pill, its chip and the cards are the shell's, not windows: the overlay
//! extension lists them with the windows, as the app's own and top-most
//! (`extension/…/own.js`), so the model's input on them is refused as on the
//! panel. On 2026-12-24 the model pressed a card's Stop: the window list did
//! not hold the card, so the click was let through.

use cc_core::CoreError;
use cc_core::privacy::{Policy, check_keys, check_point, regions};
use std::time::Instant;

const OWN: &str = "dev.cclinux.Assistant";
/// A card and the pill over a browser, and Signal in the corner behind the pill.
const LIST: &str = r#"[
    {"app":"dev.cclinux.Assistant","name":"Assistant overlay","x":700,"y":80,"w":400,"h":160,"focused":false},
    {"app":"dev.cclinux.Assistant","name":"Assistant overlay","x":100,"y":0,"w":200,"h":40,"focused":false},
    {"app":"signal.desktop","name":"Signal","x":0,"y":0,"w":600,"h":400,"focused":false},
    {"app":"google-chrome.desktop","name":"Chrome","x":0,"y":0,"w":1920,"h":1080,"focused":true}
]"#;

fn is_own_refusal(r: cc_core::Result<()>) -> bool {
    matches!(r, Err(CoreError::Desktop(m)) if m.starts_with("own window:"))
}

#[test]
fn input_on_a_card_or_the_pill_is_refused_and_beside_it_is_not() {
    let (windows, now) = (regions::parse(LIST).unwrap(), Instant::now());
    let policy = Policy::new(&[], None).with_own_app(OWN);
    for (x, y) in [(787.0, 128.0), (701.0, 81.0), (150.0, 20.0)] {
        assert!(is_own_refusal(check_point(&windows, &policy, x, y, now)));
    }
    assert!(check_point(&windows, &policy, 1200.0, 500.0, now).is_ok());
    assert!(
        check_keys(&windows, &policy, now).is_ok(),
        "Chrome has them"
    );
}

/// The pill is see-through and has round corners: a hidden app stays blurred
/// under it.
#[test]
fn the_overlay_never_uncovers_a_hidden_app() {
    let (windows, now) = (regions::parse(LIST).unwrap(), Instant::now());
    let policy = Policy::new(&["signal".into()], None).with_own_app(OWN);
    let hidden = regions::hidden(&windows, &policy, now);
    assert_eq!(regions::blocks(150.0, 20.0, &hidden), Some("Signal"));
}

/// Input there is the overlay's: he is never asked to show the app below it.
#[test]
fn a_click_on_the_pill_over_a_hidden_app_is_the_pills() {
    let (windows, now) = (regions::parse(LIST).unwrap(), Instant::now());
    let policy = Policy::new(&["signal".into()], None).with_own_app(OWN);
    assert!(is_own_refusal(check_point(
        &windows, &policy, 150.0, 20.0, now
    )));
    let below = check_point(&windows, &policy, 50.0, 300.0, now);
    assert!(matches!(below, Err(CoreError::Hidden(_))));
}
