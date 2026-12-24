//! One Stop, wherever it comes from ([`Stopper::stop`]): what is said, any
//! listening but the wake word's, the foreground's turns and cards, and what
//! the screen shows of them. What it ended is its one line in the log: fixed
//! words only, never his words or anything on the screen.

use crate::confirm::UiConfirmer;
use crate::transfers::Transfers;
use crate::voice::{Voice, order};
use crate::{StopSource, UiEvent};
use cc_core::workers::Coordinator;
use std::sync::Arc;

/// What a Stop ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ended {
    /// A line being said, or waiting to be.
    pub speech: bool,
    /// Any listening but for the wake word: a recording, its transcription or
    /// the checks after it, an open follow-up or carry-on window.
    pub listening: bool,
    /// A foreground turn, running or queued.
    pub turn: bool,
    /// A foreground step waiting on its card.
    pub cards: bool,
    /// A background task the assistant chose by itself.
    pub background: bool,
}

/// The log line: "stop (shortcut): ended speech, listening", in the order of
/// [`Ended`]'s fields, or "stop (tray): ended nothing".
pub fn line(from: StopSource, ended: Ended) -> String {
    let from = match from {
        StopSource::Shortcut => "shortcut",
        StopSource::Button => "button",
        StopSource::Tray => "tray",
        StopSource::Voice => "voice",
        StopSource::Pipe => "pipe",
        StopSource::Unsaid => "unsaid",
    };
    let parts = [
        (ended.speech, "speech"),
        (ended.listening, "listening"),
        (ended.turn, "turn"),
        (ended.cards, "cards"),
        (ended.background, "chosen background task"),
    ];
    let mut names: Vec<_> = parts.iter().filter(|p| p.0).map(|p| p.1).collect();
    if names.is_empty() {
        names.push("nothing");
    }
    format!("stop ({from}): ended {}", names.join(", "))
}

/// Said after Stop while a task goes on that the assistant took to the
/// background by itself (aloud once per task; shown each time).
pub const STILL_RUNNING: &str =
    "Your background task is still running. To end it, say: stop the background task.";

/// What a Stop acts on.
pub(super) struct Stopper<'a> {
    pub coordinator: &'a Coordinator,
    pub confirmer: &'a UiConfirmer,
    pub voice: &'a Arc<Voice>,
    pub ui: &'a async_channel::Sender<UiEvent>,
    pub transfers: Option<&'a Transfers>,
}

impl Stopper<'_> {
    /// Stop the foreground, tell the UI its whole resting state, and log what
    /// ended. Harmless with nothing running: the UI is told all the same, so
    /// anything stale on the screen goes.
    pub async fn stop(&self, from: StopSource) {
        let Self {
            coordinator,
            confirmer,
            voice,
            ui,
            transfers,
        } = self;
        let turn = coordinator.foreground_pending();
        let cards = confirmer.foreground_waiting();
        // Before the voice counts this Stop: a request the back desk failed is
        // either on his screen by now, which the rest stops, or never comes.
        coordinator.keep_off_screen();
        // Its line is either on its way, which the voice then ends, or never said.
        if let Some(t) = transfers {
            t.stop();
        }
        // The voice first: what it was submitting at this moment is a turn
        // by now, which the rest stops, or never becomes one.
        let silenced = voice.stop();
        // One that a step of a stopped turn began just before.
        if let Some(t) = transfers {
            t.stop();
        }
        // What he is told of last is stopped too.
        let background = coordinator.stop_chosen(confirmer.background_waiting());
        // Submitted just before the voice stopped: a turn by now.
        let turn = turn || coordinator.foreground_pending();
        coordinator.cancel_all();
        confirmer.stop_all();
        if background {
            // One that waited its turn is gone without an event: the resting
            // state sent next shows the count as it is now.
            let left = coordinator.background_pending();
            let _ = ui.send(UiEvent::Background(left)).await;
        }
        // Before the cue and the words: what he sees rests at once.
        let _ = ui.send(UiEvent::Stopped(voice.resting())).await;
        // After the stop has cleared the speaker; once per stop.
        voice.stop_key_cue();
        let _ = ui.send(UiEvent::Notice("Stopped.".into())).await;
        // One he never asked to have out of sight goes on there.
        if coordinator.has_chosen() {
            let _ = ui.send(UiEvent::Notice(STILL_RUNNING.into())).await;
            // Said once per task, so a second Stop is silent, and without the
            // follow-up window: after a Stop only the wake word is listened for.
            // Decided with the line: never after the task's own end was said.
            let _deciding = voice.deciding();
            if coordinator.tell_of_chosen() {
                let voice = (*voice).clone();
                order::begin(async move { voice.inform(STILL_RUNNING).await });
            }
        }
        let ended = Ended {
            speech: silenced.speech,
            listening: silenced.listening,
            turn,
            cards,
            background,
        };
        tracing::info!("{}", line(from, ended));
    }
}

/// Whether `said` is nothing but a stop ("stop", "please stop", "stop it"):
/// then it is one even with nothing running, never a request for the model.
/// "Stop the music" is a request.
pub(crate) fn is_bare_stop(said: &str) -> bool {
    let words: Vec<String> = said
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|w| !w.is_empty() && w != "please")
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    matches!(
        words.as_slice(),
        ["stop"] | ["stop", "stop"] | ["stop", "it" | "that" | "now" | "everything"]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stop_alone_is_one_with_nothing_running() {
        for stop in ["stop", "Stop!", "Stop it.", "please stop", "Stop, please."] {
            assert!(is_bare_stop(stop), "{stop}");
        }
        for request in [
            "",
            "please",
            "stop the music",
            "stop the background task",
            "never mind",
            "what is a stop codon",
            "don't stop",
        ] {
            assert!(!is_bare_stop(request), "{request}");
        }
    }

    #[test]
    fn the_line_says_where_it_came_from_and_what_it_ended() {
        let all = Ended {
            speech: true,
            listening: true,
            turn: true,
            cards: true,
            background: true,
        };
        assert_eq!(
            line(StopSource::Shortcut, all),
            "stop (shortcut): ended speech, listening, turn, cards, chosen background task"
        );
        for (from, name) in [
            (StopSource::Shortcut, "shortcut"),
            (StopSource::Button, "button"),
            (StopSource::Tray, "tray"),
            (StopSource::Voice, "voice"),
            (StopSource::Pipe, "pipe"),
            (StopSource::Unsaid, "unsaid"),
        ] {
            let nothing = line(from, Ended::default());
            assert_eq!(nothing, format!("stop ({name}): ended nothing"));
        }
        let listening = Ended {
            listening: true,
            ..Ended::default()
        };
        assert_eq!(
            line(StopSource::Button, listening),
            "stop (button): ended listening"
        );
    }
}
