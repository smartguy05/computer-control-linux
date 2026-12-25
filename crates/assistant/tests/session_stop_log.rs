//! Each Stop leaves one line in the log at INFO: where it came from and what it
//! ended, in fixed words. (A file of its own: it reads the whole process's log.)

mod common;

use cc_assistant::{StopSource, UiCommand, UiEvent};
use common::{CLICK, Setup, start};
use std::io::Write;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// The Stop lines so far, from "stop (" on.
    fn stops(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.0.lock().unwrap())
            .lines()
            .filter_map(|l| Some(l[l.find("stop (")?..].to_string()))
            .collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_stop_is_one_line_in_fixed_words() {
    let log = Log::default();
    let writer = log.clone();
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .init();
    let s = start(Setup {
        replies: vec![CLICK],
        control: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the purple button".into()));
    s.until("the card", |e| matches!(e, UiEvent::Confirm { .. }))
        .await;
    for command in [
        UiCommand::StopFrom(StopSource::Shortcut),
        UiCommand::StopFrom(StopSource::Tray),
        UiCommand::Submit("stop".into()),
    ] {
        s.send(command);
        s.until(
            "the stop",
            |e| matches!(e, UiEvent::Notice(n) if n == "Stopped."),
        )
        .await;
        // The stopped turn has let go before the next one looks.
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert_eq!(
        log.stops(),
        [
            "stop (shortcut): ended turn, cards",
            "stop (tray): ended nothing",
            "stop (voice): ended nothing",
        ]
    );
    let all = String::from_utf8_lossy(&log.0.lock().unwrap()).to_string();
    assert!(!all.contains("purple"), "his words never reach it");
    s.quit().await;
}
