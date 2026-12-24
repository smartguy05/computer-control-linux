//! What the overlay shows, as the extension keeps it (`extension.js`,
//! `pill.js`): for checking what he sees, not which calls were made.

use async_trait::async_trait;
use cc_assistant::OverlaySink;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// What is on the screen now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    pub state: String,
    /// The last words of his and the assistant's (the transcript button).
    pub user: String,
    pub assistant: String,
    /// The status or notice line.
    pub line: String,
    /// Highlights, marks and the pointer.
    pub marks: usize,
    /// Cards by id: their title, and whether `Dismiss(0)` leaves them.
    pub cards: BTreeMap<u64, (String, bool)>,
    /// The cards that run their step by themselves, after this many seconds
    /// (the extension counts from 1 at least).
    pub counting: BTreeMap<u64, u32>,
    pub background: (u32, String),
    pub privacy: String,
}

#[derive(Default)]
pub struct FakePill(pub Mutex<Shown>);

impl FakePill {
    pub fn shown(&self) -> Shown {
        self.0.lock().unwrap().clone()
    }
    pub fn state(&self) -> String {
        self.shown().state
    }
    pub fn cards(&self) -> Vec<u64> {
        self.shown().cards.into_keys().collect()
    }
    fn set(&self, f: impl FnOnce(&mut Shown)) -> cc_core::Result<()> {
        f(&mut self.0.lock().unwrap());
        Ok(())
    }
    fn mark(&self) -> cc_core::Result<()> {
        self.set(|s| s.marks += 1)
    }
}

#[async_trait]
impl OverlaySink for FakePill {
    async fn set_state(&self, state: &str) -> cc_core::Result<()> {
        self.set(|s| s.state = state.into())
    }
    async fn caption(&self, role: &str, text: &str) -> cc_core::Result<()> {
        self.set(|s| match role {
            "user" => (s.user, s.assistant) = (text.into(), String::new()),
            "assistant" => s.assistant = text.into(),
            _ => s.line = text.into(),
        })
    }
    async fn highlight(&self, _: f64, _: f64, _: f64, _: f64, _: &str) -> cc_core::Result<()> {
        self.mark()
    }
    async fn pointer(&self, _: f64, _: f64) -> cc_core::Result<()> {
        self.mark()
    }
    async fn clear_annotations(&self) -> cc_core::Result<()> {
        self.set(|s| s.marks = 0)
    }
    async fn review(&self, id: u64, title: &str, _: &str, secs: u32) -> cc_core::Result<()> {
        self.set(|s| {
            s.cards.insert(id, (title.into(), false));
            s.counting.insert(id, secs.max(1));
        })
    }
    async fn ask(&self, id: u64, title: &str, _: &str) -> cc_core::Result<()> {
        self.set(|s| drop(s.cards.insert(id, (title.into(), false))))
    }
    async fn dismiss(&self, id: u64) -> cc_core::Result<()> {
        self.set(|s| {
            s.cards
                .retain(|i, (_, stays)| *i != id && (id != 0 || *stays));
            s.counting.retain(|i, _| s.cards.contains_key(i));
        })
    }
    async fn show_entry(&self) -> cc_core::Result<()> {
        self.set(|s| s.line = "entry".into())
    }
    async fn card(&self, id: u64, title: &str, _: &str, _: &[String]) -> cc_core::Result<()> {
        self.set(|s| drop(s.cards.insert(id, (title.into(), true))))
    }
    async fn set_background(&self, count: u32) -> cc_core::Result<()> {
        self.set(|s| s.background = (count, String::new()))
    }
    async fn set_background_text(&self, count: u32, text: &str) -> cc_core::Result<()> {
        self.set(|s| s.background = (count, text.into()))
    }
    async fn annotate(&self, _: &str) -> cc_core::Result<()> {
        self.mark()
    }
    async fn show_image(&self, _: u64, _: &str, _: &str) -> cc_core::Result<()> {
        Ok(())
    }
    async fn set_privacy(&self, json: &str) -> cc_core::Result<()> {
        self.set(|s| s.privacy = json.into())
    }
}
