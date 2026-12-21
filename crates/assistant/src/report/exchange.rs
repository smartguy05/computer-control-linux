//! One report's exchange with the user: the question (and the picture
//! question), and on a yes the report built, sent or queued, and the line
//! after it. The Stop key ends it at any point with nothing sent and nothing
//! more said.

use super::consent::{PICTURE_BUTTONS, Said};
use super::facts::{facts, hidden_names};
use super::reporter::{Busy, Reporter};
use super::send::{NOT_SET_UP_NOTICE, Sent};
use super::{
    NOT_SET_UP_LINE, PICTURE_DECLINED_LINE, SEND_BUTTON, SKIP_BUTTON, no_room_line, offer_question,
    picture_question, waiting_line,
};
use crate::UiEvent;
use cc_core::report::{Offer, Reason, Report, TurnFacts, build};
use cc_core::session::question::WONT_DO;
use jiff::Timestamp;
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl Reporter {
    /// Ask, and send on a yes. `offer`: `None` when the user asked.
    pub(super) async fn run(self: Arc<Self>, offer: Option<Offer>) {
        let _busy = Busy(&self.busy);
        // Spoken: nothing submitted meanwhile is a request.
        let _asking = self.consent.aloud().then(|| self.consent.floor.asking());
        let helper = self.cfg.report.helper().to_string();
        let Some(sender) = &self.sender else {
            self.consent.say(NOT_SET_UP_LINE).await;
            return;
        };
        if offer.is_none() && sender.today() >= self.cfg.report.max_per_day {
            // Never "told" when nothing reached the helper yet, never
            // "waiting" when nothing waits.
            let line = if sender.sent_today() > 0 {
                format!("I've already told {helper} about problems today. I'll leave it for now.")
            } else if sender.queued_today() > 0 {
                waiting_line(&helper)
            } else {
                no_room_line(&helper)
            };
            self.consent.say(&line).await;
            return;
        }
        // One spoken question at a time: an approval being asked goes first.
        let Ok(_turn) = self.consent.hold().await else {
            self.declined(offer.is_some());
            return;
        };
        let title = format!("Tell {helper}?");
        let reason = offer.as_ref().map_or(Reason::Asked, |o| o.reason);
        let q = offer_question(&helper, reason);
        let buttons = [SEND_BUTTON, SKIP_BUTTON];
        match self.consent.ask(&q, &title, buttons, WONT_DO).await {
            Said::Yes => {}
            said => {
                self.declined(offer.is_some());
                if said == Said::No {
                    self.consent.declined().await;
                }
                return;
            }
        }
        let Ok(picture) = self.picture().await else {
            // Stopped at the picture question: nothing is sent.
            self.declined(offer.is_some());
            return;
        };
        let report = self.report(offer.as_ref());
        let sent = sender.send(&report, picture.as_deref()).await;
        self.update(|d| match sent {
            // The outbox counts it from now on.
            Sent::Delivered | Sent::Queued => d.reported(Timestamp::now()),
            Sent::NotSetUp | Sent::Dropped => d.not_sent(Timestamp::now()),
        });
        if sent == Sent::NotSetUp {
            let _ = self
                .consent
                .ui
                .send(UiEvent::Notice(NOT_SET_UP_NOTICE.into()))
                .await;
            // No more offers this session: he can't fix it.
            self.told.store(true, Ordering::SeqCst);
        }
        self.consent.say(&sent.line(&helper)).await;
    }

    /// No (or Stop) to an offer: the cool-down starts. A direct request
    /// declined changes nothing.
    fn declined(&self, offered: bool) {
        if offered {
            self.update(|d| d.declined(Timestamp::now()));
        }
    }

    /// The second question, and the screenshot after its yes (taken through
    /// `Desktop` with every sensitive app blurred, allowed for now or not
    /// (`Policy::strict`), never the back desk). `Ok(None)`
    /// without a files repository or a screen, or after anything but a yes;
    /// `Err` when the Stop key, a spoken stop or a refusal of sending at all
    /// ("no, don't send anything") ended it.
    async fn picture(&self) -> Result<Option<Vec<u8>>, ()> {
        let Some(desktop) = self.desktop.as_ref().filter(|_| self.cfg.report.pictures()) else {
            return Ok(None);
        };
        let q = picture_question();
        let title = "A picture of the screen?";
        match self
            .consent
            .ask(&q, title, PICTURE_BUTTONS, PICTURE_DECLINED_LINE)
            .await
        {
            Said::Yes => {}
            Said::No => return Ok(None),
            Said::Stopped => return Err(()),
        }
        // Every app marked sensitive is blurred, even one he allowed for now:
        // this picture leaves the machine.
        let _strict = self.privacy.strict();
        match desktop.screenshot().await {
            Ok(shot) => Ok(Some(shot.jpeg)),
            Err(e) => {
                tracing::warn!("problem report: no screenshot: {e}");
                Ok(None)
            }
        }
    }

    /// The redacted report: the reason, the recent turns, and what went wrong
    /// that is not among them (a background task).
    fn report(&self, offer: Option<&Offer>) -> Report {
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
    pub(super) async fn not_set_up(&self) {
        if self.told.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = self
            .consent
            .ui
            .send(UiEvent::Notice(NOT_SET_UP_NOTICE.into()))
            .await;
        self.consent.voice.speak(NOT_SET_UP_LINE).await;
    }
}
