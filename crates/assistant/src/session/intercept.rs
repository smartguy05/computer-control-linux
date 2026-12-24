//! Requests the session answers itself before they reach an agent: nothing at
//! all while a spoken approval is being asked (its answer must not also be a
//! request) except a stop, which stops the turn the Stop key's way (a "Juniper,
//! stop" that cut the question off), "snooze" or "done" to the reminder just
//! heard, an answer to the one background step waiting for approval
//! (`approve::background_reply`: the same rules as a spoken question, so a
//! high-risk step needs "yes, pay it", asked once; a stop said while a
//! foreground turn runs is that turn's, not the step's), "no, do it here" to a task
//! the assistant chose the background for (`Coordinator::bring_here`) and "never
//! mind" (`Coordinator::call_off`), "show me" and "stop the background task", and the spoken adjustments ("talk slower", "say that
//! again", `voice::adjust`), which never fire while a question is open: not
//! the floor's, a report's, the retry offer's or a background step's. Those
//! are opt-in (`voice.spoken_adjustments`, the eyes-free profile) and taken
//! only where replies are spoken (`Voice::takes_adjustments`); otherwise they
//! are requests like any other. Last, a stop said to the running turn, or said
//! alone ("stop", "please stop"), is the Stop key's (`session::stop`).
//! `controls.rs` tells the voice beforehand which words are taken here at once:
//! a new kind of them goes there too.

use super::retry::Taken;
use super::stop::is_bare_stop;
use crate::approve::{Reply, background_reply};
use crate::background::{Hub, Intercepted};
use crate::confirm::UiConfirmer;
use crate::schedule::Reminders;
use crate::voice::{Voice, order};
use crate::{StopSource, UiCommand};
use cc_core::action::risk::Risk;
use cc_core::session::{Answer, interpret};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// Said when "stop the background task" stopped it.
pub const STOPPED_BACKGROUND: &str = "Okay, I stopped your background task.";

/// Said when he wants none of a task the assistant took to the background.
pub const CALLED_OFF: &str = "Okay, I stopped that.";

/// Shown when something is submitted while a spoken question waits for its answer.
const WAITING_FOR_ANSWER: &str =
    "I'm waiting for your answer to my question first. Say yes or no, or press Stop.";

/// The stronger-model retry offer, and the coordinator a yes to it goes to (and
/// "no, do it here"). Weak: the coordinator holds this interceptor.
pub(super) struct Retries {
    pub offer: Arc<super::retry::Offer>,
    pub coordinator: std::sync::Weak<cc_core::workers::Coordinator>,
}

/// The coordinator's interceptor: true when `text` was answered here (as a
/// command sent on `cmds`) and must not start a turn.
pub(super) fn interceptor(
    hub: Option<&Arc<Hub>>,
    reminders: Option<&Arc<Reminders>>,
    cmds: mpsc::UnboundedSender<UiCommand>,
    confirm: Arc<UiConfirmer>,
    voice: Arc<Voice>,
    retries: Retries,
    reporter: Option<Arc<crate::report::Reporter>>,
) -> Arc<dyn Fn(&str) -> bool + Send + Sync> {
    let weak = hub.map(Arc::downgrade);
    let floor = voice.floor();
    // Weak, like the reminders: nothing here should keep the voice alive.
    let voice = Arc::downgrade(&voice);
    // Weak: the reminders hold the coordinator, which holds this.
    let reminders = reminders.map(Arc::downgrade);
    // The background step that was last asked "to be sure" (asked once).
    let sure_asked = Mutex::new(None);
    Arc::new(move |said: &str| {
        // "Stop that, Juniper": his name for it, wherever he says it, is no part
        // of what is taken here. A request keeps it.
        let text = &match voice.upgrade() {
            Some(voice) => voice.without_name(said),
            None => said.to_string(),
        };
        // A spoken question is being asked: whatever arrives now (the
        // hands-free loop, the panel) is held back, never a new request; a stop
        // stops the turn.
        if floor.is_asking() {
            if interpret(text, Risk::Normal) == Answer::Stop {
                tracing::info!("stopped by a request while a spoken approval is asked");
                let _ = cmds.send(UiCommand::StopFrom(StopSource::Voice));
                return true;
            }
            tracing::info!("held back a request while a spoken approval is open");
            if let Some(voice) = voice.upgrade() {
                voice.notice(WAITING_FOR_ANSWER);
            }
            return true;
        }
        // The background step that asked aloud, if one waits for its answer.
        let background = confirm.only_background_step();
        // The spoken adjustments are answered here at all (opt-in, spoken).
        let adjusting = voice.upgrade().is_some_and(|v| v.takes_adjustments());
        // "Slower", "say that again" right after "try again with a stronger
        // model?": answered, and the offer stays open for the yes after it.
        if adjusting
            && retries.offer.is_open()
            && background.is_none()
            && let Some(command) = crate::voice::voice_command(text)
            && let Some(voice) = voice.upgrade()
        {
            voice.adjust(command);
            return true;
        }
        // A yes or no to "try again with a stronger model?". After the spoken
        // question above, which must never lose its answer to this.
        match retries.offer.take(text, adjusting) {
            Some(Taken::Retry(request)) => {
                if let Some(c) = retries.coordinator.upgrade() {
                    tracing::info!("retrying the last request on the stronger model");
                    c.submit_strong(&request);
                }
                return true;
            }
            Some(Taken::Declined) => {
                if let Some(voice) = voice.upgrade() {
                    order::begin(async move { voice.speak("Okay.").await });
                }
                // The retry goes first; a report may be offered after its no.
                if let Some(r) = &reporter {
                    r.retry_declined();
                }
                return true;
            }
            // "Pardon?": the offer was the last reply; it stays open.
            Some(Taken::Again) => {
                if let Some(voice) = voice.upgrade() {
                    voice.adjust(crate::voice::VoiceCommand::Repeat);
                }
                return true;
            }
            None => {}
        }
        // "Report a problem", or a complaint after trouble: the user's own
        // words only (the model's never come through here).
        if let Some(r) = &reporter
            && r.intercept(said)
        {
            return true;
        }
        // "Talk slower", "say that again", "shorter answers": after every
        // spoken question above, answered here without a model call, and
        // never while a background step waits for its answer (its "say that
        // again" asks that question again, below).
        if adjusting
            && background.is_none()
            && let Some(command) = crate::voice::voice_command(text)
            && let Some(voice) = voice.upgrade()
        {
            voice.adjust(command);
            return true;
        }
        // "Snooze" / "done" answers the reminder just heard.
        if let Some(r) = reminders.as_ref().and_then(|r| r.upgrade())
            && r.intercept(text)
        {
            return true;
        }
        // "Stop" the Stop key's way, after everything it could answer: said to
        // the running turn, or alone with nothing running.
        let stops = || {
            let running = retries.coordinator.upgrade();
            let stop = is_bare_stop(text) || running.is_some_and(|c| c.stops_foreground(text));
            if stop {
                let _ = cmds.send(UiCommand::StopFrom(StopSource::Voice));
            }
            stop
        };
        let Some(hub) = weak.as_ref().and_then(|w| w.upgrade()) else {
            return stops();
        };
        // "No, do it here": the task the assistant chose the background for
        // comes to his screen. Before the answers to a step of it below, where
        // the "no" would only skip that step.
        if let Some(c) = retries.coordinator.upgrade() {
            let asking = confirm.background_waiting();
            if c.bring_here(text, asking) {
                tracing::info!("a background task was brought to the user's screen");
                hub.refresh_count(std::time::Duration::from_millis(100));
                return true;
            }
            // "Never mind" right after its line. A step that asks him takes a
            // no itself, below.
            if !asking && say_if(&voice, CALLED_OFF, || c.call_off(text, false)) {
                tracing::info!("a background task was called off");
                hub.refresh_count(std::time::Duration::from_millis(100));
                return true;
            }
        }
        // "Stop" while the foreground is at work is about that, as the Stop key,
        // never the answer that ends the background step's task (unless he
        // names it). With the foreground at rest it is that answer, below.
        let foreground = || {
            let running = retries.coordinator.upgrade();
            running.is_some_and(|c| c.foreground_pending()) || confirm.foreground_waiting()
        };
        if background.is_some()
            && foreground()
            && !retries
                .coordinator
                .upgrade()
                .is_some_and(|c| c.names_background_stop(text))
            && stops()
        {
            return true;
        }
        // An answer to the background step that asked aloud.
        if let Some((id, action, previous, about)) = background {
            let asked = *sure_asked.lock().unwrap() == Some(id);
            let reply = background_reply(text, &action, previous.as_ref(), &about, asked);
            if matches!(reply, Reply::ToBeSure(_)) {
                *sure_asked.lock().unwrap() = Some(id);
            }
            match reply {
                Reply::Answer(decision) => {
                    // A stop ends its task: heard, as by "stop the
                    // background task", with the question silent.
                    if decision == cc_core::session::Decision::Stop {
                        say_if(&voice, STOPPED_BACKGROUND, || {
                            if let Some(c) = retries.coordinator.upgrade() {
                                c.call_off_running();
                            }
                            confirm.answer(id, decision);
                            true
                        });
                    } else {
                        let _ = cmds.send(UiCommand::Confirm { id, decision });
                    }
                    return true;
                }
                Reply::AskAgain(line) | Reply::ToBeSure(line) => {
                    if let Some(voice) = voice.upgrade() {
                        voice.notice(line.clone());
                        // The question's own hush: an answer stops it too.
                        let hush = confirm.background_hush(id).unwrap_or_default();
                        order::begin(async move { voice.ask_until(&line, &hush).await });
                    }
                    return true;
                }
                Reply::NotAnAnswer => {}
            }
        }
        match hub.intercept(text) {
            Intercepted::ShowMe(id) => {
                let _ = cmds.send(UiCommand::Card {
                    id,
                    button: "show".into(),
                });
                true
            }
            Intercepted::OpenPage(id) => {
                let _ = cmds.send(UiCommand::Card {
                    id,
                    button: "open".into(),
                });
                true
            }
            Intercepted::StopBackground => {
                // Heard: one short line once its tasks and their question are
                // silent, never the panel's notice alone (the command's).
                say_if(&voice, STOPPED_BACKGROUND, || {
                    if let Some(c) = retries.coordinator.upgrade() {
                        c.cancel_background();
                    }
                    confirm.stop_background();
                    hub.stop_waits();
                    true
                });
                let _ = cmds.send(UiCommand::StopBackground);
                true
            }
            Intercepted::No => stops(),
        }
    })
}

/// Do `stop` and, if it did anything, say `line`: nothing the stopped task
/// still had to say comes after it. Whether it did.
fn say_if(voice: &std::sync::Weak<Voice>, line: &'static str, stop: impl FnOnce() -> bool) -> bool {
    let Some(voice) = voice.upgrade() else {
        return stop();
    };
    let _deciding = voice.deciding();
    let stopped = stop();
    if stopped {
        let voice = voice.clone();
        order::begin(async move { voice.speak(line).await });
    }
    stopped
}
