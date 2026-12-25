//! Test doubles for the core traits. Public so other crates' tests can use them too.

use crate::action::Action;
use crate::error::{CoreError, Result};
use crate::event::WorkerId;
use crate::session::{Confirmer, Decision};
use crate::traits::{ChatModel, StepRequest, Tool, ToolOutput};
use async_trait::async_trait;
use std::collections::VecDeque;
use std::sync::Mutex;

mod desktop;
mod folders;
mod platform;
mod tracker;
pub use desktop::{DesktopCall, MockDesktop};
pub use folders::{MockFolders, by_another_name};
pub use platform::{BackCall, LaunchCall, MockBackDesk, MockFileIndex, MockLauncher, app_entry};
pub use tracker::{MockTracker, TrackerCall};

/// A model that returns scripted replies in order and records every request.
pub struct MockModel {
    replies: Mutex<VecDeque<String>>,
    pub requests: Mutex<Vec<StepRequest>>,
    pub vision: bool,
    /// Characters per piece when streaming (0: the whole reply at once).
    pub chunk: usize,
    /// How long each reply takes (none by default).
    pub delay: std::time::Duration,
}

impl MockModel {
    pub fn new<I, S>(replies: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            replies: Mutex::new(replies.into_iter().map(Into::into).collect()),
            requests: Mutex::new(Vec::new()),
            vision: true,
            chunk: 0,
            delay: std::time::Duration::ZERO,
        }
    }

    /// Take `delay` over each reply (a model that is slow to answer).
    pub fn delayed(mut self, delay: std::time::Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Stream replies in pieces of `chars` characters.
    pub fn streaming(mut self, chars: usize) -> Self {
        self.chunk = chars;
        self
    }

    /// Add `reply` after the ones still waiting.
    pub fn push(&self, reply: impl Into<String>) {
        self.replies.lock().unwrap().push_back(reply.into());
    }

    /// Number of requests made so far.
    pub fn calls(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

#[async_trait]
impl ChatModel for MockModel {
    fn name(&self) -> String {
        "mock".into()
    }
    fn supports_vision(&self) -> bool {
        self.vision
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        self.requests.lock().unwrap().push(request.clone());
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| CoreError::Model("mock ran out of replies".into()))
    }
    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        let reply = self.complete(request).await?;
        let chars: Vec<char> = reply.chars().collect();
        let size = match self.chunk {
            0 => chars.len().max(1),
            n => n,
        };
        for piece in chars.chunks(size) {
            on_text(&piece.iter().collect::<String>());
        }
        Ok(reply)
    }
}

/// Answers confirmations from a script, then `Run`.
pub struct ScriptedConfirm(pub Mutex<VecDeque<Decision>>);

/// Approves every step and answers "show this hidden app?" with `show`. Counts
/// how often it was asked.
#[derive(Default)]
pub struct RevealConfirm {
    pub show: bool,
    pub asked: Mutex<Vec<String>>,
}

#[async_trait]
impl Confirmer for RevealConfirm {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        Decision::Run
    }
    async fn reveal(&self, _: WorkerId, app: &str) -> bool {
        self.asked.lock().unwrap().push(app.into());
        self.show
    }
}

impl ScriptedConfirm {
    pub fn new(decisions: impl IntoIterator<Item = Decision>) -> Self {
        Self(Mutex::new(decisions.into_iter().collect()))
    }
}

#[async_trait]
impl Confirmer for ScriptedConfirm {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        self.0.lock().unwrap().pop_front().unwrap_or(Decision::Run)
    }
}

/// A tool that echoes its args.
pub struct EchoTool;

#[async_trait]
impl Tool for EchoTool {
    fn name(&self) -> &'static str {
        "echo"
    }
    fn usage(&self) -> &'static str {
        "echo back args. args: {\"text\":string}"
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        Ok(ToolOutput {
            message: format!("echo {}", args["text"].as_str().unwrap_or("")),
            ..ToolOutput::default()
        })
    }
}

/// Embeds by topic: texts that mention words of the same topic point the same way.
/// Counts the texts it was given.
#[derive(Default)]
pub struct MockEmbedder {
    count: std::sync::atomic::AtomicUsize,
}

impl MockEmbedder {
    const TOPICS: [&'static [&'static str]; 5] = [
        &["dinner", "vegetarian", "recipe", "restaurant"],
        &["car", "subaru", "tires", "drive"],
        &["i hate", "i don't like", "i can't stand", "allergic"],
        &["budget", "spend", "money"],
        &["work", "slack"],
    ];

    /// Texts embedded so far.
    pub fn count(&self) -> usize {
        self.count.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl crate::traits::Embedder for MockEmbedder {
    fn id(&self) -> &str {
        "mock"
    }
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        self.count
            .fetch_add(texts.len(), std::sync::atomic::Ordering::SeqCst);
        Ok(texts
            .iter()
            .map(|t| {
                let t = t.to_lowercase();
                let mut v: Vec<f32> = Self::TOPICS
                    .iter()
                    .map(|words| f32::from(u8::from(words.iter().any(|w| t.contains(w)))))
                    .collect();
                let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                // Off topic: all zeros, similar to nothing.
                if len > 0.0 {
                    v.iter_mut().for_each(|x| *x /= len);
                }
                v
            })
            .collect())
    }
}
