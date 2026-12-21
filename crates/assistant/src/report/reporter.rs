//! The session's reporter: follows the turns, tells the trouble detector what
//! happened, and when it offers (or the user asks) puts the questions and
//! sends the report. Built only when `report.enabled` ([`super::wanted`]).
//!
//! What it is told, and from where (never from the model):
//! - finished turns and their errors (`AgentEvent`s, `session/events.rs`); a
//!   background task that ended in an error counts as a failed hand-off (the
//!   user was told it failed); a retried request's turn is the retry's end;
//! - the user's own submitted words (`session/intercept.rs`): a direct request
//!   ("report a problem") or a complaint ("that didn't work");
//! - the retry offer declined (`Taken::Declined`), "I didn't catch that", and a
//!   crash on the last run (`Parts::crashed`).
//!
//! It never offers while a spoken question is asked or listening, a reminder
//! was just delivered, or the stronger-model retry waits for its answer.

use super::consent::{Consent, PICTURE_BUTTONS};
use super::facts::{facts, hidden_names};
use super::send::{NOT_SET_UP_NOTICE, Sender, Sent};
use super::{About, SEND_BUTTON, SKIP_BUTTON, offer_question, picture_question, setup_problem};
use crate::memory::TurnLog;
use crate::{Parts, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::Config;
use cc_core::event::WorkerId;
use cc_core::privacy::Policy;
use cc_core::report::{
    Detector, Ended, Moment, Offer, Outbox, Reason, RetryEnd, Rules, Signal, Trouble, TurnFacts,
    build, is_report_request,
};
use cc_core::traits::Desktop;
use cc_core::workers::is_background;
use jiff::Timestamp;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

/// How many recent turns go in a report.
const RECENT: usize = 5;
/// Lets the greeting go first.
const START_DELAY: Duration = Duration::from_secs(8);
/// How often queued reports are tried again.
const FLUSH_EVERY: Duration = Duration::from_secs(15 * 60);

/// What else is going on, from the session: a reminder just delivered, the
/// retry offer open.
#[derive(Debug, Clone, Copy, Default)]
pub struct Elsewhere {
    pub reminder: bool,
    pub retry_open: bool,
}

struct State {
    detector: Detector,
    log: TurnLog,
    errors: HashMap<WorkerId, String>,
    recent: VecDeque<TurnFacts>,
}

/// See the module docs.
pub struct Reporter {
    cfg: Config,
    about: About,
    sender: Option<Sender>,
    problem: Option<String>,
    consent: Consent,
    desktop: Option<Arc<dyn Desktop>>,
    privacy: Arc<Policy>,
    state: Mutex<State>,
    /// A report's questions are being asked (one at a time).
    busy: AtomicBool,
    /// The user was told reporting is not set up (once).
    told: AtomicBool,
    elsewhere: OnceLock<Arc<dyn Fn() -> Elsewhere + Send + Sync>>,
    me: Weak<Self>,
}

/// Clears `busy` when the questions are over.
struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Reporter {
    /// The reporter for `cfg`, or `None` when reports are off. Its tracker is
    /// `parts.reports` (tests), else GitHub with the `github` token; without
    /// a repository or token it can only explain that (`setup_problem`).
    pub(crate) fn new(cfg: &Config, parts: &Parts, consent: Consent) -> Option<Arc<Self>> {
        if !super::wanted(cfg) {
            return None;
        }
        let (sender, problem) = match &parts.reports {
            Some(host) => (
                Some(Sender {
                    tracker: host.tracker.clone(),
                    outbox: Outbox::open(&host.dir),
                }),
                None,
            ),
            None => build_sender(cfg, parts),
        };
        Some(Arc::new_cyclic(|me| Self {
            cfg: cfg.clone(),
            about: parts.about.clone(),
            sender,
            problem,
            consent,
            desktop: parts.desktop.clone(),
            privacy: parts.privacy.clone(),
            state: Mutex::new(State {
                detector: Detector::new(Rules::new(cfg.report.max_per_day)),
                log: TurnLog::default(),
                errors: HashMap::new(),
                recent: VecDeque::new(),
            }),
            busy: AtomicBool::new(false),
            told: AtomicBool::new(false),
            elsewhere: OnceLock::new(),
            me: me.clone(),
        }))
    }

    /// Tell the reporter how to see what else is going on.
    pub fn watch(&self, f: Arc<dyn Fn() -> Elsewhere + Send + Sync>) {
        let _ = self.elsewhere.set(f);
    }

    /// Start: the setup notice for the helper, the last run's crash, and the
    /// outbox sent now and then.
    pub fn start(&self, crashed: bool) {
        if let Some(problem) = &self.problem {
            tracing::warn!("{problem}");
            let _ = self.consent.ui.try_send(UiEvent::Notice(problem.clone()));
        }
        if crashed {
            self.observe(Signal::Crashed);
        }
        let me = self.me.clone();
        tokio::spawn(async move {
            tokio::time::sleep(START_DELAY).await;
            loop {
                let Some(r) = me.upgrade() else { return };
                if let Some(sender) = &r.sender
                    && sender.flush().await
                {
                    r.not_set_up().await;
                }
                r.maybe_offer();
                drop(r);
                tokio::time::sleep(FLUSH_EVERY).await;
            }
        });
    }

    /// A card's button (`UiCommand::Card` for an id [`Consent::owns`]).
    pub fn card(&self, id: u64, button: &str) {
        self.consent.answer(id, button);
    }

    /// Follow an agent event; a finished turn may lead to an offer.
    pub fn on_event(&self, e: &AgentEvent) {
        let signal = {
            let mut s = self.state.lock().unwrap();
            if let AgentEvent::Error { worker, message } = e {
                s.errors.insert(*worker, message.clone());
            }
            let Some(turn) = s.log.on_event(e) else {
                return;
            };
            let error = s.errors.remove(&e.worker());
            let ended = match &error {
                Some(msg) => Trouble::of(msg).map_or(Ended::Cancelled, Ended::Failed),
                None => Ended::Ok,
            };
            let retried = turn.request.contains(crate::session::retry::RETRY_NOTE);
            let request = turn
                .request
                .split(crate::session::retry::RETRY_NOTE)
                .next()
                .unwrap_or_default()
                .trim()
                .to_string();
            if turn.foreground && ended != Ended::Cancelled {
                s.recent.push_back(TurnFacts {
                    said: request.clone(),
                    ok: ended == Ended::Ok,
                    failure: error.map(|m| format!("(Couldn't finish: {m}.)")),
                    steps: turn.steps.clone(),
                });
                while s.recent.len() > RECENT {
                    s.recent.pop_front();
                }
            }
            let background = !turn.foreground || is_background(e.worker());
            match (retried, ended) {
                (true, Ended::Ok) => Signal::Retry(RetryEnd::Succeeded),
                (true, Ended::Failed(_)) => Signal::Retry(RetryEnd::Failed),
                (_, Ended::Failed(_)) if background => Signal::HandOffFailed { request },
                _ => Signal::Turn {
                    request,
                    ended,
                    foreground: turn.foreground,
                },
            }
        };
        self.observe(signal);
        self.maybe_offer();
    }

    /// The user submitted `text`. True when it was taken here: a request for
    /// a report, or a complaint that leads to an offer.
    pub fn intercept(&self, text: &str) -> bool {
        if is_report_request(text, self.cfg.report.helper()) {
            tracing::info!("the user asked for a problem report");
            if !self.busy.swap(true, Ordering::SeqCst)
                && let Some(me) = self.me.upgrade()
            {
                tokio::spawn(async move { me.run(None).await });
            }
            return true;
        }
        self.observe(Signal::Said(text.to_string()));
        self.maybe_offer()
    }

    /// The retry offer was declined.
    pub fn retry_declined(&self) {
        self.observe(Signal::Retry(RetryEnd::Declined));
        self.maybe_offer();
    }

    /// Speech was not understood.
    pub fn not_caught(&self) {
        self.observe(Signal::NotCaught);
        self.maybe_offer();
    }

    fn observe(&self, signal: Signal) {
        self.state
            .lock()
            .unwrap()
            .detector
            .observe(signal, Timestamp::now());
    }

    /// Offer a report if one is due and nothing else is going on. True when
    /// an offer was started.
    fn maybe_offer(&self) -> bool {
        let floor = &self.consent.floor;
        let other = self.elsewhere.get().map(|f| f()).unwrap_or_default();
        let moment = Moment {
            asking: floor.is_asking() || floor.is_open(),
            reminder: other.reminder,
            retry_open: other.retry_open,
            reports_today: self.sender.as_ref().map_or(0, Sender::today),
        };
        if self.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        let offer = self
            .state
            .lock()
            .unwrap()
            .detector
            .offer(Timestamp::now(), moment);
        match (offer, self.me.upgrade()) {
            (Some(offer), Some(me)) => {
                tracing::info!("offering a problem report: {:?}", offer.reason);
                tokio::spawn(async move { me.run(Some(offer)).await });
                true
            }
            _ => {
                self.busy.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    /// Ask, and send on a yes. `offer`: `None` when the user asked.
    async fn run(self: Arc<Self>, offer: Option<Offer>) {
        let _busy = Busy(&self.busy);
        // Spoken: nothing submitted meanwhile is a request.
        let _asking = self.consent.aloud().then(|| self.consent.floor.asking());
        let helper = self.cfg.report.helper().to_string();
        let Some(sender) = &self.sender else {
            self.consent.say(super::NOT_SET_UP_LINE).await;
            return;
        };
        if offer.is_none() && sender.today() >= self.cfg.report.max_per_day {
            let line =
                format!("I've already told {helper} about problems today. I'll leave it for now.");
            self.consent.say(&line).await;
            return;
        }
        let title = format!("Tell {helper}?");
        let q = offer_question(&helper, offer.is_none());
        if !self
            .consent
            .ask(&q, &title, [SEND_BUTTON, SKIP_BUTTON])
            .await
        {
            if offer.is_some() {
                self.state
                    .lock()
                    .unwrap()
                    .detector
                    .declined(Timestamp::now());
            }
            self.consent.declined().await;
            return;
        }
        let picture = self.picture().await;
        let report = self.report(offer.as_ref());
        let sent = sender.send(&report, picture.as_deref()).await;
        self.state
            .lock()
            .unwrap()
            .detector
            .reported(Timestamp::now());
        if sent == Sent::NotSetUp {
            let _ = self
                .consent
                .ui
                .send(UiEvent::Notice(NOT_SET_UP_NOTICE.into()))
                .await;
            self.told.store(true, Ordering::SeqCst);
        }
        self.consent.say(&sent.line(&helper)).await;
    }

    /// The second question, and the screenshot after its yes (taken through
    /// `Desktop`, hidden apps blurred, never the back desk). `None` without a
    /// files repository or a screen.
    async fn picture(&self) -> Option<Vec<u8>> {
        let desktop = self
            .desktop
            .as_ref()
            .filter(|_| self.cfg.report.pictures())?;
        let q = picture_question();
        if !self
            .consent
            .ask(&q, "A picture of the screen?", PICTURE_BUTTONS)
            .await
        {
            return None;
        }
        match desktop.screenshot().await {
            Ok(shot) => Some(shot.jpeg),
            Err(e) => {
                tracing::warn!("problem report: no screenshot: {e}");
                None
            }
        }
    }

    /// The redacted report: the reason, the recent turns, and what went wrong
    /// that is not among them (a background task).
    fn report(&self, offer: Option<&Offer>) -> cc_core::report::Report {
        let turns: Vec<TurnFacts> = self.state.lock().unwrap().recent.iter().cloned().collect();
        let reason = offer.map_or(Reason::Asked, |o| o.reason);
        let others: Vec<String> = offer
            .map(|o| o.evidence.clone())
            .unwrap_or_default()
            .into_iter()
            .filter(|r| !turns.iter().any(|t| &t.said == r))
            .collect();
        let note = if others.is_empty() {
            String::new()
        } else {
            format!("Also went wrong: \"{}\".", others.join("\", \""))
        };
        let hidden = hidden_names(&self.privacy.sensitive());
        build(&facts(&self.cfg, &self.about, reason, &note, turns, hidden))
    }

    /// The tracker refused the token or repository: tell the user once.
    async fn not_set_up(&self) {
        if self.told.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = self
            .consent
            .ui
            .send(UiEvent::Notice(NOT_SET_UP_NOTICE.into()))
            .await;
        self.consent.voice.speak(super::NOT_SET_UP_LINE).await;
    }
}

/// The GitHub tracker and the outbox in the data folder, or why there is none.
fn build_sender(cfg: &Config, parts: &Parts) -> (Option<Sender>, Option<String>) {
    let token = parts
        .secrets
        .named("github")
        .filter(|t| !t.trim().is_empty());
    if let Some(problem) = setup_problem(cfg, token.is_some()) {
        return (None, Some(problem));
    }
    let r = &cfg.report;
    let tracker =
        cc_providers::github::GitHub::new(token.unwrap_or_default(), &r.repo, &r.files_repo, None);
    let dir = cc_core::config::data_dir().map(|d| d.join("reports"));
    match (tracker, dir) {
        (Ok(t), Ok(dir)) => (
            Some(Sender {
                tracker: Arc::new(t),
                outbox: Outbox::open(&dir),
            }),
            None,
        ),
        (Err(e), _) | (_, Err(e)) => (None, Some(format!("Problem reports: {e}"))),
    }
}
