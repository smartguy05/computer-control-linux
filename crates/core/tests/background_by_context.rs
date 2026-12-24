//! `background.by_context`: on by default (the owner, 2026-12-23), off with one
//! line, and described wherever the routing rule is.

use cc_core::config::{Config, Profile, parse, profile_defaults};
use cc_core::session::AgentSettings;
use cc_core::settings::{Kind, Level, entry};

#[test]
fn it_is_on_unless_the_file_says_otherwise() {
    assert!(Config::default().background.by_context);
    assert!(parse("").unwrap().background.by_context);
    let off = parse("[background]\nby_context = false\n").unwrap();
    assert!(!off.background.by_context && off.background.enabled);
}

/// He cannot see either screen, so what is in view is no help to him: he hears
/// the one line and the result either way, and his own pages stay as he left
/// them. The profile leaves it on.
#[test]
fn the_eyes_free_profile_leaves_it_on() {
    let cfg = parse("profile = \"eyes_free\"\n").unwrap();
    assert!(cfg.background.by_context);
    assert!(cfg.background.announce, "the result is heard");
    let table = profile_defaults(Profile::EyesFree);
    assert!(!table.contains_key("background"));
}

/// The config alone never turns the rule on: only the session knows whether
/// there is a back desk.
#[test]
fn the_settings_wait_for_a_back_desk() {
    assert!(!AgentSettings::from(&Config::default()).by_context);
}

#[test]
fn the_settings_window_has_a_plain_switch() {
    let e = entry("background.by_context").expect("described");
    assert_eq!((e.kind, e.level), (Kind::Switch, Level::Basic));
    assert!(e.help.contains("hidden screen"), "{}", e.help);
}

#[test]
fn it_is_documented() {
    for (name, text) in [
        ("ACTIONS.md", include_str!("../../../docs/ACTIONS.md")),
        (
            "ARCHITECTURE.md",
            include_str!("../../../docs/ARCHITECTURE.md"),
        ),
        ("EYES_FREE.md", include_str!("../../../docs/EYES_FREE.md")),
        ("README.md", include_str!("../../../README.md")),
        (
            "config.example.toml",
            include_str!("../../../packaging/config.example.toml"),
        ),
    ] {
        assert!(text.contains("by_context"), "{name}");
    }
}
