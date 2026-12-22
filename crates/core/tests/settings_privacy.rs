//! The assistant's own windows (the panel, the settings window): the model's
//! input is refused on them, and while the settings window is open they are
//! hidden like a hidden app that no allowance uncovers, so no screenshot sent
//! to the model shows it readable.

use cc_core::CoreError;
use cc_core::privacy::{
    Area, ListNeed, OWN_WINDOW, Policy, Window, check_keys, check_point, regions,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

const OWN: &str = "dev.cclinux.Assistant";

fn window(app: &str, x: f64, w: f64, focused: bool) -> Window {
    Window {
        app: app.into(),
        name: app.into(),
        area: Area::new(x, 0.0, w, 500.0),
        focused,
    }
}

fn policy(apps: &[&str]) -> Arc<Policy> {
    let apps: Vec<String> = apps.iter().map(|a| a.to_string()).collect();
    Arc::new(Policy::new(&apps, None).with_own_app(OWN))
}

fn is_own_refusal(r: cc_core::Result<()>) -> bool {
    matches!(r, Err(CoreError::Desktop(m)) if m.starts_with("own window:"))
}

#[test]
fn the_own_app_is_named_however_the_shell_spells_it() {
    let p = policy(&[]);
    assert!(p.is_own("dev.cclinux.Assistant.desktop"));
    assert!(p.is_own("DEV.CCLINUX.ASSISTANT"));
    assert!(!p.is_own("org.gnome.TextEditor"));
    assert!(!Policy::new(&[], None).is_own(OWN), "no own app named");
    assert!(OWN_WINDOW.starts_with("own window:"));
}

#[test]
fn input_on_the_panel_is_refused_even_with_nothing_hidden() {
    let p = policy(&[]);
    let now = Instant::now();
    let windows = [
        window("org.gnome.TextEditor", 0.0, 400.0, false),
        window(OWN, 300.0, 400.0, true),
    ];
    assert!(
        is_own_refusal(check_point(&windows, &p, 500.0, 10.0, now)),
        "on the panel"
    );
    assert!(
        check_point(&windows, &p, 350.0, 10.0, now).is_ok(),
        "the editor is above the panel there"
    );
    assert!(check_point(&windows, &p, 100.0, 10.0, now).is_ok());
    assert!(
        is_own_refusal(check_keys(&windows, &p, now)),
        "the panel has the keyboard"
    );
    let editor_focused = [
        window("org.gnome.TextEditor", 0.0, 400.0, true),
        window(OWN, 300.0, 400.0, false),
    ];
    assert!(check_keys(&editor_focused, &p, now).is_ok());
}

#[test]
fn hidden_apps_are_still_refused_as_hidden() {
    let p = policy(&["org.signal.Signal"]);
    let now = Instant::now();
    let windows = [window("org.signal.Signal", 0.0, 400.0, true)];
    assert!(matches!(
        check_point(&windows, &p, 10.0, 10.0, now),
        Err(CoreError::Hidden(_))
    ));
    assert!(matches!(
        check_keys(&windows, &p, now),
        Err(CoreError::Hidden(_))
    ));
}

#[test]
fn while_the_settings_window_is_open_the_own_windows_are_blurred() {
    let p = policy(&[]);
    let now = Instant::now();
    let windows = [
        window(OWN, 0.0, 400.0, true),
        window("org.gnome.TextEditor", 300.0, 400.0, false),
    ];
    assert!(
        !p.is_active(),
        "nothing hidden: screenshots need no window list"
    );
    assert!(
        regions::hidden(&windows, &p, now).is_empty(),
        "the panel shows as before"
    );
    {
        let _open = p.private_window();
        assert!(p.is_active(), "no window list, no screenshot");
        assert!(p.is_hidden(OWN, now));
        let hidden = regions::hidden(&windows, &p, now);
        assert!(!hidden.is_empty() && hidden.iter().all(|h| h.app == OWN));
        // No allowance or "show it" uncovers it.
        p.allow_for(OWN, None, now);
        p.allow_request(0, OWN);
        assert!(p.is_hidden(OWN, now));
        assert!(
            p.snapshot(now).iter().all(|a| a.app != OWN.to_lowercase()),
            "the pill menu never offers to show it"
        );
    }
    assert!(!p.is_active(), "closed: as before");
    assert!(!p.is_hidden(OWN, now + Duration::from_secs(1)));
}

#[test]
fn two_open_guards_keep_it_hidden_until_both_close() {
    let p = policy(&[]);
    let now = Instant::now();
    let a = p.private_window();
    let b = p.private_window();
    drop(a);
    assert!(p.is_hidden(OWN, now));
    drop(b);
    assert!(!p.is_active());
}

#[test]
fn input_asks_for_the_window_list_as_far_as_it_must() {
    assert_eq!(Policy::new(&[], None).input_needs_list(), ListNeed::None);
    let p = policy(&[]);
    assert_eq!(
        p.input_needs_list(),
        ListNeed::Try,
        "keep off the panel when the list can be had"
    );
    let open = p.private_window();
    assert_eq!(
        p.input_needs_list(),
        ListNeed::Must,
        "the settings window is open"
    );
    drop(open);
    assert_eq!(
        policy(&["org.signal.Signal"]).input_needs_list(),
        ListNeed::Must
    );
}

#[test]
fn a_settings_window_of_another_process_hides_the_own_app_too() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let open = Arc::new(AtomicBool::new(false));
    let seen = open.clone();
    let p = Arc::new(
        Policy::new(&[], None)
            .with_own_app(OWN)
            .with_open_elsewhere(Arc::new(move || seen.load(Ordering::SeqCst))),
    );
    let now = Instant::now();
    assert!(!p.is_active() && !p.is_hidden(OWN, now));
    assert!(!p.only_private_open());
    open.store(true, Ordering::SeqCst);
    assert!(p.is_active(), "screenshots need the window list");
    assert!(p.is_hidden(OWN, now), "the own windows are blurred");
    assert_eq!(p.input_needs_list(), ListNeed::Must);
    assert!(p.only_private_open(), "nothing else is hidden");
    let marked = Arc::new(
        Policy::new(&["signal".into()], None)
            .with_own_app(OWN)
            .with_open_elsewhere(Arc::new(|| true)),
    );
    assert!(!marked.only_private_open(), "apps are hidden as well");
}

#[test]
fn only_private_open_follows_this_process_window_too() {
    let p = policy(&[]);
    assert!(!p.only_private_open());
    let _open = p.private_window();
    assert!(p.only_private_open());
}
