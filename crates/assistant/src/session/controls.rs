//! Which words the session acts on by itself right now, for the voice
//! (`Voice::recognise_controls`): what `intercept.rs` would take, asked
//! beforehand and without doing any of it.

use super::retry::Offer;
use super::stop::is_bare_stop;
use crate::approve::{Reply, background_reply};
use crate::confirm::UiConfirmer;
use cc_core::session::Decision;
use cc_core::workers::{Coordinator, is_plain_answer};

/// Whether `text` is, whole, such a phrase: a stop alone, one that names the
/// background tasks ([`Coordinator::stops_background`]), an answer to the
/// background step that waits for him or to the open `offer` of a retry, or what
/// [`Coordinator::would_take`] takes.
pub(super) fn is_control(
    text: &str,
    coordinator: &Coordinator,
    cards: &UiConfirmer,
    offer: &Offer,
) -> bool {
    is_bare_stop(text)
        || coordinator.stops_background(text)
        || coordinator.would_take(text, cards.background_waiting())
        || answers_the_step(text, cards)
        || offer.is_open() && is_plain_answer(text)
}

/// Whether `text` is a yes to the one background step that waits for him, or a
/// plain no: a longer answer may go on ("no, the other …").
fn answers_the_step(text: &str, cards: &UiConfirmer) -> bool {
    cards
        .only_background_step()
        .is_some_and(|(_, action, previous, about)| {
            let reply = background_reply(text, &action, previous.as_ref(), &about, false);
            is_plain_answer(text) || reply == Reply::Answer(Decision::Run)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::Action;
    use cc_core::action::risk::Consent;
    use cc_core::session::{Agent, AutoConfirm, Confirmer, ToolBox};
    use cc_core::testing::MockModel;
    use cc_core::workers::{AgentFactory, HANDED_BASE};
    use std::sync::Arc;
    use std::time::Duration;

    const HERE: &str = "Actually do that here instead of the background.";

    /// A coordinator whose turns never end, and the cards.
    fn desk() -> (Coordinator, Arc<UiConfirmer>) {
        let factory: AgentFactory = Arc::new(|| Agent {
            model: Arc::new(MockModel::new(["{}"]).delayed(Duration::from_secs(600))),
            desktop: None,
            tools: ToolBox::new(Vec::new()),
            confirmer: Arc::new(AutoConfirm),
            settings: Default::default(),
            history: Default::default(),
            context: None,
            privacy: None,
        });
        let events = tokio::sync::mpsc::unbounded_channel().0;
        let coordinator = Coordinator::with_background(factory.clone(), Some(factory), events);
        let (ui, shown) = async_channel::unbounded();
        // Open for the whole test: a card that cannot be shown is a Stop.
        std::mem::forget(shown);
        let cards = Arc::new(UiConfirmer::without_countdown(ui));
        (coordinator, cards)
    }

    #[tokio::test]
    async fn with_nothing_running_only_a_stop_alone_is_one() {
        let (c, cards) = desk();
        assert!(is_control("Stop.", &c, &cards, &Offer::default()));
        for said in [
            HERE,
            "yes",
            "no",
            "stop the background task",
            "stop the music",
            "open my email",
        ] {
            assert!(!is_control(said, &c, &cards, &Offer::default()), "{said}");
        }
    }

    #[tokio::test]
    async fn what_he_says_about_the_task_is() {
        let (c, cards) = desk();
        let task = "download the free BSD ISO";
        c.start_chosen(task, Consent::FILE).expect("started");
        tokio::time::sleep(Duration::from_millis(50)).await;
        for said in [
            HERE,
            "stop that download",
            "never mind",
            "actually, stop the background task",
        ] {
            assert!(is_control(said, &c, &cards, &Offer::default()), "{said}");
        }
        for said in [
            "yes",
            "stop the music",
            "did you stop the background task?",
            "stop that and open my email",
        ] {
            assert!(!is_control(said, &c, &cards, &Offer::default()), "{said}");
        }
        assert!(c.has_chosen(), "nothing was done");
    }

    /// A task he asked for there: named, it is one at any time.
    #[tokio::test]
    async fn a_yes_or_no_to_the_step_that_waits_is() {
        let (c, cards) = desk();
        c.submit("in the background, find a flight");
        assert!(is_control(
            "stop the background task",
            &c,
            &cards,
            &Offer::default()
        ));
        assert!(
            !is_control("yes", &c, &cards, &Offer::default()),
            "nothing is asked"
        );
        let asks = cards.clone();
        tokio::spawn(async move {
            let step = Action::done("Click Next");
            asks.review(HANDED_BASE, &step, "goes on").await
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(cards.background_waiting());
        for said in ["yes", "no"] {
            assert!(is_control(said, &c, &cards, &Offer::default()), "{said}");
        }
        assert!(!is_control(
            "what's the weather",
            &c,
            &cards,
            &Offer::default()
        ));
        assert!(cards.background_waiting(), "nothing was answered");
    }

    /// "Want me to try again with a stronger model?" / "yes".
    #[tokio::test]
    async fn a_yes_or_no_to_the_offer_of_a_retry_is() {
        let (c, cards) = desk();
        let offer = Offer::default();
        assert!(!is_control("yes", &c, &cards, &offer), "nothing offered");
        offer.make("find it", "it ran out", Duration::from_secs(30));
        for said in ["yes", "Yes please.", "no", "no thanks"] {
            assert!(is_control(said, &c, &cards, &offer), "{said}");
        }
        assert!(!is_control("open my email", &c, &cards, &offer));
        assert!(offer.is_open(), "nothing was answered");
    }
}
