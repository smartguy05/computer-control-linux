//! `hand_off` against a mock back desk: it fills in the page the browser shows
//! and a last screenshot, then gives the result to the sink and ends the task.

use cc_core::testing::{BackCall, MockBackDesk};
use cc_core::traits::Tool;
use cc_tools::handoff::{HandOff, HandOffSink, HandOffTool};
use serde_json::json;
use std::sync::{Arc, Mutex};

fn tool(desk: &Arc<MockBackDesk>) -> (HandOffTool, Arc<Mutex<Vec<HandOff>>>) {
    let got = Arc::new(Mutex::new(Vec::new()));
    let sink: HandOffSink = {
        let got = got.clone();
        Arc::new(move |h| got.lock().unwrap().push(h))
    };
    let tool = HandOffTool {
        desk: desk.clone(),
        sink,
    };
    (tool, got)
}

#[tokio::test]
async fn reads_the_page_the_back_desks_browser_shows() {
    let desk = Arc::new(MockBackDesk::showing("https://lwn.net/a"));
    let (tool, got) = tool(&desk);
    let out = tool
        .run(json!({"summary": "The top story is about the kernel."}))
        .await
        .unwrap();
    assert_eq!(out.message, "The top story is about the kernel.");
    assert!(out.finish);
    assert!(out.files.is_empty());
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].url.as_deref(), Some("https://lwn.net/a"));
    assert_eq!(
        got[0].screenshot.as_deref(),
        Some(&[0xFF, 0xD8, 0xFF, 0xD9][..])
    );
    assert!(got[0].title.starts_with("The top story"));
}

#[tokio::test]
async fn the_models_own_link_wins_over_the_browser() {
    let desk = Arc::new(MockBackDesk::showing("https://lwn.net/a"));
    let (tool, got) = tool(&desk);
    tool.run(json!({"summary": "s", "url": "https://kernel.org"}))
        .await
        .unwrap();
    assert_eq!(
        got.lock().unwrap()[0].url.as_deref(),
        Some("https://kernel.org")
    );
    assert!(!desk.calls().contains(&BackCall::CurrentUrl));
}

#[tokio::test]
async fn no_page_when_the_browser_shows_none() {
    let desk = Arc::new(MockBackDesk::default());
    let (tool, got) = tool(&desk);
    tool.run(json!({"summary": "s"})).await.unwrap();
    assert_eq!(got.lock().unwrap()[0].url, None);
}

#[tokio::test]
async fn bad_arguments_hand_nothing_off() {
    let desk = Arc::new(MockBackDesk::showing("https://lwn.net/a"));
    let (tool, got) = tool(&desk);
    assert!(tool.run(json!({"summary": " "})).await.is_err());
    assert!(got.lock().unwrap().is_empty());
}
