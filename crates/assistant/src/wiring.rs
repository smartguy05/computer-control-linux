//! Build the model, tools and agents from the config, on the platform pieces
//! the binary passes in ([`Host`]).

use crate::confirm::TerminalConfirmer;
use crate::host::{BackHost, Host};
use crate::secrets::Secrets;
use cc_core::AgentEvent;
use cc_core::config::{Config, ProviderKind};
use cc_core::memory::Memory;
use cc_core::schedule::Schedule;
use cc_core::session::{
    Agent, AgentSettings, AutoConfirm, CancelFlag, Confirmer, History, ToolBox,
};
use cc_core::traits::{ChatModel, Desktop, Tool, TurnContext};
use cc_core::workers::BackgroundDoor;
use std::sync::Arc;

/// Shared, reusable pieces (one desktop connection for all assistants).
#[derive(Clone)]
pub struct Parts {
    pub model: Arc<dyn ChatModel>,
    pub desktop: Option<Arc<dyn Desktop>>,
    pub tools: ToolBox,
    pub settings: AgentSettings,
    /// The back desk for background tasks, when they can run (see
    /// [`back_desk_wanted`]).
    pub back: Option<BackHost>,
    /// What is remembered about the user (`None` when off, or for the demo model).
    pub memory: Option<Arc<Memory>>,
    pub schedule: Option<Arc<Schedule>>,
    /// The apps hidden from the model, shared by the desktop, the assistants and
    /// the pill's menu.
    pub privacy: Arc<cc_core::privacy::Policy>,
    /// Where API keys come from (the voice and the memory learner need them too).
    pub secrets: Arc<dyn Secrets>,
    /// What the tools use of this desktop: app launching and the file index.
    pub platform: cc_tools::Platform,
    /// Spoken approvals' speaker and microphone. `None` (the default): the
    /// session's own voice (`approve::VoiceHearing`). Tests put a scripted one
    /// here. Used only when `control.approve_by` is `voice` or `both`.
    pub hearing: Option<Arc<dyn crate::approve::Hearing>>,
    /// Told every line and state tone the voice makes heard
    /// (`voice::Sounds`). `None` (the default) in the binaries; tests put a
    /// `voice::RecordingSounds` here to hear the session without a speaker.
    pub sounds: Option<Arc<dyn crate::voice::Sounds>>,
    /// The binary's version and log file, for problem reports (the binary sets
    /// it after [`Parts::new`]; empty by default).
    pub about: crate::report::About,
    /// Problem reports' tracker and outbox folder. `None` (the default): built
    /// from `[report]` and the `github` token when reports are on. Tests put a
    /// `MockTracker` here. Never used while `report.enabled` is false.
    pub reports: Option<crate::report::ReportHost>,
    /// The last run crashed (the binary's run marker said so): a problem
    /// report is offered once, when reports are on.
    pub crashed: bool,
    /// Added to the user message of later requests ("shorter answers").
    pub note: crate::note::RequestNote,
    /// How long a foreground turn is quiet before "Still working on it."
    /// (with `voice.state_cues`). The default in the binaries; tests shorten it.
    pub patience: crate::voice::Patience,
    /// How the session hears that a download or copy is done
    /// ([`with_transfers`](Self::with_transfers)). `None` (the default): it
    /// does not, and says every end at once.
    pub transfers: Option<crate::TransferHost>,
    /// What the steps started, for the `wait_for` tools; the session fills it.
    pub(crate) waits: cc_tools::wait::Waits,
    pub(crate) background: cc_core::config::BackgroundConfig,
    /// Where a turn starts a background task now; the session connects it.
    pub(crate) door: BackgroundDoor,
    web_search: Option<Arc<dyn Tool>>,
    output_dir: String,
}

/// Web search when an OpenAI key is available (it uses OpenAI's hosted search, so
/// lookups need not drive the browser).
fn web_search(cfg: &Config, secrets: &dyn Secrets) -> Option<Arc<dyn Tool>> {
    let key = secrets.get(ProviderKind::OpenAi)?;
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
fn image_tool(cfg: &Config, secrets: &dyn Secrets) -> Option<Arc<dyn Tool>> {
    if cfg.model.provider == ProviderKind::Demo {
        return None;
    }
    let (openai, gemini) = (
        secrets.get(ProviderKind::OpenAi),
        secrets.get(ProviderKind::Gemini),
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

/// The built-in tools, plus picture generation, web search, memory and the schedule.
/// With memory on, what they open and make is counted.
fn tools(
    cfg: &Config,
    platform: &cc_tools::Platform,
    secrets: &dyn Secrets,
    search: &Option<Arc<dyn Tool>>,
    memory: &Option<Arc<Memory>>,
    schedule: Option<cc_tools::schedule::ScheduleTool>,
) -> Vec<Arc<dyn Tool>> {
    let mut tools = cc_tools::default_tools(&cfg.ui.output_dir, platform);
    tools.extend(search.clone());
    tools.extend(image_tool(cfg, secrets));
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
        tools.push(Arc::new(schedule));
    }
    tools
}

/// Background tasks need the back desk to be enabled, a desktop (a Wayland
/// session on `cclinux`), and screen context, actions and a vision model, since
/// they work by looking and clicking.
pub fn back_desk_wanted(cfg: &Config, desktop: bool, vision: bool) -> bool {
    cfg.background.enabled
        && desktop
        && vision
        && cfg.control.screen_context
        && cfg.control.allow_actions
}

impl Parts {
    /// The model, tools and settings from `cfg`, on the platform pieces in
    /// `host`. The back desk is kept only when [`back_desk_wanted`] says so.
    pub fn new(cfg: &Config, host: Host) -> cc_core::Result<Self> {
        let Host {
            desktop,
            back,
            platform,
            secrets,
            privacy,
        } = host;
        let key = secrets.get(cfg.model.provider);
        let model = cc_providers::chat_model(&cfg.model, key)?;
        let back =
            back.filter(|_| back_desk_wanted(cfg, desktop.is_some(), model.supports_vision()));
        let search = web_search(cfg, secrets.as_ref());
        let real = cfg.model.provider != ProviderKind::Demo;
        let memory = (real && cfg.memory.enabled)
            .then(|| crate::memory::open(cfg))
            .transpose()?;
        let schedule = (real && cfg.schedule.enabled)
            .then(Schedule::open_default)
            .transpose()?
            .map(Arc::new);
        let door = BackgroundDoor::default();
        let mut tools = tools(
            cfg,
            &platform,
            secrets.as_ref(),
            &search,
            &memory,
            schedule
                .clone()
                .map(|schedule| cc_tools::schedule::ScheduleTool {
                    schedule,
                    tasks: back.is_some(),
                    door: door.clone(),
                }),
        );
        tools.push(Arc::new(cc_tools::background::BackgroundTool {
            door: door.clone(),
        }));
        if back.is_some() {
            tools.push(Arc::new(cc_tools::background_tasks::BackgroundTasksTool {
                door: door.clone(),
            }));
        }
        Ok(Self {
            model,
            desktop,
            tools: ToolBox::new(tools),
            settings: AgentSettings::from(cfg),
            back,
            memory,
            schedule,
            privacy,
            secrets,
            platform,
            hearing: None,
            sounds: None,
            about: crate::report::About::default(),
            reports: None,
            crashed: false,
            note: crate::note::RequestNote::default(),
            patience: crate::voice::Patience::default(),
            transfers: None,
            waits: cc_tools::wait::Waits::default(),
            background: cfg.background.clone(),
            door,
            web_search: search,
            output_dir: cfg.ui.output_dir.clone(),
        })
    }

    fn context(&self) -> Option<Arc<dyn TurnContext>> {
        let memory = self
            .memory
            .clone()
            .map(|m| Arc::new(m) as Arc<dyn TurnContext>);
        Some(Arc::new(crate::note::Noted {
            inner: memory,
            note: self.note.clone(),
        }))
    }

    /// A fresh background agent on the back desk (`None` without one). Its risky
    /// steps always wait for the user's approval, whatever `control.confirm` says.
    pub fn background_agent(
        &self,
        confirmer: Arc<dyn Confirmer>,
        sink: cc_tools::handoff::HandOffSink,
    ) -> Option<Agent> {
        let back = self.back.as_ref()?.desk.clone();
        let mut tools = cc_tools::background_tools(
            &self.output_dir,
            &self.platform,
            back.clone(),
            sink,
            Some(self.privacy.clone()),
        );
        tools.extend(self.web_search.clone());
        tools.extend(self.wait_for());
        // It may look things up, but not save, schedule or count anything.
        if let Some(m) = &self.memory {
            tools.push(Arc::new(cc_tools::memory::Recall(m.clone())));
        }
        let mut settings = self.settings.clone();
        settings.background = true;
        settings.by_context = false;
        settings.screen_context = true;
        settings.confirm = cc_core::config::ConfirmPolicy::Risky;
        settings.max_steps = settings.max_steps.max(40);
        Some(Agent {
            model: self.model.clone(),
            desktop: Some(back as Arc<dyn Desktop>),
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
                Arc::new(NeverAsk(confirmer))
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

/// `confirm = "never"`: approves everything as [`AutoConfirm`] does, and only
/// passes each step's time on (the turn timing line).
struct NeverAsk(Arc<dyn Confirmer>);

#[async_trait::async_trait]
impl Confirmer for NeverAsk {
    async fn confirm(
        &self,
        worker: cc_core::event::WorkerId,
        action: &cc_core::Action,
    ) -> cc_core::session::Decision {
        AutoConfirm.confirm(worker, action).await
    }

    fn step_timed(&self, worker: cc_core::event::WorkerId, times: &cc_core::timing::StepTimes) {
        self.0.step_timed(worker, times);
    }
}

/// `<app> ask`: one request in the terminal, on `parts`. Progress goes to
/// stderr, the answer to stdout.
pub async fn ask_once(cfg: Config, parts: Parts, text: &str) -> cc_core::Result<()> {
    let mut agent = parts.agent(Arc::new(TerminalConfirmer));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    // In a terminal the answer appears as it is written; piped, it comes whole.
    let live = std::io::IsTerminal::is_terminal(&std::io::stdout());
    let printer = tokio::spawn(async move {
        let mut turns = crate::memory::TurnLog::default();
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
        let model = crate::memory::learning_model(&cfg, &parts.model, parts.secrets.as_ref());
        let learner = crate::memory::Learner::new(memory, model);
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
        assert!(!back_desk_wanted(&cfg, false, true), "needs a desktop");
        assert!(!back_desk_wanted(&cfg, true, false), "needs a vision model");
        cfg.background.enabled = false;
        assert!(!back_desk_wanted(&cfg, true, true));
    }
}
