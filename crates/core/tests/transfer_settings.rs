//! `background.tell_when_done` and `background.stall_minutes`: on, five minutes,
//! described in plain words, and documented.

use cc_core::config::{Config, Profile, parse, profile_defaults};
use cc_core::settings::{Kind, Level, entry};

fn background(cfg: &Config) -> toml::Table {
    let all = toml::Table::try_from(cfg.clone()).unwrap();
    all["background"].as_table().unwrap().clone()
}

#[test]
fn he_is_told_unless_the_file_says_otherwise() {
    let table = background(&Config::default());
    assert_eq!(
        table.get("tell_when_done").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        table.get("stall_minutes").and_then(|v| v.as_integer()),
        Some(5)
    );
    let off = parse("[background]\ntell_when_done = false\nstall_minutes = 30\n").unwrap();
    let table = background(&off);
    assert_eq!(
        table.get("tell_when_done").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        table.get("stall_minutes").and_then(|v| v.as_integer()),
        Some(30)
    );
}

#[test]
fn the_eyes_free_profile_leaves_it_on() {
    let table = background(&parse("profile = \"eyes_free\"\n").unwrap());
    assert_eq!(
        table.get("tell_when_done").and_then(|v| v.as_bool()),
        Some(true)
    );
    assert!(!profile_defaults(Profile::EyesFree).contains_key("background"));
}

#[test]
fn the_settings_window_has_both() {
    let e = entry("background.tell_when_done").expect("the switch is described");
    assert_eq!((e.kind, e.level), (Kind::Switch, Level::Basic));
    assert!(e.help.contains("download"), "{}", e.help);
    let e = entry("background.stall_minutes").expect("the time is described");
    assert_eq!(e.level, Level::Advanced);
    assert!(e.help.contains("minutes"), "{}", e.help);
}

#[test]
fn it_is_documented() {
    for (name, text, needs) in [
        (
            "ACTIONS.md",
            include_str!("../../../docs/ACTIONS.md"),
            vec!["`wait_for`", "`saves_to`"],
        ),
        (
            "ARCHITECTURE.md",
            include_str!("../../../docs/ARCHITECTURE.md"),
            vec!["FolderWatcher", "tell_when_done"],
        ),
        (
            "EYES_FREE.md",
            include_str!("../../../docs/EYES_FREE.md"),
            vec!["tell_when_done"],
        ),
        (
            "TROUBLESHOOTING.md",
            include_str!("../../../docs/TROUBLESHOOTING.md"),
            vec!["stall_minutes"],
        ),
        (
            "README.md",
            include_str!("../../../README.md"),
            vec!["tell_when_done"],
        ),
        (
            "config.example.toml",
            include_str!("../../../packaging/config.example.toml"),
            vec!["tell_when_done", "stall_minutes"],
        ),
    ] {
        for word in needs {
            assert!(text.contains(word), "{name}: no {word}");
        }
    }
}
