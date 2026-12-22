//! Test doubles for the core traits. Public so other crates' tests can use them too.

use crate::action::keys::Chord;
use crate::action::{Action, Button, Point, Rect};
use crate::error::{CoreError, Result};
use crate::event::WorkerId;
use crate::privacy::{HiddenApp, Policy};
use crate::session::{Confirmer, Decision};
use crate::traits::{ChatModel, Desktop, MonitorInfo, Screenshot, StepRequest, Tool, ToolOutput};
use async_trait::async_trait;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

mod platform;
mod tracker;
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

/// One call made on [`MockDesktop`].
#[derive(Debug, Clone, PartialEq)]
pub enum DesktopCall {
    Screenshot,
    /// A capture of one monitor.
    ScreenshotOf(usize),
    Move(Point),
    Click(Point, Button, bool),
    Scroll(Point, i32),
    Type(String),
    Key(Chord),
}

/// A desktop that records calls and returns a tiny fake screenshot.
#[derive(Default)]
pub struct MockDesktop {
    pub calls: Mutex<Vec<DesktopCall>>,
    /// Monitors side by side, each an equal slice of the desktop's width.
    pub monitors: usize,
    last: Mutex<Option<usize>>,
    /// An app the user has hidden: see [`MockDesktop::with_hidden`].
    hidden: Option<(Arc<Policy>, HiddenApp)>,
    /// For each screenshot, the apps blurred in it.
    shots: Mutex<Vec<Vec<String>>>,
}

impl MockDesktop {
    /// A desktop with `n` monitors side by side.
    pub fn with_monitors(n: usize) -> Self {
        Self {
            monitors: n,
            ..Self::default()
        }
    }
    /// A desktop where the app `id` (called `name`) covers the left half of the
    /// screen and has the keyboard. While `policy` hides it, clicks and scrolls
    /// there, and all typing and keys, fail with [`CoreError::Hidden`].
    pub fn with_hidden(policy: Arc<Policy>, id: &str, name: &str) -> Self {
        Self {
            hidden: Some((
                policy,
                HiddenApp {
                    app: id.into(),
                    name: name.into(),
                },
            )),
            ..Self::default()
        }
    }
    fn hidden_now(&self) -> Option<&HiddenApp> {
        let (policy, app) = self.hidden.as_ref()?;
        policy
            .is_hidden(&app.app, std::time::Instant::now())
            .then_some(app)
    }
    fn guard(&self, at: Option<Point>) -> Result<()> {
        match self.hidden_now() {
            Some(app) if at.is_none_or(|p| p.x < 0.5) => Err(CoreError::Hidden(app.name.clone())),
            _ => Ok(()),
        }
    }
    /// For each screenshot taken, the IDs of the apps blurred in it (the
    /// hidden app while its policy hides it, as a real desktop decides).
    pub fn shots(&self) -> Vec<Vec<String>> {
        self.shots.lock().unwrap().clone()
    }
    pub fn calls(&self) -> Vec<DesktopCall> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: DesktopCall) {
        self.calls.lock().unwrap().push(call);
    }
}

#[async_trait]
impl Desktop for MockDesktop {
    async fn screenshot(&self) -> Result<Screenshot> {
        self.log(DesktopCall::Screenshot);
        let blurred = self
            .hidden_now()
            .map(|a| a.app.clone())
            .into_iter()
            .collect();
        self.shots.lock().unwrap().push(blurred);
        Ok(Screenshot {
            jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9],
            width: 1920,
            height: 1080,
        })
    }
    async fn screenshot_of(&self, monitor: Option<usize>) -> Result<Screenshot> {
        *self.last.lock().unwrap() = monitor;
        match monitor {
            Some(n) => self.log(DesktopCall::ScreenshotOf(n)),
            None => return self.screenshot().await,
        }
        Ok(Screenshot {
            jpeg: vec![0xFF, 0xD8, 0xFF, 0xD9],
            width: 1920,
            height: 1080,
        })
    }
    async fn monitors(&self) -> Vec<MonitorInfo> {
        (1..=self.monitors)
            .map(|index| MonitorInfo {
                index,
                width: 1920,
                height: 1080,
                position: String::new(),
                primary: index == 1,
            })
            .collect()
    }
    async fn shown(&self) -> Rect {
        match *self.last.lock().unwrap() {
            Some(n) if self.monitors > 0 => {
                let w = 1.0 / self.monitors as f64;
                Rect {
                    x: (n - 1) as f64 * w,
                    y: 0.0,
                    width: w,
                    height: 1.0,
                }
            }
            _ => Rect::FULL,
        }
    }
    async fn hidden(&self) -> Vec<HiddenApp> {
        self.hidden_now().cloned().into_iter().collect()
    }
    async fn move_pointer(&self, to: Point) -> Result<()> {
        self.guard(Some(to))?;
        self.log(DesktopCall::Move(to));
        Ok(())
    }
    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        self.guard(Some(at))?;
        self.log(DesktopCall::Click(at, button, double));
        Ok(())
    }
    async fn scroll(&self, at: Point, pixels: i32) -> Result<()> {
        self.guard(Some(at))?;
        self.log(DesktopCall::Scroll(at, pixels));
        Ok(())
    }
    async fn type_text(&self, text: &str) -> Result<()> {
        self.guard(None)?;
        self.log(DesktopCall::Type(text.into()));
        Ok(())
    }
    async fn key(&self, chord: &Chord) -> Result<()> {
        self.guard(None)?;
        self.log(DesktopCall::Key(chord.clone()));
        Ok(())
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
