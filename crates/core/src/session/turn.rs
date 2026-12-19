//! The agent turn loop.
//!
//! ```text
//! request ─► [screenshot] ─► model step ─► parse action ─┬─ done/point/highlight ─► reply
//!                 ▲                                       ├─ tool ─► run tool ─┐
//!                 └──────────── record outcome ◄──────────┴─ input ─► confirm ─► execute
//! ```

use super::timing::StepTiming;
use super::{CancelFlag, Confirmer, Decision, History, ToolBox};
use crate::action::{Action, ActionKind, Pace, keys, parse_action};
use crate::config::{Config, ConfirmPolicy};
use crate::error::{CoreError, Result};
use crate::event::{AgentEvent, WorkerId};
use crate::prompt::{StepContext, StepRecord, SystemPrompt};
use crate::traits::{ChatModel, ContextParts, Desktop, ImagePart, StepRequest, TurnContext};
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

/// Invalid replies tolerated in a row before the turn fails.
const MAX_PARSE_RETRIES: usize = 2;

/// Behaviour switches for an [`Agent`], usually derived from [`Config`].
#[derive(Debug, Clone)]
pub struct AgentSettings {
    pub screen_context: bool,
    pub allow_actions: bool,
    pub confirm: ConfirmPolicy,
    pub pace: Pace,
    pub max_steps: usize,
    pub max_tokens: u32,
    /// A background task on the back desk (adds its prompt rules).
    pub background: bool,
    /// Stream `done` answers as they are written (`AgentEvent::ReplyDelta`).
    pub stream: bool,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self::from(&Config::default())
    }
}

impl From<&Config> for AgentSettings {
    fn from(c: &Config) -> Self {
        Self {
            screen_context: c.control.screen_context,
            allow_actions: c.control.allow_actions,
            confirm: c.control.confirm_policy(),
            pace: c.control.pace,
            max_steps: c.control.max_steps.max(1),
            max_tokens: c.model.max_tokens,
            background: false,
            stream: c.voice.stream_replies,
        }
    }
}

/// One assistant: a model, optional desktop access, tools and conversation memory.
pub struct Agent {
    pub model: Arc<dyn ChatModel>,
    pub desktop: Option<Arc<dyn Desktop>>,
    pub tools: ToolBox,
    pub confirmer: Arc<dyn Confirmer>,
    pub settings: AgentSettings,
    pub history: History,
    /// What is remembered about the user.
    pub context: Option<Arc<dyn TurnContext>>,
    /// The apps the user has hidden. With it, the user can be asked to show one
    /// for a request; the desktop does the hiding either way.
    pub privacy: Option<Arc<crate::privacy::Policy>>,
}

/// Per-turn state passed around the loop.
pub(super) struct Turn<'a> {
    pub(super) worker: WorkerId,
    pub(super) request: &'a str,
    pub(super) events: &'a UnboundedSender<AgentEvent>,
    cancel: &'a CancelFlag,
    steps: Vec<StepRecord>,
    /// The monitor `look` chose; `None` shows all of them.
    pub(super) view: Option<usize>,
    /// Hidden apps the user was already asked about this turn (by name).
    pub(super) asked: Vec<String>,
    /// A whole request (`run_turn`), so an allow ends with it; a lone step
    /// (`perform`, live voice) has no such end.
    pub(super) whole_request: bool,
}

impl Turn<'_> {
    pub(super) fn emit(&self, event: AgentEvent) {
        // A closed receiver just means nobody is listening; the turn still completes.
        let _ = self.events.send(event);
    }
    pub(super) fn status(&self, text: &str) {
        self.emit(AgentEvent::Status {
            worker: self.worker,
            text: text.into(),
        });
    }
    pub(super) fn record(&mut self, action: Action, outcome: impl Into<String>) {
        self.steps.push(StepRecord {
            action,
            outcome: outcome.into(),
        });
    }
}

impl Agent {
    /// Whether this agent will attach screenshots.
    pub(super) fn uses_screen(&self) -> bool {
        self.settings.screen_context && self.desktop.is_some() && self.model.supports_vision()
    }

    fn system_prompt(&self, memory: String) -> String {
        SystemPrompt {
            screen: self.uses_screen(),
            control: self.uses_screen() && self.settings.allow_actions,
            background: self.settings.background,
            tools: self.tools.docs(),
            memory,
        }
        .render()
    }

    /// Run one user request to completion and return the final answer.
    ///
    /// Emits `Started`, progress events, then `Reply` or `Error`, then `Finished`.
    pub async fn run_turn(
        &mut self,
        worker: WorkerId,
        request: &str,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancelFlag,
    ) -> Result<String> {
        let mut turn = Turn {
            worker,
            request,
            events,
            cancel,
            steps: Vec::new(),
            view: None,
            asked: Vec::new(),
            whole_request: true,
        };
        turn.emit(AgentEvent::Started {
            worker,
            prompt: request.into(),
        });
        self.reveal_named(&mut turn).await;
        let result = self.drive(&mut turn).await;
        // Whatever was shown for this request is hidden again, however it ended.
        if let Some(policy) = &self.privacy {
            policy.end_request(worker);
        }
        match &result {
            Ok(answer) => {
                self.history.push(request, answer);
                turn.emit(AgentEvent::Reply {
                    worker,
                    text: answer.clone(),
                });
            }
            Err(e) => turn.emit(AgentEvent::Error {
                worker,
                message: e.to_string(),
            }),
        }
        turn.emit(AgentEvent::Finished { worker });
        result
    }

    /// Run a single action outside the planning loop (used by live voice tool calls).
    /// Returns the outcome text to send back to the model.
    pub async fn perform(
        &self,
        worker: WorkerId,
        action: Action,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancelFlag,
    ) -> Result<String> {
        let action = action.validated()?;
        let at = self.desktop_point(&action).await;
        let mut turn = Turn {
            worker,
            request: "",
            events,
            cancel,
            steps: Vec::new(),
            view: None,
            asked: Vec::new(),
            whole_request: false,
        };
        turn.emit(AgentEvent::Planned {
            worker,
            action: action.clone(),
            at,
        });
        Ok(match self.apply(&mut turn, action).await? {
            Some(answer) => {
                if answer.is_empty() {
                    "shown to the user".into()
                } else {
                    answer
                }
            }
            None => turn
                .steps
                .last()
                .map_or_else(|| "ok".into(), |s| s.outcome.clone()),
        })
    }

    async fn drive(&self, turn: &mut Turn<'_>) -> Result<String> {
        let mut timing = StepTiming::start();
        let ContextParts { core, matches } = match &self.context {
            Some(c) => c.render(turn.request).await,
            None => ContextParts::default(),
        };
        let system = self.system_prompt(core);
        let mut parse_failures = 0;
        timing.mark("context");
        for step in 1..=self.settings.max_steps {
            if turn.cancel.wait_while_paused().await {
                turn.record(
                    Action::done("(paused)"),
                    "The user took over the screen for a while and may have changed things. \
                     Look again before continuing.",
                );
            }
            if turn.cancel.is_cancelled() {
                return Err(CoreError::Cancelled);
            }
            timing.mark("wait");
            let image = self.capture(turn).await?;
            timing.mark("screenshot");
            let monitors = match (&self.desktop, image.is_some()) {
                (Some(d), true) => super::guide::monitors_line(&d.monitors().await, turn.view),
                _ => None,
            };
            let request = StepRequest {
                system: system.clone(),
                history: self.history.turns().to_vec(),
                user: StepContext {
                    request: turn.request,
                    steps: &turn.steps,
                    focused: self.focused().await,
                    now: Some(crate::schedule::now_line(&jiff::ZonedDateTime::now())),
                    memory: &matches,
                    monitors,
                    hidden: super::hide::hidden_line(&self.hidden().await),
                }
                .render(),
                image,
                json: true,
                max_tokens: self.settings.max_tokens,
            };
            turn.status("Thinking…");
            timing.mark("prepare");
            let asked = self.ask(turn, &request).await;
            timing.mark("model");
            // What streamed is dropped unless it turns out to be this turn's answer.
            let abandon = |turn: &Turn<'_>| {
                if asked.streamed {
                    turn.emit(AgentEvent::ReplyAbandoned {
                        worker: turn.worker,
                    });
                }
            };
            let raw = match asked.raw {
                Ok(raw) => raw,
                Err(e) => {
                    abandon(turn);
                    return Err(e);
                }
            };
            if turn.cancel.is_cancelled() {
                abandon(turn);
                return Err(CoreError::Cancelled);
            }
            let parsed = parse_action(&raw);
            if !matches!(&parsed, Ok(a) if a.action == ActionKind::Done) {
                abandon(turn);
            }
            let action = match parsed {
                Ok(a) => {
                    parse_failures = 0;
                    a
                }
                Err(e) if parse_failures < MAX_PARSE_RETRIES => {
                    tracing::info!("{}", timing.line(step));
                    timing = StepTiming::start();
                    parse_failures += 1;
                    tracing::warn!("model reply rejected: {e}");
                    turn.record(
                        Action::done("(invalid reply)"),
                        format!("rejected: {e}. Reply with one valid JSON action."),
                    );
                    continue;
                }
                Err(e) => return Err(e),
            };
            tracing::info!("step: {}", action.summary());
            turn.emit(AgentEvent::Planned {
                worker: turn.worker,
                action: action.clone(),
                at: self.desktop_point(&action).await,
            });
            let applied = self.apply(turn, action).await;
            timing.mark("act (with any review)");
            tracing::info!("{}", timing.line(step));
            timing = StepTiming::start();
            if let Some(answer) = applied? {
                return Ok(answer);
            }
        }
        Err(CoreError::StepLimit(self.settings.max_steps))
    }

    async fn capture(&self, turn: &Turn<'_>) -> Result<Option<ImagePart>> {
        if !self.uses_screen() {
            return Ok(None);
        }
        let Some(desktop) = &self.desktop else {
            return Ok(None);
        };
        turn.status("Looking at the screen…");
        let shot = desktop.screenshot_of(turn.view).await?;
        turn.emit(AgentEvent::Screen {
            worker: turn.worker,
            jpeg: shot.jpeg.clone().into(),
            width: shot.width,
            height: shot.height,
            shown: desktop.shown().await,
        });
        Ok(Some(ImagePart {
            jpeg: shot.jpeg,
            width: shot.width,
            height: shot.height,
        }))
    }

    async fn focused(&self) -> Option<String> {
        if !self.uses_screen() {
            return None;
        }
        let app = self.desktop.as_ref()?.focused_app().await?;
        Some(match app.window_title {
            Some(title) => format!("{} — {title}", app.name),
            None => app.name,
        })
    }

    /// Apply one action. Returns `Some(answer)` when the turn is over.
    async fn apply(&self, turn: &mut Turn<'_>, action: Action) -> Result<Option<String>> {
        match action.action {
            ActionKind::Done => Ok(Some(action.message.unwrap_or_default())),
            ActionKind::Point | ActionKind::Highlight | ActionKind::Annotate => {
                Ok(Some(self.guide(turn, action).await))
            }
            ActionKind::Look => {
                self.look(turn, action).await;
                Ok(None)
            }
            ActionKind::Tool => self.run_tool(turn, action).await,
            _ => {
                self.run_input(turn, action).await?;
                Ok(None)
            }
        }
    }

    async fn run_tool(&self, turn: &mut Turn<'_>, action: Action) -> Result<Option<String>> {
        let name = action.name.clone().unwrap_or_default();
        let Some(tool) = self.tools.get(&name) else {
            let known = self.tools.names().join(", ");
            turn.record(action, format!("unknown tool; available: {known}"));
            return Ok(None);
        };
        turn.status(&format!("Using {name}…"));
        let args = action.args.clone().unwrap_or(serde_json::Value::Null);
        match tool.run(args).await {
            Ok(out) => {
                turn.emit(AgentEvent::ToolOutput {
                    worker: turn.worker,
                    name: name.clone(),
                    message: out.message.clone(),
                    files: out.files.clone(),
                });
                let finish = out.finish;
                let message = out.message.clone();
                turn.record(action, format!("ok: {message}"));
                Ok(finish.then_some(message))
            }
            Err(e) => {
                turn.record(action, format!("failed: {e}"));
                Ok(None)
            }
        }
    }

    async fn run_input(&self, turn: &mut Turn<'_>, action: Action) -> Result<()> {
        let worker = turn.worker;
        let Some(desktop) = self.desktop.clone().filter(|_| self.settings.allow_actions) else {
            turn.record(
                action,
                "not allowed: desktop input is disabled; guide with point, highlight or annotate instead",
            );
            return Ok(());
        };
        let previous = turn.steps.last().map(|s| &s.action);
        let decision = match self.settings.confirm {
            ConfirmPolicy::Never => None,
            ConfirmPolicy::Every => {
                turn.status(&format!("Waiting for approval: {}", action.label()));
                Some(self.confirmer.confirm(worker, &action).await)
            }
            ConfirmPolicy::Risky => match crate::action::risk::review_reason(&action, previous) {
                Some(reason) => {
                    turn.status(&format!("Review: {}", action.label()));
                    Some(self.confirmer.review(worker, &action, &reason).await)
                }
                None => None,
            },
        };
        if let Some(decision) = decision {
            match decision {
                Decision::Run => {}
                Decision::Skip => {
                    turn.emit(AgentEvent::Skipped {
                        worker,
                        action: action.clone(),
                    });
                    turn.record(action, "skipped by the user; choose another step or finish");
                    return Ok(());
                }
                Decision::Stop => return Err(CoreError::Cancelled),
            }
        }
        if turn.cancel.is_cancelled() {
            return Err(CoreError::Cancelled);
        }
        tokio::time::sleep(self.settings.pace.before_input()).await;
        let mut outcome = execute(desktop.as_ref(), &action).await;
        // A hidden app: only the user can show it. If they do, the step runs.
        if let Err(CoreError::Hidden(app)) = &outcome
            && self.reveal(turn, &app.clone()).await
        {
            outcome = execute(desktop.as_ref(), &action).await;
        }
        match outcome {
            Ok(()) => {
                turn.emit(AgentEvent::Executed {
                    worker,
                    action: action.clone(),
                });
                tokio::time::sleep(self.settings.pace.settle(&action)).await;
                turn.record(action, "ok");
            }
            Err(CoreError::Hidden(app)) => turn.record(action, super::hide::blocked(&app)),
            Err(e) => turn.record(action, format!("failed: {e}")),
        }
        Ok(())
    }
}

/// Send one validated input action to the desktop.
pub async fn execute(desktop: &dyn Desktop, action: &Action) -> Result<()> {
    let at = || {
        action
            .point()
            .ok_or_else(|| CoreError::InvalidAction("missing x/y".into()))
    };
    match action.action {
        ActionKind::Click => {
            desktop
                .click(
                    at()?,
                    action.button.unwrap_or_default(),
                    action.double == Some(true),
                )
                .await
        }
        ActionKind::Scroll => desktop.scroll(at()?, action.pixels.unwrap_or(0)).await,
        ActionKind::Type => {
            desktop
                .type_text(action.text.as_deref().unwrap_or(""))
                .await
        }
        ActionKind::Key => {
            let chord = keys::parse_chord(action.text.as_deref().unwrap_or(""))
                .map_err(CoreError::InvalidAction)?;
            desktop.key(&chord).await
        }
        _ => Ok(()),
    }
}
