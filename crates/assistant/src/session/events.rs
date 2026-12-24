//! The fan-out of agent events: to the background hub, the narrator, the turn
//! log (and from it the learner), the voice and the UI.

use super::begun::{Begun, Decided, Promised};
use crate::UiEvent;
use crate::approve::Telling;
use crate::background::Hub;
use crate::memory::{Learner, TurnLog};
use crate::narrate::ANOTHER_WAY;
use crate::narrate::cue::{Cue, StepCues};
use crate::schedule::Reminders;
use crate::transfers::{AtReply, Transfers};
use crate::voice::{Now, Patience, Tone, Voice, order};
use cc_core::AgentEvent;
use cc_core::StepPlan;
use cc_core::event::WorkerId;
use std::collections::HashSet;
use std::future::Future;
use std::sync::{Arc, Weak};
use tokio::sync::mpsc;

/// Said when a task he was told would run out of sight cannot: the back desk
/// did not start.
pub const HERE_INSTEAD: &str = "I'll do that on your screen instead.";

/// The longest this task takes to notice an event, on a busy computer.
const WAKES: std::time::Duration = std::time::Duration::from_millis(250);

/// Carry every agent event to the panel and the speaker, until the UI channel
/// closes or the agents are gone.
pub(super) async fn fan_out(
    mut events_rx: mpsc::UnboundedReceiver<AgentEvent>,
    ui: async_channel::Sender<UiEvent>,
    voice: Arc<Voice>,
    hub: Option<Arc<Hub>>,
    learner: Option<Arc<Learner>>,
    announce: bool,
    after: After,
) {
    let After {
        retry,
        reporter,
        mut narrator,
        waiting,
        cues,
        patience,
        reminders,
        mut telling,
        transfers,
    } = after;
    // The primary assistant's step announcements (the only ones, `Narrator`)
    // that would pile up are dropped.
    let mut pacer = crate::narrate::steps::StepPacer::default();
    let mut turns = TurnLog::default();
    // Turns that ended without a word: the memory may still answer them.
    let mut unanswered: HashSet<WorkerId> = HashSet::new();
    // The foreground request now running, for the retry offer.
    let mut request = String::new();
    let mut begun = Begun::default();
    let mut promised = Promised::default();
    // No later than when the event was sent: when the one before it that was
    // waited for came. What a download writes is told from older files by it.
    let mut sent = std::time::SystemTime::now();
    loop {
        let (waits, asked) = (events_rx.is_empty(), std::time::SystemTime::now());
        let Some(mut event) = telling.next(&mut events_rx).await else {
            break;
        };
        if waits {
            sent = asked.max(std::time::SystemTime::now() - WAKES);
        }
        // The back desk did not start: the request runs on his screen, which he
        // was told otherwise. The task ends as one that was stopped.
        let stops = voice.stops();
        if hub.as_ref().is_some_and(|h| h.redo_here(&event)) {
            tracing::warn!("the back desk did not start; the request runs on the user's screen");
            event = AgentEvent::Error {
                worker: event.worker(),
                message: cc_core::CoreError::Cancelled.to_string(),
            };
            let decided = Decided::on_his_screen(stops);
            say(&voice, None, decided, |voice| async move {
                voice.speak(HERE_INSTEAD).await
            });
        } else if matches!(event, AgentEvent::Error { .. }) && is_called_off(&hub, event.worker()) {
            // It failed just before he stopped it: he heard that it is over.
            event = AgentEvent::Error {
                worker: event.worker(),
                message: cc_core::CoreError::Cancelled.to_string(),
            };
        }
        super::timing::on_event(&voice, &event);
        // The turn acting or answering ends the carry-on window.
        voice.on_turn_event(&event);
        match &event {
            AgentEvent::Started { worker: 0, prompt } => {
                request.clone_from(prompt);
                // The working tone (once), and "Still working on it." later.
                voice.turn_started(patience, waiting.clone());
            }
            // Not all his own words: never sent again as his request.
            AgentEvent::Carried { worker: 0 } => request.clear(),
            AgentEvent::Finished { worker: 0 } => voice.turn_ended(),
            _ => {}
        }
        // A step waits for its announcement (`narrate::cue`): one cue for each
        // input step the agent runs unasked, in order; a new turn starts afresh.
        if let Some(cues) = &cues
            && matches!(
                event,
                AgentEvent::Started { .. } | AgentEvent::Finished { .. }
            )
        {
            cues.reset(event.worker());
        }
        let stops = voice.stops();
        let decided = Decided::now(&event, stops);
        let promise = promised.by(&event).map(|task| (&hub, task));
        if begun.is_stopped(&event, stops) {
            // Only what keeps count of the turns, and the panel's history.
            if let Some(r) = &reporter {
                r.on_stopped_event(&event);
            }
            turns.on_event(&event);
            unanswered.remove(&event.worker());
            if matches!(event, AgentEvent::Finished { worker: 0 }) {
                voice.end_stream();
            }
            if ui.send(UiEvent::Agent(event)).await.is_err() {
                break;
            }
            continue;
        }
        if let Some(t) = &transfers {
            t.on_event(&event, sent, stops);
        }
        let wants_cue = cues.is_some() && runs_unasked(&event);
        // Sent at the announcement's first audio, when one is spoken.
        let mut heard_at = None;
        let mut cued = || -> Option<crate::voice::Started> {
            if !wants_cue {
                return None;
            }
            let (tx, rx) = tokio::sync::oneshot::channel();
            heard_at = Some(rx);
            Some(tx)
        };
        // A foreground request that did not finish says so (and may offer a retry
        // on the stronger model). Spoken as a reply: a plain "yes" works after it.
        let offered = retry.as_ref().is_some_and(|r| {
            !request.is_empty()
                && crate::narrate::failure::is_step_limit(&event)
                && r.offer.make(&request, &error_text(&event), r.open)
        });
        if let Some(line) = crate::narrate::failure::line(&event, offered) {
            // The tone first, then the words (never in place of them).
            voice.chime(Tone::Failed);
            say(&voice, None, decided, move |voice| async move {
                voice.finish(&line).await
            });
        }
        // After the retry offer above, so a report is never offered with it.
        if let Some(r) = &reporter {
            r.on_event(&event);
        }
        if let Some(hub) = &hub {
            hub.on_event(&event).await;
            hub.told_end(&event);
        }
        // Nothing is said of a background task he called off, however late.
        let task = Some((&hub, event.worker()));
        let quiet = cc_core::workers::is_background(event.worker()) && !announce;
        if let Some(line) = crate::narrate::confirmation(&event) {
            say(&voice, promise, decided, move |voice| async move {
                voice.speak(&line).await
            });
        }
        if let Some(reminders) = &reminders
            && let AgentEvent::ToolOutput { name, message, .. } = &event
            && name == "schedule"
            && cc_tools::schedule::sets_task(message)
            && let Some(reminders) = reminders.upgrade()
        {
            let message = message.clone();
            tokio::spawn(async move { reminders.set(&message).await });
        }
        let finished = turns.on_event(&event);
        let wordless =
            matches!(event, AgentEvent::Finished { .. }) && unanswered.remove(&event.worker());
        if let Some(turn) = finished
            && !turn.model_worded
            && let Some(learner) = &learner
        {
            let (learner, ui, voice) = (learner.clone(), ui.clone(), voice.clone());
            tokio::spawn(async move {
                let (said, opened) = (turn.request.clone(), turn.opened.clone());
                let told = learn(learner.clone(), ui, voice.clone(), said, opened, stops).await;
                if wordless
                    && !told
                    && let Some(now) = decided.still(&voice)
                {
                    now.narrate(ANOTHER_WAY).await;
                }
                learner.note(&turn).await;
            });
        } else if wordless {
            say(&voice, None, decided, move |voice| async move {
                voice.narrate(ANOTHER_WAY).await
            });
        }
        // How a turn that started a download ends is said at the download's end.
        let at_reply = match (&event, &transfers) {
            (AgentEvent::Reply { worker, text }, Some(t)) => t.at_reply(*worker, text),
            _ => AtReply::Say,
        };
        let line = narrator.line(&event).filter(|_| at_reply == AtReply::Say);
        if line.as_deref() == Some(ANOTHER_WAY) && learner.is_some() {
            // "Remember that …" is answered by the memory, after the turn.
            unanswered.insert(event.worker());
        } else if let Some(line) = line
            && !quiet
        {
            if !narrator.was_step() {
                let started = cued();
                say(&voice, task, decided, move |voice| async move {
                    voice.narrate_cued(&line, started).await
                });
            } else if pacer.admit(std::time::Instant::now(), voice.is_busy()) {
                let started = cued();
                say(&voice, task, decided, move |voice| async move {
                    voice.announce(&line, started).await
                });
            }
        }
        if wants_cue && let Some(cues) = &cues {
            cues.push(event.worker(), heard_at.map_or(Cue::Silent, Cue::Spoken));
        }
        // A foreground answer is spoken as the model writes it; its `Reply`
        // then only ends that line.
        match &event {
            // Not known yet whether it is to be said.
            AgentEvent::ReplyDelta { worker, .. }
                if transfers.as_ref().is_some_and(|t| t.may_hold(*worker)) => {}
            AgentEvent::ReplyDelta { text, .. } => write_on(&voice, decided, text),
            AgentEvent::ReplyAbandoned { .. } => voice.reply_abandoned(),
            // However the turn ended, its line takes no more text.
            AgentEvent::Finished { worker: 0 } => {
                voice.end_stream();
            }
            _ => {}
        }
        // Only the primary assistant's answer streams: another's ends no line.
        if let AgentEvent::Reply { worker: 0, text } = &event
            && voice.end_stream()
        {
            // Spoken as it streamed: it finishes by itself.
            voice.reply_streamed(text);
        } else if let AgentEvent::Reply { text, .. } = &event
            && !quiet
        {
            // Only what the user is waiting for keeps the microphone open
            // without a word; a background result must be spoken to do so.
            let background = cc_core::workers::is_background(event.worker());
            // A background task ends in one short line (and where its file
            // is); the whole summary is on its card.
            let text = match (at_reply, hub.as_ref().filter(|_| background)) {
                // Done working all the same: he may go on.
                (AtReply::Hold, _) => String::new(),
                (AtReply::Instead(line), _) => line,
                (AtReply::Say, Some(hub)) => hub.end_line(text),
                (AtReply::Say, None) => text.clone(),
            };
            say(&voice, task, decided, move |voice| async move {
                if background {
                    voice.speak(&text).await;
                } else {
                    voice.finish(&text).await;
                }
            });
        }
        if ui.send(UiEvent::Agent(event)).await.is_err() {
            break;
        }
    }
}

/// Say something `decided` just now, unless he stopped since, or called off the
/// background task it is about (`task`, with the hub that knows). It is handed
/// to the voice before this returns (it does not wait for it), so lines keep
/// their events' order (`voice::order`).
fn say<F>(
    voice: &Arc<Voice>,
    task: Option<(&Option<Arc<Hub>>, WorkerId)>,
    decided: Decided,
    line: impl FnOnce(Now) -> F,
) where
    F: Future<Output = ()> + Send + 'static,
{
    let _deciding = voice.deciding();
    let gone = task.is_some_and(|(hub, task)| is_called_off(hub, task));
    if !gone && let Some(now) = decided.still(voice) {
        order::begin(line(now));
    }
}

/// More of the answer being written, unless he stopped since.
fn write_on(voice: &Arc<Voice>, decided: Decided, text: &str) {
    let _deciding = voice.deciding();
    if let Some(now) = decided.still(voice) {
        now.reply_delta(text);
    }
}

fn is_called_off(hub: &Option<Arc<Hub>>, task: WorkerId) -> bool {
    hub.as_ref().is_some_and(|h| h.was_called_off(task))
}

/// What follows a turn's end (the retry offer, then the problem reporter), and
/// what is said while it runs.
pub(super) struct After {
    pub retry: Option<Retry>,
    pub reporter: Option<Arc<crate::report::Reporter>>,
    /// Narrates out-of-sight work, and the steps with `voice.narrate_steps`.
    pub narrator: crate::narrate::Narrator,
    /// A foreground step waits on its card (no "still working" then).
    pub waiting: crate::voice::Waiting,
    /// With `voice.narrate_steps`: what each unasked step waits for.
    pub cues: Option<Arc<StepCues>>,
    /// When "Still working on it." is due (`Parts::patience`).
    pub patience: Patience,
    /// Shows a scheduled task's whole text on a card. Weak: it holds the
    /// coordinator, whose end ends the fan-out.
    pub reminders: Option<Weak<Reminders>>,
    /// The downloads and copies under way (`Parts::transfers`).
    pub transfers: Option<Arc<Transfers>>,
    /// Knows which events were told: questions and cards come after them.
    pub telling: Telling,
}

/// An input step the agent runs without asking: it goes through
/// `Confirmer::before_input`, which takes one cue for it.
fn runs_unasked(event: &AgentEvent) -> bool {
    matches!(event, AgentEvent::Planned { action, plan: StepPlan::Runs, .. }
        if action.action.needs_input())
}

/// The retry offer after a request runs out of steps, and how long it stays open.
pub(super) struct Retry {
    pub offer: Arc<super::retry::Offer>,
    pub open: std::time::Duration,
}

fn error_text(event: &AgentEvent) -> String {
    match event {
        AgentEvent::Error { message, .. } => message.clone(),
        _ => String::new(),
    }
}

/// Learn from something the user said, and tell them what was kept. Whether
/// they were told anything. `stops`: the Stops (`Voice::stops`) when they said
/// it; after another one it is kept and shown, but not said (a line would also
/// open the follow-up window).
pub(super) async fn learn(
    learner: Arc<Learner>,
    ui: async_channel::Sender<UiEvent>,
    voice: Arc<Voice>,
    said: String,
    opened: Vec<String>,
    stops: u64,
) -> bool {
    let learned = learner.heard(&said, &opened).await;
    if let Some(learned) = &learned {
        if !learned.detail.is_empty() {
            let _ = ui.send(UiEvent::Notice(learned.detail.clone())).await;
        }
        // Like a reply, so "no, forget that" works right after.
        if let Some(now) = voice.unless_stopped_since(stops) {
            now.speak(&learned.line).await;
        }
    }
    learned.is_some()
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
