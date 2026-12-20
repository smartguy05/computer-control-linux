//! Build the model, desktop, tools and agents from the config.

use crate::secrets;
use cc_assistant::confirm::TerminalConfirmer;
use cc_core::AgentEvent;
use cc_core::config::{Config, ProviderKind};
use cc_core::memory::Memory;
use cc_core::schedule::Schedule;
use cc_core::session::{
    Agent, AgentSettings, AutoConfirm, CancelFlag, Confirmer, History, ToolBox,
};
use cc_core::traits::{ChatModel, Desktop, Tool, TurnContext};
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
    /// What is remembered about the user (`None` when off, or for the demo model).
    pub memory: Option<Arc<Memory>>,
    pub schedule: Option<Arc<Schedule>>,
    /// The apps hidden from the model, shared by the desktop, the assistants and
    /// the pill's menu.
    pub privacy: Arc<cc_core::privacy::Policy>,
    web_search: Option<Arc<dyn Tool>>,
    output_dir: String,
    /// What the tools use of this desktop: app launching and the file index.
    platform: cc_tools::Platform,
}

/// GNOME's app launcher and file index, for the tools.
fn platform() -> cc_tools::Platform {
    cc_tools::Platform {
        launcher: Arc::new(cc_desktop::apps::Launcher),
        index: Some(Arc::new(cc_desktop::files::LocalSearch)),
    }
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

/// Picture generation when an OpenAI or Gemini key is available (`[image]` in the
/// config chooses between them or turns it off).
fn image_tool(cfg: &Config) -> Option<Arc<dyn Tool>> {
    if cfg.model.provider == ProviderKind::Demo {
        return None;
    }
    let (openai, gemini) = (
        secrets::get(ProviderKind::OpenAi),
        secrets::get(ProviderKind::Gemini),
    );
    let provider = cfg
        .image
        .pick(cfg.model.provider, openai.is_some(), gemini.is_some())?;
    let key = if provider == ProviderKind::Gemini {
        gemini
    } else {
        openai
    }?;
    let tool = cc_providers::image::ImageTool::new(
        provider,
        key,
        cfg.image.model_id(provider),
        None,
        cc_tools::output_dir(&cfg.ui.output_dir),
    )?;
    Some(Arc::new(tool))
}

/// The built-in tools, plus picture generation, web search, memory and the schedule. With memory on,
/// what they open and make is counted.
fn tools(
    cfg: &Config,
    platform: &cc_tools::Platform,
    search: &Option<Arc<dyn Tool>>,
    memory: &Option<Arc<Memory>>,
    schedule: &Option<Arc<Schedule>>,
    tasks: bool,
) -> Vec<Arc<dyn Tool>> {
    let mut tools = cc_tools::default_tools(&cfg.ui.output_dir, platform);
    tools.extend(search.clone());
    tools.extend(image_tool(cfg));
    if let Some(memory) = memory {
        for tool in &mut tools {
            *tool = Arc::new(cc_tools::memory::Recorded {
                tool: tool.clone(),
                memory: memory.clone(),
            });
        }
        tools.push(Arc::new(cc_tools::memory::Recall(memory.clone())));
    }
    if let Some(schedule) = schedule {
        tools.push(Arc::new(cc_tools::schedule::ScheduleTool {
            schedule: schedule.clone(),
            tasks,
        }));
    }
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
        let privacy = cc_assistant::privacy::open(cfg);
        let desktop: Option<Arc<dyn Desktop>> = wayland.then(|| {
            Arc::new(WaylandDesktop::new(
                WaylandOptions {
                    max_side: cfg.control.screenshot_max_side,
                    jpeg_quality: cfg.control.jpeg_quality,
                },
                Some(privacy.clone()),
            )) as Arc<dyn Desktop>
        });
        if !wayland && cfg.control.screen_context {
            tracing::warn!("not a Wayland session: screen context and input are unavailable");
        }
        let back = back_desk_wanted(cfg, wayland, model.supports_vision())
            .then(|| crate::back::desk(cfg))
            .transpose()?
            .map(|desk| crate::back::desktop(cfg, desk));
        let search = web_search(cfg);
        let real = cfg.model.provider != ProviderKind::Demo;
        let memory = (real && cfg.memory.enabled)
            .then(|| cc_assistant::memory::open(cfg))
            .transpose()?;
        let schedule = (real && cfg.schedule.enabled)
            .then(Schedule::open_default)
            .transpose()?
            .map(Arc::new);
        let platform = platform();
        let tools = tools(cfg, &platform, &search, &memory, &schedule, back.is_some());
        Ok(Self {
            model,
            desktop,
            tools: ToolBox::new(tools),
            settings: AgentSettings::from(cfg),
            back,
            memory,
            schedule,
            privacy,
            web_search: search,
            output_dir: cfg.ui.output_dir.clone(),
            platform,
        })
    }

    fn context(&self) -> Option<Arc<dyn TurnContext>> {
        let memory = self.memory.clone()?;
        Some(Arc::new(memory))
    }

    /// A fresh background agent on the back desk (`None` without one). Its risky
    /// steps always wait for the user's approval, whatever `control.confirm` says.
    pub fn background_agent(
        &self,
        confirmer: Arc<dyn Confirmer>,
        sink: cc_tools::handoff::HandOffSink,
    ) -> Option<Agent> {
        let back = self.back.clone()?;
        let mut tools = cc_tools::background_tools(
            &self.output_dir,
            &self.platform,
            Arc::new(back.clone()),
            sink,
            Some(self.privacy.clone()),
        );
        tools.extend(self.web_search.clone());
        // It may look things up, but not save, schedule or count anything.
        if let Some(m) = &self.memory {
            tools.push(Arc::new(cc_tools::memory::Recall(m.clone())));
        }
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
            context: self.context(),
            // The back desk has no hidden windows to show: sensitive apps are
            // never opened there.
            privacy: None,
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
            context: self.context(),
            privacy: Some(self.privacy.clone()),
        }
    }
}

/// `cclinux ask`: one request in the terminal. Progress goes to stderr, the answer to stdout.
pub async fn ask_once(cfg: Config, text: &str) -> anyhow::Result<()> {
    let parts = Parts::new(&cfg)?;
    let mut agent = parts.agent(Arc::new(TerminalConfirmer));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    // In a terminal the answer appears as it is written; piped, it comes whole.
    let live = std::io::IsTerminal::is_terminal(&std::io::stdout());
    let printer = tokio::spawn(async move {
        let mut turns = cc_assistant::memory::TurnLog::default();
        let mut turn = None;
        let mut streamed = false;
        while let Some(e) = rx.recv().await {
            turn = turns.on_event(&e).or(turn);
            match e {
                AgentEvent::ReplyDelta { text, .. } if live => {
                    use std::io::Write;
                    print!("{text}");
                    let _ = std::io::stdout().flush();
                    streamed = true;
                }
                AgentEvent::ReplyAbandoned { .. } if streamed => {
                    println!();
                    eprintln!("(that answer was rejected; asking again)");
                    streamed = false;
                }
                AgentEvent::Reply { .. } if streamed => println!(),
                AgentEvent::Status { text, .. } => eprintln!("… {text}"),
                AgentEvent::Executed { action, .. } => eprintln!("✓ {}", action.label()),
                AgentEvent::Skipped { action, .. } => eprintln!("skipped {}", action.label()),
                AgentEvent::Highlight { rect, message, .. } => eprintln!(
                    "→ {message} (at {:.0}%, {:.0}% of the screen)",
                    (rect.x + rect.width / 2.0) * 100.0,
                    (rect.y + rect.height / 2.0) * 100.0
                ),
                AgentEvent::ToolOutput { message, .. } => eprintln!("• {message}"),
                AgentEvent::Annotate { shapes, .. } => {
                    for shape in shapes {
                        eprintln!("→ {}", shape.describe());
                    }
                }
                _ => {}
            }
        }
        (turn, streamed)
    });
    let result = agent.run_turn(0, text, &tx, &CancelFlag::new()).await;
    drop(tx);
    let (turn, streamed) = printer.await.unwrap_or_default();
    let answer = result?;
    if !streamed {
        println!("{answer}");
    }
    if let (Some(memory), Some(turn), true) = (parts.memory, turn, cfg.memory.learn) {
        let model =
            cc_assistant::memory::learning_model(&cfg, &parts.model, &crate::secrets::KeyStore);
        let learner = cc_assistant::memory::Learner::new(memory, model);
        if let Some(l) = learner.heard(&turn.request, &turn.opened).await {
            println!("{}", l.line);
            if !l.detail.is_empty() {
                eprintln!("• {}", l.detail);
            }
        }
        learner.note(&turn).await;
    }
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
