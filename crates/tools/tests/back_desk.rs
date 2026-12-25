//! `open_app` and `open` for background tasks: everything opens on the back
//! desk (never on the user's screen), and apps the user has hidden are never
//! opened there, since nothing could blur them.

use cc_core::privacy::Policy;
use cc_core::testing::{BackCall, MockBackDesk, MockLauncher, app_entry};
use cc_core::traits::{BackDesk, Tool};
use cc_tools::apps::{Open, OpenApp, Target};
use cc_tools::handoff::HandOffSink;
use cc_tools::{Platform, background_tools};
use serde_json::json;
use std::sync::Arc;

const CALC: &str = "org.gnome.Calculator.desktop";
const MAIL: &str = "org.gnome.Evolution.desktop";

fn launcher() -> Arc<MockLauncher> {
    Arc::new(MockLauncher {
        running: Some(vec![CALC.into()]),
        raises: true,
        ..MockLauncher::with_apps([
            app_entry(CALC, "Calculator"),
            app_entry(MAIL, "Evolution"),
            app_entry("google-chrome.desktop", "Google Chrome"),
        ])
    })
}

fn back(desk: &Arc<MockBackDesk>) -> Target {
    Target::Back(desk.clone() as Arc<dyn BackDesk>)
}

fn hiding_mail() -> Arc<Policy> {
    Arc::new(Policy::new(&[MAIL.into()], None))
}

#[tokio::test(start_paused = true)]
async fn apps_launch_on_the_back_desk_not_on_the_users_screen() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let tool = OpenApp {
        launcher: l.clone(),
        target: back(&desk),
        hidden: Some(hiding_mail()),
    };
    // Open on the user's screen, but the back desk has its own windows.
    let out = tool.run(json!({"name": "calculator"})).await.unwrap();
    assert_eq!(out.message, "Launched Calculator");
    assert_eq!(desk.calls(), [BackCall::Launch(CALC.into())]);
    assert!(
        l.calls().is_empty(),
        "nothing on the user's screen: {:?}",
        l.calls()
    );
}

/// Its old window may only come to the front, with text still on its line:
/// "Launched X" and nothing else means a new window (`cc_core::action::risk`).
#[tokio::test(start_paused = true)]
async fn an_app_or_page_opened_there_before_is_not_called_new() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let app = OpenApp {
        launcher: l.clone(),
        target: back(&desk),
        hidden: None,
    };
    let args = || json!({"name": "calculator"});
    assert_eq!(
        app.run(args()).await.unwrap().message,
        "Launched Calculator"
    );
    let again = app.run(args()).await.unwrap().message;
    assert!(again.starts_with("Launched Calculator. "), "{again}");
    let page = Open {
        launcher: l,
        target: back(&desk),
    };
    let url = || json!({"target": "https://lwn.net"});
    assert_eq!(
        page.run(url()).await.unwrap().message,
        "Opened https://lwn.net"
    );
    let again = page.run(url()).await.unwrap().message;
    assert!(again.starts_with("Opened https://lwn.net. "), "{again}");
}

#[tokio::test(start_paused = true)]
async fn a_browser_is_launched_there_like_any_app() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let tool = OpenApp {
        launcher: l,
        target: back(&desk),
        hidden: None,
    };
    let out = tool.run(json!({"name": "google chrome"})).await.unwrap();
    assert_eq!(out.message, "Launched Google Chrome");
    assert_eq!(
        desk.calls(),
        [BackCall::Launch("google-chrome.desktop".into())]
    );
}

#[tokio::test(start_paused = true)]
async fn hidden_apps_are_never_opened_on_the_back_desk() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let tool = OpenApp {
        launcher: l.clone(),
        target: back(&desk),
        hidden: Some(hiding_mail()),
    };
    let err = tool.run(json!({"name": "evolution"})).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "tool `open_app` failed: Evolution is hidden by the user and cannot be used in the background"
    );
    assert!(desk.calls().is_empty(), "{:?}", desk.calls());
    assert!(l.calls().is_empty(), "{:?}", l.calls());
}

#[tokio::test(start_paused = true)]
async fn web_pages_open_in_the_back_desks_browser_and_paths_there_too() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let tool = Open {
        launcher: l.clone(),
        target: back(&desk),
    };
    let out = tool
        .run(json!({"target": "https://lwn.net"}))
        .await
        .unwrap();
    assert_eq!(out.message, "Opened https://lwn.net");
    let out = tool.run(json!({"target": "~/Documents"})).await.unwrap();
    assert_eq!(out.message, "Opened ~/Documents");
    assert_eq!(
        desk.calls(),
        [
            BackCall::OpenBrowser(Some("https://lwn.net".into())),
            BackCall::Open("~/Documents".into()),
        ]
    );
    assert!(l.calls().is_empty(), "{:?}", l.calls());
    let err = tool
        .run(json!({"target": "javascript:alert(1)"}))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("only http(s) URLs"), "{err}");
    assert_eq!(desk.calls().len(), 2);
}

/// The back desk gets the path as the model wrote it, so its errors name that
/// path (a trailing slash and an absolute path in home included).
#[tokio::test(start_paused = true)]
async fn paths_reach_the_back_desk_as_written() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let tool = Open {
        launcher: l,
        target: back(&desk),
    };
    let in_home = cc_core::config::expand_home("~/Report.pdf");
    let in_home = in_home.to_str().unwrap();
    tool.run(json!({"target": "~/Documents/"})).await.unwrap();
    tool.run(json!({"target": in_home})).await.unwrap();
    assert_eq!(
        desk.calls(),
        [
            BackCall::Open("~/Documents/".into()),
            BackCall::Open(in_home.into()),
        ]
    );
}

fn sink() -> HandOffSink {
    Arc::new(|_| {})
}

fn tool(tools: &[Arc<dyn Tool>], name: &str) -> Arc<dyn Tool> {
    tools
        .iter()
        .find(|t| t.name() == name)
        .unwrap_or_else(|| panic!("no {name} tool"))
        .clone()
}

/// The registry passes the privacy policy on: the background set's `open_app`
/// refuses hidden apps.
#[tokio::test(start_paused = true)]
async fn the_background_tool_set_keeps_hidden_apps_off_the_back_desk() {
    let (l, desk) = (launcher(), Arc::new(MockBackDesk::default()));
    let platform = Platform {
        launcher: l.clone(),
        index: None,
    };
    let tools = background_tools("", &platform, desk.clone(), sink(), Some(hiding_mail()));
    let open_app = tool(&tools, "open_app");
    assert!(open_app.run(json!({"name": "evolution"})).await.is_err());
    assert!(desk.calls().is_empty(), "{:?}", desk.calls());
    let out = open_app.run(json!({"name": "calculator"})).await.unwrap();
    assert_eq!(out.message, "Launched Calculator");
    assert_eq!(desk.calls(), [BackCall::Launch(CALC.into())]);
    let out = tool(&tools, "open")
        .run(json!({"target": "https://example.com"}))
        .await
        .unwrap();
    assert_eq!(out.message, "Opened https://example.com");
    assert!(l.calls().is_empty(), "{:?}", l.calls());
}
