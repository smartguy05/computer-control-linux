//! Which words the session acts on by itself right now, for the voice
//! (`Voice::recognise_controls`): what `intercept.rs` would take, asked
//! beforehand and without doing any of it.

use crate::confirm::UiConfirmer;
use cc_core::workers::Coordinator;

/// Whether `text` is, whole, such a phrase: a stop alone, one that names the background task while there is one
/// (`background::is_stop_background`), an answer to the background step that
/// waits for him, or what [`Coordinator::would_take`] takes.
#[cfg_attr(not(test), expect(dead_code, reason = "not wired to the voice yet"))]
pub(super) fn is_control(_text: &str, _coordinator: &Coordinator, _cards: &UiConfirmer) -> bool {
    todo!("recognise it")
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
        let cards = Arc::new(UiConfirmer::without_countdown(async_channel::unbounded().0));
        (coordinator, cards)
    }

    #[tokio::test]
    async fn with_nothing_running_only_a_stop_alone_is_one() {
        let (c, cards) = desk();
        assert!(is_control("Stop.", &c, &cards));
        for said in [
            HERE,
            "yes",
            "no",
            "stop the background task",
            "stop the music",
            "open my email",
        ] {
            assert!(!is_control(said, &c, &cards), "{said}");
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
            assert!(is_control(said, &c, &cards), "{said}");
        }
        for said in [
            "yes",
            "stop the music",
            "did you stop the background task?",
            "stop that and open my email",
        ] {
            assert!(!is_control(said, &c, &cards), "{said}");
        }
        assert!(c.has_chosen(), "nothing was done");
    }

    /// A task he asked for there: named, it is one at any time.
    #[tokio::test]
    async fn a_yes_or_no_to_the_step_that_waits_is() {
        let (c, cards) = desk();
        c.submit("in the background, find a flight");
        assert!(is_control("stop the background task", &c, &cards));
        assert!(!is_control("yes", &c, &cards), "nothing is asked");
        let asks = cards.clone();
        tokio::spawn(async move {
            let step = Action::done("Click Next");
            asks.review(HANDED_BASE, &step, "goes on").await
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(cards.background_waiting());
        for said in ["yes", "no"] {
            assert!(is_control(said, &c, &cards), "{said}");
        }
        assert!(!is_control("what's the weather", &c, &cards));
        assert!(cards.background_waiting(), "nothing was answered");
    }
}
