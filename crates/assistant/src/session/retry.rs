//! The offer after a request ran out of steps: "Want me to try again with a
//! stronger model?" The next thing the user says answers it, if it is a yes or a
//! no; "say that again" asks it again and keeps it open; anything else drops
//! the offer and is a request as usual.

use cc_core::action::risk::Risk;
use cc_core::session::{Answer, interpret_for};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Marks a retry's request, so a retry that fails is not offered again.
pub(crate) const RETRY_NOTE: &str = "(An earlier attempt did not finish:";

/// What the next words do to an open offer.
#[derive(Debug, PartialEq, Eq)]
pub enum Taken {
    /// Yes: run this request on the stronger model.
    Retry(String),
    /// No: nothing more to do.
    Declined,
    /// "Say that again", "pardon?": say the offer again; it stays open.
    Again,
}

#[derive(Debug)]
struct Pending {
    request: String,
    why: String,
    until: Instant,
}

/// At most one open offer.
#[derive(Debug, Default)]
pub struct Offer {
    pending: Mutex<Option<Pending>>,
}

impl Offer {
    /// Offer to retry `request`, which failed because of `why`, for `open`.
    /// False (nothing offered) for a request that was itself a retry.
    pub fn make(&self, request: &str, why: &str, open: Duration) -> bool {
        if request.contains(RETRY_NOTE) {
            return false;
        }
        *self.pending.lock().unwrap() = Some(Pending {
            request: request.to_string(),
            why: why.to_string(),
            until: Instant::now() + open,
        });
        true
    }

    /// Whether an offer is open.
    pub fn is_open(&self) -> bool {
        self.pending
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|p| Instant::now() < p.until)
    }

    /// Answer the open offer with `text`. `None` when no offer is open or `text`
    /// is not a yes or no; either way the offer is gone afterwards, except
    /// after [`Taken::Again`], which only `again` allows (the spoken
    /// adjustments are on: `voice.spoken_adjustments`).
    pub fn take(&self, text: &str, again: bool) -> Option<Taken> {
        let mut slot = self.pending.lock().unwrap();
        let pending = slot.take()?;
        if Instant::now() >= pending.until {
            return None;
        }
        let answer = if is_retry_phrase(text) {
            Answer::Run
        } else {
            interpret_for(text, Risk::Normal, &["try", "retry", "again"])
        };
        match answer {
            Answer::Run => Some(Taken::Retry(format!(
                "{}\n\n{RETRY_NOTE} {}. Try a different way.)",
                pending.request, pending.why
            ))),
            Answer::Skip | Answer::Stop => Some(Taken::Declined),
            Answer::Repeat if again => {
                *slot = Some(pending);
                Some(Taken::Again)
            }
            _ => None,
        }
    }
}

/// Whole answers that mean yes to this offer, beyond the approvals' bare "yes"
/// (a retry is harmless, and a request like "try again in Firefox" is not one).
fn is_retry_phrase(text: &str) -> bool {
    const PHRASES: &[&str] = &[
        "try again",
        "yes try again",
        "retry",
        "yes retry",
        "yes please",
        "sure",
        "go ahead",
        "do it",
        "yes do it",
        "please do",
        "yeah",
        "yep",
        "ok",
        "okay",
    ];
    let words: String = text
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c.is_whitespace() {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    PHRASES.contains(&words.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Duration = Duration::from_secs(30);

    #[test]
    fn yes_retries_with_what_went_wrong() {
        let o = Offer::default();
        assert!(o.make("find rover.au", "it used all 20 steps", OPEN));
        let Some(Taken::Retry(request)) = o.take("yes", true) else {
            panic!("a yes retries");
        };
        o.make("find rover.au", "why", OPEN);
        assert!(matches!(
            o.take("Yes, try again.", true),
            Some(Taken::Retry(_))
        ));
        o.make("find rover.au", "why", OPEN);
        assert_eq!(o.take("try again in Firefox", true), None);
        assert!(request.starts_with("find rover.au"));
        assert!(request.contains("it used all 20 steps"));
        assert!(!o.is_open(), "answered once");
    }

    #[test]
    fn no_declines_and_anything_else_drops_the_offer() {
        let o = Offer::default();
        o.make("find rover.au", "why", OPEN);
        assert_eq!(o.take("no thanks", true), Some(Taken::Declined));
        o.make("find rover.au", "why", OPEN);
        assert_eq!(o.take("open my email", true), None);
        assert_eq!(
            o.take("yes", true),
            None,
            "the offer went with the other request"
        );
    }

    #[test]
    fn say_that_again_keeps_the_offer_open_for_the_yes_after_it() {
        for again in [
            "say that again",
            "pardon?",
            "what did you say",
            "come again",
        ] {
            let o = Offer::default();
            o.make("find rover.au", "why", OPEN);
            assert_eq!(o.take(again, true), Some(Taken::Again), "{again:?}");
            assert!(o.is_open(), "{again:?} keeps the offer");
            assert!(
                matches!(o.take("yes", true), Some(Taken::Retry(_))),
                "the yes after {again:?} retries"
            );
        }
    }

    #[test]
    fn without_spoken_adjustments_say_that_again_drops_the_offer_as_before() {
        for again in ["say that again", "pardon?"] {
            let o = Offer::default();
            o.make("find rover.au", "why", OPEN);
            assert_eq!(o.take(again, false), None, "{again:?} is a request");
            assert!(!o.is_open(), "{again:?} drops the offer");
        }
    }

    #[test]
    fn a_retry_that_fails_is_not_offered_again() {
        let o = Offer::default();
        o.make("find rover.au", "why", OPEN);
        let Some(Taken::Retry(request)) = o.take("yes", true) else {
            panic!()
        };
        assert!(!o.make(&request, "again", OPEN));
        assert!(!o.is_open());
    }

    #[test]
    fn an_old_offer_is_not_answered() {
        let o = Offer::default();
        o.make("find rover.au", "why", Duration::ZERO);
        assert_eq!(o.take("yes", true), None);
    }
}
