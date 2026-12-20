//! `<app> ask --background`: one background task in the terminal, on the back
//! desk the binary passed in. Risky steps are asked on the terminal; the
//! hand-off is printed and its report written.

use crate::Parts;
use cc_core::CoreError;
use cc_core::config::Config;
use std::sync::Arc;

/// Run `text` as one background task on `parts.back`. An error, before any
/// model call, when there is no back desk.
pub async fn ask(cfg: Config, parts: Parts, text: &str) -> cc_core::Result<()> {
    use cc_core::session::{CancelFlag, Confirmer};
    let Some(back) = parts.back.clone() else {
        return Err(CoreError::Config(
            "background tasks need a back desk, a vision model, and screen_context + allow_actions"
                .into(),
        ));
    };
    let handed = Arc::new(std::sync::Mutex::new(None));
    let sink: cc_tools::handoff::HandOffSink = {
        let handed = handed.clone();
        Arc::new(move |h| *handed.lock().unwrap() = Some(h))
    };
    let mut agent = parts
        .background_agent(
            Arc::new(crate::confirm::TerminalConfirmer) as Arc<dyn Confirmer>,
            sink,
        )
        .expect("back desk checked above");
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let printer = tokio::spawn(async move {
        while let Some(e) = rx.recv().await {
            match e {
                cc_core::AgentEvent::Executed { action, .. } => eprintln!("✓ {}", action.label()),
                cc_core::AgentEvent::ToolOutput { name, message, .. } => {
                    eprintln!("• {name}: {message}")
                }
                cc_core::AgentEvent::Error { message, .. } => eprintln!("✗ {message}"),
                _ => {}
            }
        }
    });
    let started = std::time::Instant::now();
    back.life.reap_leftovers().await;
    back.desk.begin_task().await;
    let result = agent
        .run_turn(
            cc_core::workers::BACKGROUND_BASE,
            text,
            &tx,
            &CancelFlag::new(),
        )
        .await;
    drop(tx);
    let _ = printer.await;
    let handed = handed.lock().unwrap().take();
    if let Some(h) = &handed {
        println!(
            "{}\n  page: {}",
            h.summary,
            h.url.as_deref().unwrap_or("(none)")
        );
        for f in &h.findings {
            println!("  - {} {}", f.text, f.url.as_deref().unwrap_or(""));
        }
        let dir = cc_tools::output_dir(&cfg.ui.output_dir);
        let path = cc_tools::handoff::report::write(&dir, text, h, started.elapsed().as_secs())?;
        println!("  report: {}", path.display());
    } else if let Ok(answer) = &result {
        println!("{answer}");
    }
    back.life.stop().await;
    result.map(|_| ())
}
