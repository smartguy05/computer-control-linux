//! Delivers what is due: voice, cards (or notifications without the overlay) and
//! the back desk.

use super::phrases::{self, Answer};
use super::runner::{Deliver, Runner};
use crate::background::Hub;
use crate::voice::Voice;
use crate::{Notifier, UiEvent};
use async_trait::async_trait;
use cc_core::action::risk::Consent;
use cc_core::config::ScheduleConfig;
use cc_core::schedule::{Job, JobKind, NewJob, Schedule};
use cc_core::spoken::{MAX_WORDS, lower_first, naming};
use cc_core::workers::Coordinator;
use jiff::{SignedDuration, ZonedDateTime};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// Card ids start here, above the hand-offs'.
pub const CARD_BASE: u64 = 1 << 41;

/// "Snooze" and "done" mean the last reminder for this long.
const ANSWER_FOR: Duration = Duration::from_secs(300);

/// Lets the startup greeting go first.
const START_DELAY: Duration = Duration::from_secs(8);

enum Card {
    Reminder(String),
    Missed(Job),
    /// A task just scheduled: all of what it will do, only to be read.
    Set,
}

pub struct Reminders {
    me: Weak<Self>,
    schedule: Arc<Schedule>,
    cfg: ScheduleConfig,
    ui: async_channel::Sender<UiEvent>,
    voice: Arc<Voice>,
    coordinator: Arc<Coordinator>,
    hub: Option<Arc<Hub>>,
    /// Carries the cards as notifications while the overlay cannot show
    /// cards (before v3, or no overlay: `Notifier::wanted`).
    notifier: Option<Arc<dyn Notifier>>,
    next: AtomicU64,
    open: Mutex<HashMap<u64, Card>>,
    last: Mutex<Option<(Instant, u64)>>,
}

impl Reminders {
    pub fn new(
        schedule: Arc<Schedule>,
        cfg: ScheduleConfig,
        ui: async_channel::Sender<UiEvent>,
        voice: Arc<Voice>,
        coordinator: Arc<Coordinator>,
        hub: Option<Arc<Hub>>,
        notifier: Option<Arc<dyn Notifier>>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            schedule,
            cfg,
            ui,
            voice,
            coordinator,
            hub,
            notifier,
            next: AtomicU64::new(CARD_BASE),
            open: Mutex::default(),
            last: Mutex::default(),
        })
    }

    /// Start looking for things that are due.
    pub fn start_runner(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        let runner = Runner::new(self.schedule.clone(), self.cfg.missed_after_minutes);
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(START_DELAY).await;
            runner.run(me).await;
        })
    }

    pub fn owns(id: u64) -> bool {
        id >= CARD_BASE
    }

    async fn show(&self, title: &str, text: &str, card: Card) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let buttons: Vec<String> = match &card {
            Card::Reminder(_) => vec![
                "done=Done".into(),
                format!("snooze=Snooze {} min", self.cfg.snooze_minutes.max(1)),
            ],
            Card::Missed(_) => vec!["run=Run now".into(), "skip=Skip".into()],
            Card::Set => vec!["ok=OK".into()],
        };
        self.open.lock().unwrap().insert(id, card);
        let _ = self
            .ui
            .send(UiEvent::HandOff {
                id,
                title: title.into(),
                summary: text.into(),
                buttons: buttons.clone(),
            })
            .await;
        if let Some(me) = self.me.upgrade()
            && let Some(notifier) = self.notifier.clone().filter(|n| n.wanted())
        {
            let (title, text) = (title.to_string(), text.to_string());
            tokio::spawn(async move {
                if let Some(key) = notifier.notify(&title, &text, &buttons).await {
                    // An overlay that came meanwhile shows its card too.
                    let _ = me.ui.try_send(UiEvent::DismissCard(id));
                    me.card(id, &key).await;
                }
            });
        }
        id
    }

    /// A task was scheduled: `message` is the tool's, with the whole task and
    /// its time. Only its short name is said.
    pub async fn set(&self, message: &str) {
        self.show("Scheduled task", message, Card::Set).await;
    }

    fn say(&self, line: String) {
        let voice = self.voice.clone();
        tokio::spawn(async move { voice.speak(&line).await });
    }

    /// A card's button.
    pub async fn card(&self, id: u64, button: &str) {
        let card = self.open.lock().unwrap().remove(&id);
        match card {
            Some(Card::Reminder(text)) if button == "snooze" => self.snooze(text, None),
            Some(Card::Missed(job)) if button == "run" => self.start(&job).await,
            _ => {}
        }
    }

    fn snooze(&self, text: String, minutes: Option<u32>) {
        let minutes = minutes.unwrap_or(self.cfg.snooze_minutes).max(1);
        let now = ZonedDateTime::now();
        let wait = SignedDuration::from_mins(i64::from(minutes));
        let new = NewJob {
            kind: JobKind::Reminder,
            text,
            title: String::new(),
            at: now.timestamp().checked_add(wait).ok(),
            repeat: None,
            downloads: false,
            programs: false,
        };
        self.say(match self.schedule.add(new, &now) {
            Ok(_) if minutes == 1 => "Okay, again in a minute.".into(),
            Ok(_) => format!("Okay, again in {minutes} minutes."),
            Err(e) => {
                tracing::warn!("snooze: {e}");
                "Sorry, I couldn't snooze that.".into()
            }
        });
    }

    /// Whether a reminder was just delivered and may still be answered
    /// ("snooze", "done"): nothing else should be asked meanwhile.
    pub fn is_delivering(&self) -> bool {
        self.last
            .lock()
            .unwrap()
            .is_some_and(|(at, _)| at.elapsed() <= ANSWER_FOR)
    }

    /// "Snooze" or "done" right after a reminder. Returns true if that is what it was.
    pub fn intercept(&self, text: &str) -> bool {
        let Some((at, id)) = *self.last.lock().unwrap() else {
            return false;
        };
        if at.elapsed() > ANSWER_FOR {
            return false;
        }
        let Some(answer) = phrases::answer(text) else {
            return false;
        };
        let Some(Card::Reminder(text)) = self.open.lock().unwrap().remove(&id) else {
            return false;
        };
        *self.last.lock().unwrap() = None;
        let _ = self.ui.try_send(UiEvent::DismissCard(id));
        if let Answer::Snooze(minutes) = answer {
            self.snooze(text, minutes);
        }
        true
    }
}

/// "`before` NAME.", or `without` when the task's name does not fit.
fn about(job: &Job, before: &str, without: &str) -> String {
    let room = MAX_WORDS.saturating_sub(before.split_whitespace().count());
    job.spoken_name(room)
        .and_then(|name| naming(before, &lower_first(&name), ""))
        .unwrap_or(without.into())
}

/// Said when a task could not start: its short name, never its whole text
/// (that is on the panel).
fn could_not_run(job: &Job) -> String {
    about(
        job,
        "Background tasks are off, so I couldn't",
        "Background tasks are off, so a scheduled task could not run.",
    )
}

/// Said when a task's time passed while the computer was off; its card has
/// the whole text and the button.
fn missed(job: &Job) -> String {
    about(
        job,
        "While you were away, I missed a task:",
        "While you were away, I missed a scheduled task.",
    )
}

#[async_trait]
impl Deliver for Reminders {
    async fn remind(&self, jobs: &[Job], missed: bool) {
        let texts: Vec<&str> = jobs.iter().map(|j| j.text.as_str()).collect();
        let text = texts.join("; ");
        let (title, line) = if missed {
            (
                "While you were away",
                format!("While you were away, I had a reminder for you: {text}"),
            )
        } else {
            ("Reminder", format!("Here's your reminder: {text}"))
        };
        let id = self.show(title, &text, Card::Reminder(text.clone())).await;
        *self.last.lock().unwrap() = Some((Instant::now(), id));
        self.say(line);
    }

    async fn start(&self, job: &Job) {
        let consent = Consent {
            download: job.downloads,
            program: job.programs,
        };
        match self.coordinator.submit_scheduled(&job.text, consent) {
            Some(_) => {
                if let Some(hub) = &self.hub {
                    hub.refresh_count(Duration::from_millis(50));
                }
            }
            None => {
                let why = "Background tasks are off, so a scheduled task could not run";
                let _ = self
                    .ui
                    .send(UiEvent::Notice(format!("{why}: {}", job.text)))
                    .await;
                self.say(could_not_run(job));
            }
        }
    }

    async fn missed_task(&self, job: &Job) {
        self.show(
            &format!("Missed while you were away: {}", job.name()),
            &job.text,
            Card::Missed(job.clone()),
        )
        .await;
        self.say(missed(job));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_is_named_not_read_out() {
        let mut job = Job {
            id: 1,
            kind: JobKind::Task,
            text: "Find the latest stable production release of FreeBSD on the official \
                   freebsd.org website and download its ISO to ~/Downloads."
                .into(),
            title: "download FreeBSD".into(),
            next: jiff::Timestamp::UNIX_EPOCH,
            downloads: false,
            programs: false,
            repeat: None,
        };
        assert_eq!(
            missed(&job),
            "While you were away, I missed a task: download FreeBSD."
        );
        assert_eq!(
            could_not_run(&job),
            "Background tasks are off, so I couldn't download FreeBSD."
        );
        job.title.clear();
        for line in [missed(&job), could_not_run(&job)] {
            assert!(line.split_whitespace().count() <= 15, "{line}");
            assert!(!line.contains('~'), "{line}");
        }
    }
}
