//! Always knowing the state (SPEC §5.2) while a foreground turn runs: the
//! `working` tone once at its start (when nothing is being said), "Still
//! working on it." after a silence ([`super::still`]), and the optional idle
//! reminder of the wake word ([`super::idle`]).

use super::idle::{IdleReminder, reminder};
use super::still::{self, Patience, STILL_WORKING};
use super::{Tone, Voice};
use cc_core::config::VoiceMode;
use std::sync::Arc;
use std::time::Duration;

/// How often the idle reminder looks at the clock.
const IDLE_TICK: Duration = Duration::from_secs(15);

/// Whether a question waits for the user elsewhere (a card on screen).
pub type Waiting = Arc<dyn Fn() -> bool + Send + Sync>;

impl Voice {
    /// A foreground turn started: the working tone, unless something is being
    /// said, and the "still working" timer until [`turn_ended`](Self::turn_ended).
    pub(crate) fn turn_started(self: &Arc<Self>, patience: Patience, waiting: Waiting) {
        self.touch();
        if !self.is_speaking() {
            self.chime(Tone::Working);
        }
        if self.cfg.voice.mode != VoiceMode::Pipeline || !self.says_lines() {
            return;
        }
        let me = self.clone();
        let timer = tokio::spawn(async move {
            still::watch(
                patience,
                || me.last_line_at(),
                || !me.is_speaking() && !me.floor.is_asking() && !waiting(),
                || me.say(STILL_WORKING, false),
            )
            .await;
        });
        if let Some(old) = self.working.lock().unwrap().replace(timer) {
            old.abort();
        }
    }

    /// The foreground turn ended, however it ended.
    pub(crate) fn turn_ended(&self) {
        self.touch();
        if let Some(timer) = self.working.lock().unwrap().take() {
            timer.abort();
        }
    }

    /// Whether a foreground turn is running.
    fn turn_running(&self) -> bool {
        self.working
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|t| !t.is_finished())
    }

    /// `voice.idle_reminder_minutes` (0 = off): "Say 'Juniper' when you need
    /// me." after that long with nothing said or done. Only with a wake word.
    pub(crate) fn start_idle_reminder(self: &Arc<Self>) {
        let minutes = self.cfg.voice.idle_reminder_minutes;
        let Some(line) = reminder(self.wake_phrase()).filter(|_| minutes > 0) else {
            return;
        };
        let me = self.clone();
        tokio::spawn(async move {
            let mut idle = IdleReminder::new(minutes, tokio::time::Instant::now());
            let mut seen = *me.activity.lock().unwrap();
            loop {
                tokio::time::sleep(IDLE_TICK).await;
                let latest = *me.activity.lock().unwrap();
                if latest != seen {
                    idle.activity(latest);
                    seen = latest;
                }
                let busy = me.turn_running() || me.is_speaking() || me.floor.is_asking();
                if !busy && idle.due(tokio::time::Instant::now()) {
                    me.say(&line, false).await;
                    seen = *me.activity.lock().unwrap();
                }
            }
        });
    }
}
