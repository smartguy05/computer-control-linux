//! The log keeps what he said and what the model wrote for him out of its INFO
//! and WARN lines (the default level shows both): a turn's request, a step's
//! wording, its answer and a rejected reply's text go to DEBUG at most. Timing
//! lines carry only labels and numbers.

use cc_core::config::ConfirmPolicy;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, CancelFlag, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::Desktop;
use std::io::Write;
use std::sync::{Arc, Mutex};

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

/// INFO and above (WARN too) on this thread, while the guard lives.
fn capture() -> (Logs, tracing::subscriber::DefaultGuard) {
    let logs = Logs::default();
    let writer = logs.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    (logs, tracing::subscriber::set_default(subscriber))
}

fn agent(model: MockModel) -> Agent {
    Agent {
        model: Arc::new(model),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Never,
            pace: cc_core::Pace::Responsive,
            max_steps: 6,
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

#[tokio::test(flavor = "current_thread")]
async fn a_rejected_reply_is_logged_without_its_text() {
    // A reply that does not parse quotes its JSON in the error, and the text
    // to type is often his dictated words: WARN says only what went wrong.
    let (logs, _guard) = capture();
    let mut agent = agent(MockModel::new([
        r#"{"action":"tpye","text":"Dear Dr Bartholomew, my pills"}"#,
        r#"{"action":"type","text":"Dear Dr Bartholomew","x":"left"}"#,
        r#"{"action":"done","message":"Done."}"#,
    ]));
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    agent
        .run_turn(0, "write to my doctor", &tx, &CancelFlag::new())
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&logs.0.lock().unwrap()).to_string();
    assert!(
        text.lines()
            .filter(|l| l.contains("model reply rejected"))
            .count()
            >= 2,
        "the rejections were logged: {text}"
    );
    for line in text.lines() {
        assert!(
            !line.contains("Bartholomew") && !line.contains("pills"),
            "his words at WARN: {line}"
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_turn_logs_none_of_his_words_at_info() {
    let (logs, _guard) = capture();
    let model = MockModel::new([
        r#"{"action":"click","x":0.2,"y":0.3,"message":"Open the note to Marigold"}"#,
        r#"{"action":"type","text":"Dear Marigold","message":"Write to Marigold"}"#,
        r#"{"action":"key","text":"ctrl+s","message":"Save the note for Marigold"}"#,
        r#"{"action":"done","message":"I wrote to Marigold."}"#,
    ]);
    let mut agent = agent(model);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    agent
        .run_turn(0, "write to Marigold about Sunday", &tx, &CancelFlag::new())
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&logs.0.lock().unwrap()).to_string();
    assert!(
        text.lines().any(|l| l.contains("step 1 timing: ")),
        "the turn was logged: {text}"
    );
    for line in text.lines() {
        assert!(
            !line.contains("Marigold") && !line.contains("Sunday"),
            "his words at INFO: {line}"
        );
    }
}
