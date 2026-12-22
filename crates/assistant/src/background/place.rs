//! Where a background task's step happens, for its approval card and question
//! (`confirm::PlaceSource`): the app the task last opened (`open_app`), else
//! the site of the page its browser shows (`BackDesk::current_url`, host only).

use crate::confirm::PlaceSource;
use async_trait::async_trait;
use cc_core::action::about::Place;
use cc_core::traits::BackDesk;
use cc_core::{Action, ActionKind, AgentEvent};
use std::sync::{Arc, Mutex};

/// The longest app name kept (it comes from the model's step).
const MAX_APP_CHARS: usize = 40;

/// The back desk's place, followed from the background task's steps.
pub struct TaskPlace {
    desk: Arc<dyn BackDesk>,
    app: Mutex<Option<String>>,
}

impl TaskPlace {
    pub fn new(desk: Arc<dyn BackDesk>) -> Self {
        Self {
            desk,
            app: Mutex::new(None),
        }
    }

    /// Follow a background task's event: a new task forgets the app, a step
    /// that opens an app or a page changes it.
    pub fn note(&self, event: &AgentEvent) {
        let mut app = self.app.lock().unwrap();
        match event {
            AgentEvent::Started { .. } => *app = None,
            AgentEvent::Planned { action, .. } => {
                if let Some(next) = opened(action) {
                    *app = next;
                }
            }
            _ => {}
        }
    }
}

/// What `action` opens: `Some(Some(app))` for `open_app`, `Some(None)` for a
/// page (`open`: the browser's site is the place then), `None` for neither.
fn opened(action: &Action) -> Option<Option<String>> {
    if action.action != ActionKind::Tool {
        return None;
    }
    match action.name.as_deref() {
        Some("open_app") => Some(
            action
                .args
                .as_ref()
                .and_then(|a| a.get("name"))
                .and_then(|n| n.as_str())
                .map(|n| cc_core::memory::guard::redact(n.trim()))
                .filter(|n| !n.is_empty())
                .map(|n| n.chars().take(MAX_APP_CHARS).collect()),
        ),
        Some("open") => Some(None),
        _ => None,
    }
}

#[async_trait]
impl PlaceSource for TaskPlace {
    async fn place(&self) -> Option<Place> {
        let app = self.app.lock().unwrap().clone();
        match app {
            Some(app) => Some(Place::App(app)),
            None => Place::site_of(&self.desk.current_url().await?),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::testing::MockBackDesk;

    fn planned(json: &str) -> AgentEvent {
        AgentEvent::Planned {
            worker: cc_core::workers::BACKGROUND_BASE,
            action: serde_json::from_str(json).unwrap(),
            at: None,
            plan: cc_core::StepPlan::Runs,
        }
    }

    #[tokio::test]
    async fn the_last_opened_app_then_the_pages_site() {
        let desk = Arc::new(MockBackDesk::default());
        *desk.url.lock().unwrap() = Some("https://www.ubuntu.com/download?x=1".into());
        let p = TaskPlace::new(desk.clone());
        assert_eq!(p.place().await, Some(Place::Site("ubuntu.com".into())));
        p.note(&planned(
            r#"{"action":"tool","name":"open_app","args":{"name":"Terminal"}}"#,
        ));
        assert_eq!(p.place().await, Some(Place::App("Terminal".into())));
        p.note(&planned(r#"{"action":"click","x":0.5,"y":0.5}"#));
        assert_eq!(p.place().await, Some(Place::App("Terminal".into())));
        p.note(&planned(
            r#"{"action":"tool","name":"open","args":{"target":"https://example.com"}}"#,
        ));
        assert_eq!(p.place().await, Some(Place::Site("ubuntu.com".into())));
        p.note(&planned(
            r#"{"action":"tool","name":"open_app","args":{"name":"Files"}}"#,
        ));
        p.note(&AgentEvent::Started {
            worker: cc_core::workers::BACKGROUND_BASE,
            prompt: "x".into(),
        });
        assert_eq!(p.place().await, Some(Place::Site("ubuntu.com".into())));
        *desk.url.lock().unwrap() = Some("about:blank".into());
        assert_eq!(p.place().await, None);
    }
}
