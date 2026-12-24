//! The session's reporter: follows the turns, tells the trouble detector what
//! happened, and when it offers (or the user asks) puts the questions and
//! sends the report (`exchange.rs`). Built only when `report.enabled`
//! ([`super::wanted`]).
//!
//! What it is told, and from where (never from the model):
//! - finished turns and their errors (`AgentEvent`s, `session/events.rs`,
//!   kept in `follow.rs`);
//! - the user's own submitted words (`session/intercept.rs`): a direct request
//!   ("report a problem") is taken here; a complaint ("that didn't work") is
//!   taken only when it is nothing but a complaint, no turn is running and it
//!   leads to an offer. Anything else goes on as an ordinary request, and an
//!   offer that is due follows its turn;
//! - the retry offer declined (`Taken::Declined`), "I didn't catch that", and a
//!   crash on the last run (`Parts::crashed`).
//!
//! It never offers while another question is open (a spoken one, a
//! background step waiting for its answer, a hand-off that can be answered),
//! a foreground turn runs, a reminder was just delivered, or the
//! stronger-model retry waits for its answer; nor when reporting is not set
//! up (a direct request is still answered with why), and not again in the
//! session once the tracker refused the token or repository. The detector's
//! cool-down and offers are kept in the outbox's file across restarts.

use super::About;
use super::consent::Consent;
use super::follow::State;
use super::send::{GAVE_UP_NOTICE, Sender};
use crate::{Parts, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::Config;
use cc_core::privacy::Policy;
use cc_core::report::{
    Detector, Moment, Outbox, RetryEnd, Rules, Signal, Which, is_report_request, is_whole_complaint,
};
use cc_core::traits::Desktop;
use jiff::Timestamp;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

/// How many recent turns go in a report.
pub(super) const RECENT: usize = 5;
/// Lets the greeting go first.
const START_DELAY: Duration = Duration::from_secs(8);
/// How often the outbox is looked at (each report backs off on its own).
const FLUSH_EVERY: Duration = Duration::from_secs(15 * 60);

/// What else is going on, from the session: a reminder just delivered, the
/// retry offer open, another question waiting for an answer through the
/// interceptor (a background step, a hand-off).
#[derive(Debug, Clone, Copy, Default)]
pub struct Elsewhere {
    pub reminder: bool,
    pub retry_open: bool,
    pub question: bool,
}

/// See the module docs.
pub struct Reporter {
    pub(super) cfg: Config,
    pub(super) about: About,
    pub(super) sender: Option<Sender>,
    problem: Option<String>,
    pub(super) consent: Consent,
    pub(super) desktop: Option<Arc<dyn Desktop>>,
    pub(super) privacy: Arc<Policy>,
    pub(super) state: Mutex<State>,
    /// A report's questions are being asked (one at a time).
    pub(super) busy: AtomicBool,
    /// The user was told reporting is not set up (once); no more offers.
    pub(super) told: AtomicBool,
    elsewhere: OnceLock<Arc<dyn Fn() -> Elsewhere + Send + Sync>>,
    me: Weak<Self>,
}

/// Clears `busy` when the questions are over.
pub(super) struct Busy<'a>(pub &'a AtomicBool);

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
            None => super::send::from_config(cfg, parts),
        };
        let kept = sender
            .as_ref()
            .map(|s| s.outbox.remembered())
            .unwrap_or_default();
        let detector = Detector::recalled(Rules::new(cfg.report.max_per_day), kept);
        Some(Arc::new_cyclic(|me| Self {
            cfg: cfg.clone(),
            about: parts.about.clone(),
            sender,
            problem,
            consent,
            desktop: parts.desktop.clone(),
            privacy: parts.privacy.clone(),
            state: Mutex::new(State::new(detector)),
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
            // At start everything is tried (the network may be back), then
            // only what is due (the outbox backs off).
            let mut which = Which::All;
            loop {
                let Some(r) = me.upgrade() else { return };
                if let Some(sender) = &r.sender {
                    let done = sender.flush(which).await;
                    if done.given_up > 0 {
                        tracing::warn!("problem reports: {GAVE_UP_NOTICE}");
                        let _ = r
                            .consent
                            .ui
                            .send(UiEvent::Notice(GAVE_UP_NOTICE.into()))
                            .await;
                    }
                    if done.not_set_up {
                        r.not_set_up().await;
                    }
                }
                r.maybe_offer();
                drop(r);
                which = Which::Due;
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
        self.on_stopped_event(e);
        if matches!(e, AgentEvent::Finished { .. }) {
            self.maybe_offer();
        }
    }

    /// Follow an event of a turn he stopped: nothing is offered at its end. An
    /// offer that is due comes after a later turn.
    pub fn on_stopped_event(&self, e: &AgentEvent) {
        let signal = self.state.lock().unwrap().follow(e);
        if let Some(signal) = signal {
            self.observe(signal);
        }
    }

    /// The user submitted `text`. True when it was taken here: a request for
    /// a report, or nothing but a complaint that led to an offer (with no
    /// turn running). Anything else is still a request: false, and an offer
    /// it makes due follows its turn.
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
        if is_whole_complaint(text) && self.maybe_offer() {
            return true;
        }
        // It goes on to run: no offer until its turn has started and ended.
        self.state.lock().unwrap().expect_turn();
        false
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
        // Not set up, or refused: he can't fix it, so he is not asked.
        let Some(sender) = &self.sender else {
            return false;
        };
        if self.told.load(Ordering::SeqCst) {
            return false;
        }
        let floor = &self.consent.floor;
        let other = self.elsewhere.get().map(|f| f()).unwrap_or_default();
        let reports_today = sender.today();
        if self.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        let offer = {
            let mut s = self.state.lock().unwrap();
            let moment = Moment {
                asking: floor.is_asking() || floor.is_open() || other.question,
                turn: s.turn_running(),
                reminder: other.reminder,
                retry_open: other.retry_open,
                reports_today,
            };
            s.detector.offer(Timestamp::now(), moment)
        };
        match (offer, self.me.upgrade()) {
            (Some(offer), Some(me)) => {
                tracing::info!("offering a problem report: {:?}", offer.reason);
                self.update(|_| {});
                tokio::spawn(async move { me.run(Some(offer)).await });
                true
            }
            _ => {
                self.busy.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    /// Change the detector, and keep what it remembers for the next run.
    pub(super) fn update(&self, change: impl FnOnce(&mut Detector)) {
        let kept = {
            let mut s = self.state.lock().unwrap();
            change(&mut s.detector);
            s.detector.remembered()
        };
        if let Some(sender) = &self.sender
            && let Err(e) = sender.outbox.remember(&kept)
        {
            tracing::warn!("problem reports: {e}");
        }
    }
}
