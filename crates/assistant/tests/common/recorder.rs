//! An overlay for the session tests that records the calls it gets.

use async_trait::async_trait;
use cc_assistant::OverlaySink;
use std::sync::Mutex;

/// An overlay that records the calls it gets, by name.
#[derive(Default)]
pub struct Recorder {
    calls: Mutex<Vec<String>>,
    /// `show_entry` never returns (an overlay that stopped answering).
    hang_entry: bool,
}

impl Recorder {
    /// An overlay whose `show_entry` never returns when `hang_entry`.
    pub fn new(hang_entry: bool) -> Self {
        Self {
            hang_entry,
            ..Self::default()
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: &str) -> cc_core::Result<()> {
        self.calls.lock().unwrap().push(call.to_string());
        Ok(())
    }
}

#[async_trait]
impl OverlaySink for Recorder {
    async fn set_state(&self, _: &str) -> cc_core::Result<()> {
        self.log("set_state")
    }
    async fn caption(&self, _: &str, _: &str) -> cc_core::Result<()> {
        self.log("caption")
    }
    async fn highlight(&self, _: f64, _: f64, _: f64, _: f64, _: &str) -> cc_core::Result<()> {
        self.log("highlight")
    }
    async fn pointer(&self, _: f64, _: f64) -> cc_core::Result<()> {
        self.log("pointer")
    }
    async fn clear_annotations(&self) -> cc_core::Result<()> {
        self.log("clear_annotations")
    }
    async fn review(&self, _: u64, _: &str, _: &str, _: u32) -> cc_core::Result<()> {
        self.log("review")
    }
    async fn ask(&self, _: u64, _: &str, _: &str) -> cc_core::Result<()> {
        self.log("ask")
    }
    async fn dismiss(&self, _: u64) -> cc_core::Result<()> {
        self.log("dismiss")
    }
    async fn show_entry(&self) -> cc_core::Result<()> {
        self.log("show_entry")?;
        if self.hang_entry {
            std::future::pending::<()>().await;
        }
        Ok(())
    }
    async fn card(&self, _: u64, _: &str, _: &str, _: &[String]) -> cc_core::Result<()> {
        self.log("card")
    }
    async fn set_background(&self, _: u32) -> cc_core::Result<()> {
        self.log("set_background")
    }
    async fn annotate(&self, _: &str) -> cc_core::Result<()> {
        self.log("annotate")
    }
    async fn show_image(&self, _: u64, _: &str, _: &str) -> cc_core::Result<()> {
        self.log("show_image")
    }
    async fn set_privacy(&self, _: &str) -> cc_core::Result<()> {
        self.log("set_privacy")
    }
}
