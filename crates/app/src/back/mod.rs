//! The back desk from the app's side: building it from the config, handing it
//! to the assistant ([`host`], with the adapters in `back/adapters.rs`), and
//! `cclinux back shot` to try it without the daemon.

mod adapters;

use cc_assistant::BackHost;
use cc_core::config::{self, Config};
use cc_core::traits::Desktop;
use cc_desktop::backdesk::{BackDesk, BackDeskOptions, BackDesktop};
use std::sync::Arc;
use std::time::Duration;

/// Where the back desk keeps its settings, log and per-task profiles.
pub fn dir() -> anyhow::Result<std::path::PathBuf> {
    Ok(config::data_dir()?.join("backdesk"))
}

/// The back desk described by `cfg` (not started yet).
pub fn desk(cfg: &Config) -> anyhow::Result<Arc<BackDesk>> {
    let b = &cfg.background;
    let desk = BackDesk::new(
        BackDeskOptions {
            width: b.width.max(640),
            height: b.height.max(480),
            idle: Duration::from_secs(u64::from(b.idle_minutes.max(1)) * 60),
        },
        dir()?,
    );
    Ok(desk)
}

/// The back desk as the background agent's desktop.
pub fn desktop(cfg: &Config, desk: Arc<BackDesk>) -> BackDesktop {
    BackDesktop::new(
        desk,
        cfg.control.screenshot_max_side,
        cfg.control.jpeg_quality,
    )
}

/// The back desk described by `cfg`, as the assistant uses it: the background
/// agent's desktop, its lifecycle and the peek view, all one [`BackDesktop`].
pub fn host(cfg: &Config) -> anyhow::Result<BackHost> {
    let d = desktop(cfg, desk(cfg)?);
    Ok(BackHost {
        desk: Arc::new(d.clone()),
        life: Arc::new(adapters::Life(d.desk().clone())),
        peek: Arc::new(adapters::Peek(d)),
    })
}

/// Start the back desk, open `url` in its browser or launch `app` there, save a
/// screenshot to `out`, stop.
pub async fn shot(
    cfg: &Config,
    out: &std::path::Path,
    url: Option<&str>,
    app: Option<&str>,
) -> anyhow::Result<()> {
    let desk = desk(cfg)?;
    let d = desktop(cfg, desk.clone());
    let started = std::time::Instant::now();
    desk.reap_leftovers().await;
    let result = async {
        d.warm_up().await?;
        eprintln!("back desk up in {:.1} s", started.elapsed().as_secs_f32());
        desk.begin_task().await;
        if let Some(u) = url {
            desk.open_browser(Some(u)).await?;
            tokio::time::sleep(Duration::from_secs(6)).await;
            match desk.current_url().await {
                Some(u) => eprintln!("browser shows {u}"),
                None => eprintln!("could not read the browser's address"),
            }
        }
        if let Some(name) = app {
            use cc_core::traits::Tool;
            let tool = cc_tools::apps::OpenApp {
                launcher: Arc::new(cc_desktop::apps::Launcher),
                target: cc_tools::apps::Target::Back(Arc::new(d.clone())),
                hidden: Some(cc_assistant::privacy::open(cfg)),
            };
            let out = tool.run(serde_json::json!({ "name": name })).await?;
            eprintln!("{}", out.message);
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        let s = d.screenshot().await?;
        std::fs::write(out, &s.jpeg)?;
        eprintln!("saved {}x{} to {}", s.width, s.height, out.display());
        anyhow::Ok(())
    }
    .await;
    desk.stop().await;
    result
}

/// `cclinux ask --background`: one background task in the terminal. Risky steps
/// are asked on the terminal; the hand-off is printed and its report written.
pub async fn ask(cfg: Config, text: &str) -> anyhow::Result<()> {
    use cc_core::session::{CancelFlag, Confirmer};
    let parts = cc_assistant::Parts::new(&cfg, crate::host::build(&cfg)?)?;
    let Some(back) = parts.back.clone() else {
        anyhow::bail!(
            "background tasks need a Wayland session, a vision model, and screen_context + allow_actions"
        );
    };
    let handed = Arc::new(std::sync::Mutex::new(None));
    let sink: cc_tools::handoff::HandOffSink = {
        let handed = handed.clone();
        Arc::new(move |h| *handed.lock().unwrap() = Some(h))
    };
    let mut agent = parts
        .background_agent(
            Arc::new(cc_assistant::confirm::TerminalConfirmer) as Arc<dyn Confirmer>,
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
    result.map(|_| ()).map_err(Into::into)
}
