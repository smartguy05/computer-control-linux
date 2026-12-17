//! Build the model, desktop, tools and agents from the config.

use crate::confirm::TerminalConfirmer;
use crate::secrets;
use cc_core::AgentEvent;
use cc_core::config::{Config, ProviderKind};
use cc_core::session::{
    Agent, AgentSettings, AutoConfirm, CancelFlag, Confirmer, History, ToolBox,
};
use cc_core::traits::{ChatModel, Desktop, Tool};
use cc_desktop::{WaylandDesktop, WaylandOptions};
use std::sync::Arc;

/// Shared, reusable pieces (one desktop connection for all assistants).
#[derive(Clone)]
pub struct Parts {
    pub model: Arc<dyn ChatModel>,
    pub desktop: Option<Arc<dyn Desktop>>,
    pub tools: ToolBox,
    pub settings: AgentSettings,
    /// The back desk for background tasks, when they can run (see [`back_desk`]).
    pub back: Option<cc_desktop::backdesk::BackDesktop>,
    web_search: Option<Arc<dyn Tool>>,
    output_dir: String,
}

/// Web search when an OpenAI key is available (it uses OpenAI's hosted search, so
/// lookups need not drive the browser).
fn web_search(cfg: &Config) -> Option<Arc<dyn Tool>> {
    let key = secrets::get(ProviderKind::OpenAi)?;
    let model = if cfg.model.provider == ProviderKind::OpenAi && cfg.model.endpoint.is_empty() {
        cfg.model.model_id().to_string()
    } else {
        ProviderKind::OpenAi.default_model().to_string()
    };
    Some(Arc::new(cc_providers::openai::WebSearch::new(
        key, model, None,
    )))
}

/// The built-in tools, plus web search.
fn tools(cfg: &Config, search: &Option<Arc<dyn Tool>>) -> Vec<Arc<dyn Tool>> {
    let mut tools = cc_tools::default_tools(&cfg.ui.output_dir);
    tools.extend(search.clone());
    tools
}

/// Background tasks need the back desk to be enabled, a Wayland session, and
/// screen context, actions and a vision model, since they work by looking and
/// clicking.
pub fn back_desk_wanted(cfg: &Config, wayland: bool, vision: bool) -> bool {
    cfg.background.enabled
        && wayland
        && vision
        && cfg.control.screen_context
        && cfg.control.allow_actions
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
        let back = back_desk_wanted(cfg, wayland, model.supports_vision())
            .then(|| crate::back::desk(cfg))
            .transpose()?
            .map(|desk| crate::back::desktop(cfg, desk));
        let search = web_search(cfg);
        Ok(Self {
            model,
            desktop,
            tools: ToolBox::new(tools(cfg, &search)),
            settings: AgentSettings::from(cfg),
            back,
            web_search: search,
            output_dir: cfg.ui.output_dir.clone(),
        })
    }

    /// A fresh background agent on the back desk (`None` without one). Its risky
    /// steps always wait for the user's approval, whatever `control.confirm` says.
    pub fn background_agent(
        &self,
        confirmer: Arc<dyn Confirmer>,
        sink: cc_tools::handoff::HandOffSink,
    ) -> Option<Agent> {
        let back = self.back.clone()?;
        let mut tools = cc_tools::background_tools(&self.output_dir, back.clone(), sink);
        tools.extend(self.web_search.clone());
        let mut settings = self.settings.clone();
        settings.background = true;
        settings.screen_context = true;
        settings.confirm = cc_core::config::ConfirmPolicy::Risky;
        settings.max_steps = settings.max_steps.max(40);
        Some(Agent {
            model: self.model.clone(),
            desktop: Some(Arc::new(back) as Arc<dyn Desktop>),
            tools: ToolBox::new(tools),
            confirmer,
            settings,
            history: History::default(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_desk_needs_control_and_vision() {
        let mut cfg = Config::default();
        assert!(
            !back_desk_wanted(&cfg, true, true),
            "safety defaults keep it off"
        );
        cfg.control.screen_context = true;
        cfg.control.allow_actions = true;
        assert!(back_desk_wanted(&cfg, true, true));
        assert!(!back_desk_wanted(&cfg, false, true), "needs Wayland");
        assert!(!back_desk_wanted(&cfg, true, false), "needs a vision model");
        cfg.background.enabled = false;
        assert!(!back_desk_wanted(&cfg, true, true));
    }
}
