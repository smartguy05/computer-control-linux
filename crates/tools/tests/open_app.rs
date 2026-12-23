//! `open_app` and `open` on the user's own desktop, against a mock launcher:
//! no desktop, `gio` or overlay needed.

use cc_core::testing::{LaunchCall, MockLauncher, app_entry};
use cc_core::traits::{AppEntry, Tool};
use cc_tools::apps::{Open, OpenApp, Target};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

const CALC: &str = "org.gnome.Calculator.desktop";

fn apps() -> Vec<AppEntry> {
    vec![
        AppEntry {
            keywords: vec!["math".into(), "arithmetic".into()],
            ..app_entry(CALC, "Calculator")
        },
        AppEntry {
            generic_name: Some("Web Browser".into()),
            ..app_entry("firefox.desktop", "Firefox Web Browser")
        },
    ]
}

/// A launcher where the apps in `running` have a window and new windows are
/// raised when `raises`.
fn launcher(running: Option<&[&str]>, raises: bool) -> Arc<MockLauncher> {
    Arc::new(MockLauncher {
        running: running.map(|r| r.iter().map(|s| s.to_string()).collect()),
        raises,
        ..MockLauncher::with_apps(apps())
    })
}

fn open_app(l: &Arc<MockLauncher>) -> OpenApp {
    OpenApp {
        launcher: l.clone(),
        target: Target::Main,
        hidden: None,
    }
}

#[tokio::test(start_paused = true)]
async fn finds_and_launches_an_app_that_is_not_open() {
    let l = launcher(Some(&[]), true);
    let out = open_app(&l)
        .run(json!({"name": "calculator"}))
        .await
        .unwrap();
    assert_eq!(out.message, "Launched Calculator");
    assert!(out.files.is_empty() && !out.finish);
    assert_eq!(
        l.calls(),
        [
            LaunchCall::Activate(CALC.into()),
            LaunchCall::FocusNext,
            LaunchCall::Launch(CALC.into())
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn brings_forward_an_app_that_is_already_open_instead_of_launching_it() {
    let l = launcher(Some(&[CALC]), true);
    let out = open_app(&l)
        .run(json!({"name": "Calculator"}))
        .await
        .unwrap();
    assert_eq!(
        out.message,
        "Switched to Calculator, which was already open"
    );
    assert_eq!(l.calls(), [LaunchCall::Activate(CALC.into())]);
}

#[tokio::test(start_paused = true)]
async fn without_the_overlay_it_launches_and_says_how_to_switch() {
    let l = launcher(None, false);
    let out = open_app(&l)
        .run(json!({"name": "calculator"}))
        .await
        .unwrap();
    assert_eq!(
        out.message,
        "Launched Calculator. If it was already open its window may stay behind: \
         press super, type its name and press return to switch to it."
    );
    assert!(l.calls().contains(&LaunchCall::Launch(CALC.into())));
}

/// It cannot say whether the app is open: the window that comes up may be an old
/// one, so it is not called new.
#[tokio::test(start_paused = true)]
async fn a_launch_that_may_raise_an_old_window_says_so() {
    let out = open_app(&launcher(None, true))
        .run(json!({"name": "calculator"}))
        .await
        .unwrap();
    assert!(
        out.message.starts_with("Launched Calculator. "),
        "{}",
        out.message
    );
}

#[tokio::test(start_paused = true)]
async fn opening_says_when_the_window_may_stay_behind() {
    let out = open(&launcher(None, false))
        .run(json!({"target": "https://example.com"}))
        .await
        .unwrap();
    assert!(
        out.message.starts_with("Opened https://example.com. "),
        "{}",
        out.message
    );
    assert!(out.message.contains("behind"), "{}", out.message);
}

#[tokio::test(start_paused = true)]
async fn matches_spoken_words_like_before() {
    let l = launcher(Some(&[]), true);
    let out = open_app(&l)
        .run(json!({"name": "web browser"}))
        .await
        .unwrap();
    assert_eq!(out.message, "Launched Firefox Web Browser");
    let out = open_app(&l).run(json!({"name": "math"})).await.unwrap();
    assert_eq!(out.message, "Launched Calculator");
}

#[tokio::test(start_paused = true)]
async fn an_unknown_app_or_no_name_is_an_error_and_launches_nothing() {
    let l = launcher(Some(&[]), true);
    let err = open_app(&l).run(json!({"name": "gimp"})).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "tool `open_app` failed: no installed app matches `gimp`"
    );
    let err = open_app(&l).run(json!({})).await.unwrap_err();
    assert_eq!(err.to_string(), "tool `open_app` failed: missing name");
    assert!(l.calls().is_empty(), "{:?}", l.calls());
}

#[tokio::test(start_paused = true)]
async fn a_failed_launch_is_an_error() {
    let l = Arc::new(MockLauncher {
        running: Some(vec![]),
        fail: true,
        ..MockLauncher::with_apps(apps())
    });
    assert!(
        open_app(&l)
            .run(json!({"name": "calculator"}))
            .await
            .is_err()
    );
}

fn open(l: &Arc<MockLauncher>) -> Open {
    Open {
        launcher: l.clone(),
        target: Target::Main,
    }
}

#[tokio::test(start_paused = true)]
async fn opens_links_and_home_paths_with_the_default_app() {
    let l = launcher(None, true);
    let out = open(&l)
        .run(json!({"target": "https://example.com"}))
        .await
        .unwrap();
    assert_eq!(out.message, "Opened https://example.com");
    let out = open(&l)
        .run(json!({"target": "~/Documents"}))
        .await
        .unwrap();
    assert_eq!(out.message, "Opened ~/Documents");
    assert_eq!(
        l.calls(),
        [
            LaunchCall::FocusNext,
            LaunchCall::Open(PathBuf::from("https://example.com")),
            LaunchCall::FocusNext,
            LaunchCall::Open(cc_core::config::expand_home("~/Documents")),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn refuses_other_schemes_and_relative_paths_before_opening_anything() {
    let l = launcher(None, true);
    for target in ["javascript:alert(1)", "file:///etc/passwd", "Documents"] {
        let err = open(&l).run(json!({ "target": target })).await.unwrap_err();
        assert_eq!(
            err.to_string(),
            "tool `open` failed: only http(s) URLs and absolute or ~/ paths are allowed"
        );
    }
    let err = open(&l).run(json!({})).await.unwrap_err();
    assert_eq!(err.to_string(), "tool `open` failed: missing target");
    assert!(l.calls().is_empty(), "{:?}", l.calls());
}

#[tokio::test(start_paused = true)]
async fn never_opens_the_config_folder_on_either_desktop() {
    // The settings are the user's: the model may not open the config file,
    // its backups or its folder to read or edit them.
    let dir = cc_core::config::config_dir().unwrap();
    let desk = Arc::new(cc_core::testing::MockBackDesk::default());
    let back: Arc<dyn cc_core::traits::BackDesk> = desk.clone();
    let l = launcher(None, true);
    for target in [
        dir.display().to_string(),
        dir.join("config.toml").display().to_string(),
        dir.join("config.toml.20261221-101500.bak")
            .display()
            .to_string(),
        dir.join("..")
            .join(dir.file_name().unwrap())
            .join("config.toml")
            .display()
            .to_string(),
    ] {
        for tool in [
            open(&l),
            Open {
                launcher: l.clone(),
                target: Target::Back(back.clone()),
            },
        ] {
            let err = tool.run(json!({ "target": target })).await.unwrap_err();
            assert!(err.to_string().contains("settings"), "{target}: {err}");
        }
    }
    assert!(l.calls().is_empty(), "{:?}", l.calls());
    assert!(desk.calls().is_empty(), "{:?}", desk.calls());
}

#[tokio::test(start_paused = true)]
async fn a_failed_open_is_an_error() {
    let l = Arc::new(MockLauncher {
        fail: true,
        ..MockLauncher::default()
    });
    assert!(open(&l).run(json!({"target": "/tmp"})).await.is_err());
}

#[test]
fn on_the_users_desktop_they_need_the_screen_and_on_the_back_desk_not() {
    // While the screen cannot be seen (the PC is locked) the agent does not
    // run a tool that needs it: nothing is launched behind the lock.
    let l = launcher(Some(&[]), true);
    assert!(open_app(&l).needs_screen());
    let open = Open {
        launcher: l.clone(),
        target: Target::Main,
    };
    assert!(open.needs_screen());
    let back: Arc<dyn cc_core::traits::BackDesk> =
        Arc::new(cc_core::testing::MockBackDesk::default());
    let open_back = Open {
        launcher: l.clone(),
        target: Target::Back(back.clone()),
    };
    assert!(!open_back.needs_screen());
    let app_back = OpenApp {
        target: Target::Back(back),
        ..open_app(&l)
    };
    assert!(!app_back.needs_screen());
}
