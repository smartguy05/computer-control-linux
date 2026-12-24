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

/// The open text box has the keyboard, whatever window the shell calls focused.
#[test]
fn keys_into_the_open_text_box_are_refused() {
    let mut windows = regions::parse(LIST).unwrap();
    let policy = Policy::new(&[], None).with_own_app(OWN);
    windows[1].focused = true;
    assert!(is_own_refusal(check_keys(
        &windows,
        &policy,
        Instant::now()
    )));
}

/// While the settings window is open the app's own windows are hidden; the
/// overlay is not one, and nobody is asked to show it.
#[test]
fn an_open_private_window_makes_the_overlay_no_hidden_app() {
    let (windows, now) = (regions::parse(LIST).unwrap(), Instant::now());
    let policy = std::sync::Arc::new(Policy::new(&[], None).with_own_app(OWN));
    let _open = policy.private_window();
    assert!(regions::hidden(&windows, &policy, now).is_empty());
    assert!(is_own_refusal(check_point(
        &windows, &policy, 787.0, 128.0, now
    )));
}

/// The extension and the app call it the same.
#[test]
fn the_name_is_the_extensions() {
    let js = include_str!("../../../extension/cclinux-overlay@cclinux.dev/own.js");
    let name = format!("NAME = '{}'", cc_core::privacy::OVERLAY_NAME);
    assert!(js.contains(&name) && js.contains(&format!("APP = '{OWN}'")));
}
