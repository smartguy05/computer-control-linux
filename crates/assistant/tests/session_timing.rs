//! The running session logs one `turn timing:` line per foreground turn
//! (`cc_assistant::timing::TurnClock`, fed by the event fan-out and the agent's
//! `Confirmer::step_timed`): numbered, with the steps' split, and only fixed
//! labels and numbers, never his words.

mod common;

use cc_assistant::UiCommand;
use cc_core::AgentEvent;
use cc_core::config::ConfirmPolicy;
use common::{CLICK, Setup, start};
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const DONE: &str = r#"{"action":"done","message":"Done."}"#;

/// Every log line of this test binary (its only subscriber).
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

fn logs() -> &'static Logs {
    static LOGS: OnceLock<Logs> = OnceLock::new();
    LOGS.get_or_init(|| {
        let logs = Logs::default();
        let writer = logs.clone();
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || writer.clone())
            .init();
        logs
    })
}

/// The turn timing lines logged so far, waiting up to 2 s for `n` of them.
async fn turn_lines(n: usize) -> Vec<String> {
    for _ in 0..40 {
        let lines: Vec<String> = String::from_utf8_lossy(&logs().0.lock().unwrap())
            .lines()
            .filter(|l| l.contains(cc_core::timing::PREFIX))
            .map(str::to_string)
            .collect();
        if lines.len() >= n {
            return lines;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("fewer than {n} turn timing lines")
}

/// Labels a turn line may have (`stt <engine>` apart).
const LABELS: &[&str] = &[
    "wake check",
    "wake to listening",
    "more listening",
    "turn check",
    "follow-up check",
    "speech end to transcript",
    "queued",
    "first token",
    "first audio",
    "speech end to first audio",
    "steps",
    "model",
    "act",
    "paced",
    "review",
    "total",
];

#[tokio::test(flavor = "multi_thread")]
async fn each_typed_turn_logs_one_numbered_line_of_numbers() {
    logs();
    let s = start(Setup {
        replies: vec![CLICK, DONE, DONE],
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the button for Rosalind".into()));
    s.agent("the first turn's end", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    s.send(UiCommand::Submit("thank Rosalind".into()));
    s.agent("the second turn's end", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    let lines = turn_lines(2).await;
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(lines[0].contains("turn timing: id 1, "), "{}", lines[0]);
    assert!(lines[1].contains("turn timing: id 2, "), "{}", lines[1]);
    // The click and the answer: two steps, timed by the agent.
    assert!(lines[0].contains(", steps 2, model "), "{}", lines[0]);
    assert!(lines[0].contains(", paced "), "{}", lines[0]);
    assert!(lines[1].contains(", steps 1, "), "{}", lines[1]);
    for line in &lines {
        assert!(!line.contains("Rosalind"), "{line}");
        let fields = cc_core::timing::summary::fields(line).expect("a timing line");
        let message = line.split(cc_core::timing::PREFIX).nth(1).unwrap();
        assert_eq!(
            fields.len() + 1,
            message.split(", ").count(),
            "every part but the id is a plain label and a number: {line}"
        );
        for (name, _) in &fields {
            assert!(
                LABELS.contains(&name.as_str()) || name.starts_with("stt "),
                "unknown label {name:?} in {line}"
            );
        }
    }
    s.quit().await;
}
