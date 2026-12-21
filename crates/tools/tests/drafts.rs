//! `draft_email` saves an unsent `.eml` and opens it with the default mail app
//! through the launcher. Nothing is ever sent.

use cc_core::testing::{LaunchCall, MockLauncher};
use cc_core::traits::Tool;
use cc_tools::drafts::DraftEmail;
use serde_json::json;
use std::sync::Arc;

fn args() -> serde_json::Value {
    json!({"to": "a@b.com", "subject": "Q3 chart", "body": "Here it is."})
}

#[tokio::test]
async fn saves_the_draft_and_opens_the_saved_file() {
    let dir = tempfile::tempdir().unwrap();
    let l = Arc::new(MockLauncher::default());
    let tool = DraftEmail {
        dir: dir.path().into(),
        launcher: l.clone(),
    };
    let out = tool.run(args()).await.unwrap();
    let [path] = &out.files[..] else {
        panic!("one file: {:?}", out.files)
    };
    assert!(path.starts_with(dir.path()));
    assert_eq!(path.extension().unwrap(), "eml");
    assert!(path.exists());
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .contains("X-Unsent: 1")
    );
    assert_eq!(
        out.message,
        format!("Saved an unsent draft at {}", path.display())
    );
    assert!(!out.finish);
    assert_eq!(l.calls(), [LaunchCall::Open(path.clone())]);
}

#[tokio::test]
async fn the_draft_is_kept_when_it_cannot_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let l = Arc::new(MockLauncher {
        fail: true,
        ..MockLauncher::default()
    });
    let tool = DraftEmail {
        dir: dir.path().into(),
        launcher: l.clone(),
    };
    let out = tool.run(args()).await.unwrap();
    assert!(out.files[0].exists());
    assert_eq!(l.calls().len(), 1);
}
