//! The agent turn loop.
//!
//! ```text
//! request ─► [screenshot] ─► model step ─► parse action ─┬─ done/point/highlight ─► reply
//!                 ▲                                       ├─ tool ─► run tool ─┐
//!                 └──────────── record outcome ◄──────────┴─ input ─► confirm ─► execute
//! ```
//!
//! Input steps (secrets, approval, execution) are in `input.rs`.

use super::input;
use super::recovery;
use super::timing::StepTiming;
use super::{CancelFlag, Carried, Confirmer, Exchange, History, ToolBox};
use crate::action::risk::Consent;
use crate::action::{Action, ActionKind, Pace, notes, parse_action};
use crate::config::{Config, ConfirmPolicy};
use crate::error::{CoreError, Result};
use crate::event::{AgentEvent, WorkerId};
use crate::prompt::{StepContext, StepRecord, SystemPrompt};
use crate::screen_block::ScreenBlock;
use crate::traits::{ChatModel, ContextParts, Desktop, StepRequest, TurnContext};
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
    /// The assistant he talks to may choose the back desk for a request by its
    /// context (adds the rule to its prompt). Set by the session only where a
    /// back desk is there and `background.by_context` is on.
    pub by_context: bool,
    /// Stream `done` answers as they are written (`AgentEvent::ReplyDelta`).
    pub stream: bool,
    /// Describe the screen for someone who cannot see it, and state the
    /// protections more firmly (`voice.describe_for_listening`, on under the
    /// eyes-free profile). Adds prompt rules; the action protocol is unchanged.
    pub listener: bool,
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
            by_context: false,
            stream: c.voice.stream_replies,
            listener: c.voice.describe_for_listening,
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
    pub(super) cancel: &'a CancelFlag,
    pub(super) steps: Vec<StepRecord>,
    pub(super) began: std::time::Instant,
    /// What he allowed a task whose `request` may not be his words
    /// (`Agent::run_task`); `None`: his own words say (`consent.rs`).
    pub(super) given: Option<Consent>,
    /// The task he brought to his screen, and the words that did
    /// (`Agent::run_moved`): `request` is made of both.
    pub(super) moved: Option<(Carried, String)>,
    /// The downloads he said yes to in this turn.
    pub(super) approved: super::consent::Approved,
    /// His words, or what was done before, name a tool for remote access that
    /// `request` and `steps` do not show (a live conversation).
    pub(super) lets_in: bool,
    /// What the user said while it ran.
    pub(super) heard: Vec<String>,
    /// The monitor `look` chose; `None` shows all of them.
    pub(super) view: Option<usize>,
    /// Hidden apps the user was already asked about this turn (by name).
    pub(super) asked: Vec<String>,
    /// A whole request (`run_turn`), so an allow ends with it; a lone step
    /// (`perform`, live voice) has no such end.
    pub(super) whole_request: bool,
    /// Why this step has no screenshot, when the screen cannot be seen
    /// (`observe.rs`).
    pub(super) blocked: Option<ScreenBlock>,
    /// Steps refused this turn because the screen could not be seen.
    pub(super) unseen: usize,
    /// This step's deliberate waits and questions so far (`timing::StepTimes`).
    pub(super) waits: super::timing::Waits,
}

impl<'a> Turn<'a> {
    pub(super) fn new(
        worker: WorkerId,
        request: &'a str,
        events: &'a UnboundedSender<AgentEvent>,
        cancel: &'a CancelFlag,
        whole_request: bool,
    ) -> Self {
        Self {
            worker,
            request,
            events,
            cancel,
            steps: Vec::new(),
            began: std::time::Instant::now(),
            given: None,
            moved: None,
            approved: Default::default(),
            lets_in: false,
            heard: Vec::new(),
            view: None,
            asked: Vec::new(),
            whole_request,
            blocked: None,
            unseen: 0,
            waits: Default::default(),
        }
    }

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
    /// This turn for the history: with `reply` it ended by answering him.
    fn exchange(&self, reply: Option<&str>) -> Exchange {
        let (task, first) = match &self.moved {
            Some((task, words)) => (Some(task.clone()), words.as_str()),
            None => (None, self.request),
        };
        let mut said = vec![first.to_string()];
        said.extend(self.heard.iter().cloned());
        let now = std::time::Instant::now();
        let exchange = match reply {
            Some(reply) => Exchange::answered(said, reply, self.began, now),
            None => Exchange::closed(said, self.began, now),
        };
        Exchange { task, ..exchange }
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
            by_context: self.settings.by_context,
            watched: self.tools.get(crate::transfer::WAIT_FOR_TOOL).is_some(),
            tools: self.tools.docs(),
            listener: self.settings.listener,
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
        self.run_whole(Turn::new(worker, request, events, cancel, true))
            .await
    }

    /// The turn of [`run_turn`](Self::run_turn).
    pub(super) async fn run_whole(&mut self, mut turn: Turn<'_>) -> Result<String> {
        let (worker, request, cancel) = (turn.worker, turn.request, turn.cancel);
        turn.emit(AgentEvent::Started {
            worker,
            prompt: request.into(),
        });
        if turn.moved.is_some() {
            turn.emit(AgentEvent::Carried { worker });
        }
        self.reveal_named(&mut turn).await;
        let result = self.drive(&mut turn).await;
        // Whatever was shown for this request is hidden again, however it ended.
        if let Some(policy) = &self.privacy {
            policy.end_request(worker);
        }
        match &result {
            Ok(answer) => {
                let kept = recovery::kept_answer(answer, &turn.steps);
                self.history
                    .push(request, &kept, turn.exchange(Some(answer)));
                turn.emit(AgentEvent::Reply {
                    worker,
                    text: answer.clone(),
                });
            }
            // Replaced by a carried-on request (`Coordinator::restart_foreground`):
            // he did not stop it, so no "Couldn't finish" in the history the
            // joined request reads and no error for the panel or the turn log.
            Err(CoreError::Cancelled) if cancel.is_superseded() => {
                tracing::info!("turn replaced by the carried-on request");
            }
            Err(e) => {
                // A follow-up ("no, the other site") needs to know what went wrong.
                let kept = recovery::failure_summary(e, &turn.steps);
                self.history.push(request, &kept, turn.exchange(None));
                turn.emit(AgentEvent::Error {
                    worker,
                    message: e.to_string(),
                });
            }
        }
        turn.emit(AgentEvent::Finished { worker });
        result
    }

    /// Run a single action outside the planning loop, his words unknown.
    /// Returns the outcome text to send back to the model.
    pub async fn perform(
        &self,
        worker: WorkerId,
        action: Action,
        events: &UnboundedSender<AgentEvent>,
        cancel: &CancelFlag,
    ) -> Result<String> {
        let mut turn = Turn::new(worker, "", events, cancel, false);
        self.perform_in(&mut turn, action).await
    }

    /// The one step of `turn` ([`perform`](Self::perform)).
    pub(super) async fn perform_in(&self, turn: &mut Turn<'_>, action: Action) -> Result<String> {
        let (action, refused) = input::screen(action.validated()?, &[]);
        let action = self.lets_in(turn, action);
        let at = self.desktop_point(&action).await;
        // Live voice has no capture per step: the desktop says if it is blocked.
        let unseen = self.unseen_now(turn, &action).await;
        let plan = self.plan(turn, &action, refused.is_some() || unseen);
        turn.emit(AgentEvent::Planned {
            worker: turn.worker,
            action: action.clone(),
            at,
            plan,
        });
        Ok(match self.apply_screened(turn, action, refused).await? {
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
                    Action::done(notes::PAUSED),
                    "The user took over the screen for a while and may have changed things. \
                     Look again before continuing.",
                );
            }
            if turn.cancel.is_cancelled() {
                return Err(CoreError::Cancelled);
            }
            // What the user said meanwhile ("no, the other site") steers this step.
            for note in turn.cancel.take_notes() {
                turn.status(&format!("Heard: {note}"));
                turn.record(
                    Action::done(notes::USER_SAID),
                    recovery::note_outcome(&note),
                );
                turn.heard.push(note);
            }
            if step == self.settings.max_steps && step > 1 {
                turn.record(Action::done(notes::LAST_STEP), recovery::LAST_STEP);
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
                    focused: self.focused(turn).await,
                    now: Some(crate::schedule::now_line(&jiff::ZonedDateTime::now())),
                    memory: &matches,
                    monitors,
                    hidden: super::hide::hidden_line(&self.hidden().await),
                    screen: turn.blocked.map(ScreenBlock::note),
                    background: self.background_note(turn),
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
                    self.step_done(turn, &mut timing, step);
                    parse_failures += 1;
                    // The error quotes the reply, whose text to type is often
                    // his words: only its kind at WARN, the rest at DEBUG.
                    tracing::warn!("model reply rejected ({})", recovery::rejected_kind(&e));
                    tracing::debug!("model reply rejected: {e}");
                    turn.record(
                        Action::done(notes::INVALID_REPLY),
                        format!("rejected: {e}. Reply with one valid JSON action."),
                    );
                    continue;
                }
                Err(e) => return Err(e),
            };
            // Secret values out of the wording before anything logs or shows it.
            let (action, refused) = input::screen(action, &turn.steps);
            let action = self.lets_in(turn, action);
            // The step's wording can carry his words: never at INFO.
            tracing::debug!("step: {}", action.summary());
            // From here the step may act or answer: a carry-on can no longer
            // replace the turn, and one that just did never sees it start.
            let kind = action.action;
            if kind != ActionKind::Look && !turn.cancel.begin_step(kind.is_terminal()) {
                abandon(turn);
                return Err(CoreError::Cancelled);
            }
            let unseen = self.unseen_now(turn, &action).await;
            let plan = self.plan(turn, &action, refused.is_some() || unseen);
            turn.emit(AgentEvent::Planned {
                worker: turn.worker,
                action: action.clone(),
                at: self.desktop_point(&action).await,
                plan,
            });
            let applied = self.apply_screened(turn, action, refused).await;
            self.step_done(turn, &mut timing, step);
            if let Some(answer) = applied? {
                return Ok(answer);
            }
            if let Some(last) = turn.steps.last().map(|s| s.action.clone())
                && recovery::repeated(&turn.steps, &last)
            {
                turn.record(Action::done(notes::REPEATING), recovery::repeat_outcome());
            }
        }
        Err(super::observe::out_of_steps(turn, self.settings.max_steps))
    }

    /// Apply one action. Returns `Some(answer)` when the turn is over.
    pub(super) async fn apply(
        &self,
        turn: &mut Turn<'_>,
        action: Action,
    ) -> Result<Option<String>> {
        if self.refuse_unseen(turn, &action)? {
            return Ok(None);
        }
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
}
