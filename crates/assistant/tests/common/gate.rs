//! Interleavings a test chooses itself: a back desk that takes its time to
//! begin a task (the fan-out of events waits behind it) and a `background` tool
//! that returns late, when its task is well on its way.

use super::Setup;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::action::keys::Chord;
use cc_core::action::{Button, Point, Rect};
use cc_core::session::ToolBox;
use cc_core::testing::MockBackDesk;
use cc_core::traits::{AppEntry, BackDesk, Desktop, MonitorInfo, Screenshot, Tool, ToolOutput};
use cc_core::workers::{Asked, BACKGROUND_TOOL};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::watch;

/// How long to wait for the wrong order to show. Right code never shows it,
/// so this only bounds the test: it is no part of what is checked.
const WRONG_WITHIN: Duration = Duration::from_millis(500);

/// Wait until `seen`, or long enough that it is not going to be.
pub async fn give_it_time(seen: impl Fn() -> bool) {
    let wait = async {
        while !seen() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let _ = tokio::time::timeout(WRONG_WITHIN, wait).await;
}

/// Closed until [`Gate::open`]: beginning a task on the back desk waits.
pub struct Gate {
    open: watch::Sender<bool>,
    reached: AtomicBool,
    looked: AtomicBool,
    /// Its screen waits too, so the task gets nowhere meanwhile.
    screen: bool,
}

impl Gate {
    pub fn closed(screen: bool) -> Arc<Self> {
        Arc::new(Self {
            open: watch::channel(false).0,
            reached: AtomicBool::new(false),
            looked: AtomicBool::new(false),
            screen,
        })
    }

    pub fn open(&self) {
        self.open.send_replace(true);
    }

    /// Whether a task has begun, so the fan-out waits here.
    pub fn reached(&self) -> bool {
        self.reached.load(Ordering::SeqCst)
    }

    /// Whether a task got as far as its first look at the back desk.
    pub fn looked(&self) -> bool {
        self.looked.load(Ordering::SeqCst)
    }

    async fn pass(&self) {
        let _ = self.open.subscribe().wait_for(|open| *open).await;
    }
}

/// The back desk `setup` asks for: `back`, behind its gate if it has one.
pub fn desk(setup: &Setup, back: Arc<MockBackDesk>) -> Arc<dyn BackDesk> {
    match setup.gate.clone() {
        Some(gate) => Arc::new(Gated { back, gate }),
        None => back,
    }
}

struct Gated {
    back: Arc<MockBackDesk>,
    gate: Arc<Gate>,
}

#[async_trait]
impl Desktop for Gated {
    async fn screenshot(&self) -> Result<Screenshot> {
        if self.gate.screen {
            self.gate.pass().await;
        }
        let shot = self.back.screenshot().await;
        self.gate.looked.store(true, Ordering::SeqCst);
        shot
    }
    async fn monitors(&self) -> Vec<MonitorInfo> {
        self.back.monitors().await
    }
    async fn shown(&self) -> Rect {
        self.back.shown().await
    }
    async fn move_pointer(&self, to: Point) -> Result<()> {
        self.back.move_pointer(to).await
    }
    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        self.back.click(at, button, double).await
    }
    async fn scroll(&self, at: Point, pixels: i32) -> Result<()> {
        self.back.scroll(at, pixels).await
    }
    async fn type_text(&self, text: &str) -> Result<()> {
        self.back.type_text(text).await
    }
    async fn key(&self, chord: &Chord) -> Result<()> {
        self.back.key(chord).await
    }
}

#[async_trait]
impl BackDesk for Gated {
    async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        self.back.open_browser(url).await
    }
    async fn open(&self, target: &str) -> Result<()> {
        self.back.open(target).await
    }
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        self.back.launch(app).await
    }
    async fn opens_new(&self, app: Option<&AppEntry>) -> bool {
        self.back.opens_new(app).await
    }
    async fn current_url(&self) -> Option<String> {
        self.back.current_url().await
    }
    async fn begin_task(&self) {
        self.back.begin_task().await;
        self.gate.reached.store(true, Ordering::SeqCst);
        self.gate.pass().await;
    }
    fn finish_task(&self) {
        self.back.finish_task();
    }
    async fn release_task(&self) {
        self.back.release_task().await;
    }
}

/// When a late tool returns at last (at the latest after [`WRONG_WITHIN`]).
pub type Until = Arc<dyn Fn() -> bool + Send + Sync>;

/// `tools`, with [`Setup::late_tool`] only the `background` tool, returning late.
pub fn tools(setup: &Setup, tools: ToolBox) -> ToolBox {
    let Some(until) = setup.late_tool.clone() else {
        return tools;
    };
    let inner = tools.get(BACKGROUND_TOOL).expect("the tool").clone();
    ToolBox::new(vec![Arc::new(Late { inner, until })])
}

/// The real tool, held between starting its task and saying so to the agent:
/// where another thread can always get in between.
struct Late {
    inner: Arc<dyn Tool>,
    until: Until,
}

#[async_trait]
impl Tool for Late {
    fn name(&self) -> &'static str {
        self.inner.name()
    }
    fn usage(&self) -> &'static str {
        self.inner.usage()
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        self.inner.run(args).await
    }
    async fn run_for(&self, args: serde_json::Value, asked: &Asked) -> Result<ToolOutput> {
        let out = self.inner.run_for(args, asked).await;
        give_it_time(|| (self.until)()).await;
        out
    }
}
