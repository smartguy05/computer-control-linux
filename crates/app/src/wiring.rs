//! Build the model, desktop, tools and agents from the config.

use crate::confirm::TerminalConfirmer;
use crate::secrets;
use cc_core::AgentEvent;
use cc_core::config::{Config, ProviderKind};
use cc_core::session::{
    Agent, AgentSettings, AutoConfirm, CancelFlag, Confirmer, History, ToolBox,
};
use cc_core::traits::{ChatModel, Desktop};
use cc_desktop::{WaylandDesktop, WaylandOptions};
use std::sync::Arc;

/// Shared, reusable pieces (one desktop connection for all assistants).
#[derive(Clone)]
pub struct Parts {
    pub model: Arc<dyn ChatModel>,
    pub desktop: Option<Arc<dyn Desktop>>,
    pub tools: ToolBox,
    pub settings: AgentSettings,
}

/// The built-in tools, plus web search when an OpenAI key is available (it uses
/// OpenAI's hosted search, so lookups need not drive the browser).
fn tools(cfg: &Config) -> Vec<Arc<dyn cc_core::traits::Tool>> {
    let mut tools = cc_tools::default_tools(&cfg.ui.output_dir);
    if let Some(key) = secrets::get(ProviderKind::OpenAi) {
        let model = if cfg.model.provider == ProviderKind::OpenAi && cfg.model.endpoint.is_empty() {
            cfg.model.model_id().to_string()
        } else {
            ProviderKind::OpenAi.default_model().to_string()
        };
        tools.push(Arc::new(cc_providers::openai::WebSearch::new(
            key, model, None,
        )));
    }
    tools
}

impl Parts {
    pub fn new(cfg: &Config) -> anyhow::Result<Self> {
        let key = secrets::get(cfg.model.provider);
        let model = cc_providers::chat_model(&cfg.model, key)?;
        let wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        let desktop: Option<Arc<dyn Desktop>> = wayland.then(|| {
            Arc::new(WaylandDesktop::new(WaylandOptions {
                max_side: cfg.control.screenshot_max_side,
                jpeg_quality: cfg.control.jpeg_quality,
            })) as Arc<dyn Desktop>
        });
        if !wayland && cfg.control.screen_context {
            tracing::warn!("not a Wayland session: screen context and input are unavailable");
        }
        Ok(Self {
            model,
            desktop,
            tools: ToolBox::new(tools(cfg)),
            settings: AgentSettings::from(cfg),
        })
    }

    /// A fresh assistant using `confirmer` for input approval.
    pub fn agent(&self, confirmer: Arc<dyn Confirmer>) -> Agent {
        let confirmer: Arc<dyn Confirmer> =
            if self.settings.confirm == cc_core::config::ConfirmPolicy::Never {
                Arc::new(AutoConfirm)
            } else {
                confirmer
            };
        Agent {
            model: self.model.clone(),
            desktop: self.desktop.clone(),
            tools: self.tools.clone(),
            confirmer,
            settings: self.settings.clone(),
            history: History::default(),
        }
    }
}

/// `cclinux ask`: one request in the terminal. Progress goes to stderr, the answer to stdout.
pub async fn ask_once(cfg: Config, text: &str) -> anyhow::Result<()> {
    let parts = Parts::new(&cfg)?;
    let mut agent = parts.agent(Arc::new(TerminalConfirmer));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let printer = tokio::spawn(async move {
        while let Some(e) = rx.recv().await {
            match e {
                AgentEvent::Status { text, .. } => eprintln!("… {text}"),
                AgentEvent::Executed { action, .. } => eprintln!("✓ {}", action.label()),
                AgentEvent::Skipped { action, .. } => eprintln!("skipped {}", action.label()),
                AgentEvent::Highlight { rect, message, .. } => eprintln!(
                    "→ {message} (at {:.0}%, {:.0}% of the screen)",
                    (rect.x + rect.width / 2.0) * 100.0,
                    (rect.y + rect.height / 2.0) * 100.0
                ),
                AgentEvent::ToolOutput { message, .. } => eprintln!("• {message}"),
                _ => {}
            }
        }
    });
    let result = agent.run_turn(0, text, &tx, &CancelFlag::new()).await;
    drop(tx);
    let _ = printer.await;
    println!("{}", result?);
    Ok(())
}
