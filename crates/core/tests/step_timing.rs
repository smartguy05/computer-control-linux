//! Each step's time is split so deliberate pauses are never read as slow input:
//! the pace's wait before input (or its announcement) and the settle after it
//! are `paced`, answering a card is `review`, the rest of carrying it out is
//! `act`. The agent tells its confirmer (`Confirmer::step_timed`) and logs the
//! same split on its `step N timing:` line.

use async_trait::async_trait;
use cc_core::Pace;
use cc_core::action::Action;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::timing::StepTimes;
use cc_core::traits::Desktop;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click"}"#;
const DONE: &str = r#"{"action":"done","message":"Done."}"#;

/// Records what each step took; asking about a step takes `asked_for`.
#[derive(Default)]
struct Timed {
    steps: Mutex<Vec<(WorkerId, StepTimes)>>,
    asked_for: Duration,
}

#[async_trait]
impl Confirmer for Timed {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        tokio::time::sleep(self.asked_for).await;
        Decision::Run
    }
    fn step_timed(&self, worker: WorkerId, times: &StepTimes) {
        self.steps.lock().unwrap().push((worker, *times));
    }
}

fn agent(confirm: ConfirmPolicy, pace: Pace, confirmer: Arc<Timed>, model: MockModel) -> Agent {
    Agent {
        model: Arc::new(model),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(Vec::new()),
        confirmer,
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm,
            pace,
            max_steps: 4,
            max_tokens: 256,
            background: false,
            by_context: false,
            stream: false,
            listener: false,
        },
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(a: &mut Agent) {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    a.run_turn(0, "click it", &tx, &CancelFlag::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn the_guided_pauses_are_paced_not_act() {
    let timed = Arc::new(Timed::default());
    let model = MockModel::new([CLICK, DONE]).delayed(Duration::from_millis(100));
    let mut a = agent(ConfirmPolicy::Never, Pace::Guided, timed.clone(), model);
    run(&mut a).await;
    let steps = timed.steps.lock().unwrap().clone();
    assert_eq!(steps.len(), 2, "one per step: {steps:?}");
    let (worker, click) = steps[0];
    assert_eq!(worker, 0);
    // 750 ms before input and 800 ms to settle, by design.
    assert!(click.paced >= Duration::from_millis(1550), "{click:?}");
    assert!(click.act < Duration::from_millis(400), "{click:?}");
    assert!(click.model >= Duration::from_millis(100), "{click:?}");
    assert_eq!(click.review, Duration::ZERO, "{click:?}");
    let (_, done) = steps[1];
    assert_eq!(done.paced, Duration::ZERO, "{done:?}");
    assert!(done.model >= Duration::from_millis(100), "{done:?}");
}

#[tokio::test]
async fn waiting_on_the_card_is_review() {
    let timed = Arc::new(Timed {
        asked_for: Duration::from_millis(300),
        ..Timed::default()
    });
    let mut a = agent(
        ConfirmPolicy::Every,
        Pace::Standard,
        timed.clone(),
        MockModel::new([CLICK, DONE]),
    );
    run(&mut a).await;
    let (_, click) = timed.steps.lock().unwrap()[0];
    assert!(click.review >= Duration::from_millis(300), "{click:?}");
    // The standard pace still settles 440 ms after a click.
    assert!(click.paced >= Duration::from_millis(440), "{click:?}");
    assert!(click.act < Duration::from_millis(300), "{click:?}");
}

/// Every log line written while `f` runs (this thread only).
#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl Write for Logs {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Logs {
    fn lines(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.0.lock().unwrap())
            .lines()
            .map(str::to_string)
            .collect()
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_step_line_shows_the_same_split() {
    let logs = Logs::default();
    let writer = logs.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let timed = Arc::new(Timed::default());
    let mut a = agent(
        ConfirmPolicy::Never,
        Pace::Responsive,
        timed,
        MockModel::new([CLICK, DONE]),
    );
    run(&mut a).await;
    let lines = logs.lines();
    let step = lines
        .iter()
        .find(|l| l.contains("step 1 timing: "))
        .unwrap_or_else(|| panic!("{lines:#?}"));
    for part in [", model ", ", act ", ", paced ", ", review "] {
        assert!(step.contains(part), "{step}");
    }
    assert!(!step.contains("act (with any review)"), "{step}");
    let fields = cc_core::timing::summary::fields(step).expect("readable");
    assert!(fields.iter().any(|(n, _)| n == "step paced"), "{fields:?}");
}
