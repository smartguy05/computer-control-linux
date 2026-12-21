//! The tools the model sees are a public contract: their names, order and
//! descriptions (argument shapes included) must not change when the platform
//! underneath does. `fixtures/tool_usage.json` holds them as they were.

use cc_core::testing::{MockBackDesk, MockLauncher};
use cc_core::traits::Tool;
use cc_tools::{Platform, background_tools, default_tools};
use std::collections::BTreeMap;
use std::sync::Arc;

fn platform() -> Platform {
    Platform {
        launcher: Arc::new(MockLauncher::default()),
        index: None,
    }
}

fn names(tools: &[Arc<dyn Tool>]) -> Vec<&'static str> {
    tools.iter().map(|t| t.name()).collect()
}

fn expected() -> BTreeMap<String, String> {
    serde_json::from_str(include_str!("fixtures/tool_usage.json")).unwrap()
}

#[test]
fn the_default_tools_are_unchanged() {
    let tools = default_tools("", &platform());
    assert_eq!(
        names(&tools),
        [
            "calculator",
            "chart",
            "diagram",
            "open_app",
            "open",
            "find_files",
            "draft_email"
        ]
    );
    let usage = expected();
    for t in &tools {
        assert_eq!(t.usage(), usage[t.name()], "{}", t.name());
    }
}

#[test]
fn the_background_tools_are_unchanged() {
    let tools = background_tools(
        "",
        &platform(),
        Arc::new(MockBackDesk::default()),
        Arc::new(|_| {}),
        None,
    );
    assert_eq!(
        names(&tools),
        [
            "calculator",
            "chart",
            "diagram",
            "open_app",
            "open",
            "find_files",
            "hand_off"
        ]
    );
    let usage = expected();
    for t in &tools {
        assert_eq!(t.usage(), usage[t.name()], "{}", t.name());
    }
}
