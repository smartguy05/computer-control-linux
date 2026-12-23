//! A background task inherits the consent of the request that started it, and
//! never takes one from its own text (the owner's rule, 2026-12-23).

use cc_core::action::risk::Consent;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::Desktop;
use cc_core::workers::{AgentFactory, Coordinator};
use cc_core::{Action, AgentEvent};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

const YES: Consent = Consent { download: true };
const NO: Consent = Consent { download: false };
const DOWNLOAD: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Download"}"#;
const DONE: &str = r#"{"action":"done","message":"Finished."}"#;
const WHICH: &str = r#"{"action":"done","message":"Do you mean FreeBSD?"}"#;

/// Who asked about a step.
type Asked = Arc<Mutex<Vec<WorkerId>>>;

struct Notes(Asked);

#[async_trait::async_trait]
impl Confirmer for Notes {
    async fn confirm(&self, worker: WorkerId, _: &Action) -> Decision {
        self.0.lock().unwrap().push(worker);
        Decision::Skip
    }
}

fn factory(asked: &Asked, replies: &'static [&'static str]) -> AgentFactory {
    let asked = asked.clone();
    Arc::new(move || Agent {
        model: Arc::new(MockModel::new(replies.iter().copied())),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: Arc::new(Notes(asked.clone())),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Risky,
            pace: cc_core::Pace::Responsive,
            max_steps: 4,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

struct Desk {
    coordinator: Coordinator,
    events: mpsc::UnboundedReceiver<AgentEvent>,
    asked: Asked,
}

impl Desk {
    /// `front` answers for the assistant he talks to, `back` for the back
    /// desk (`None`: there is none).
    fn new(front: &'static [&'static str], back: Option<&'static [&'static str]>) -> Self {
        let asked = Asked::default();
        let (tx, events) = mpsc::unbounded_channel();
        let back = back.map(|replies| factory(&asked, replies));
        let coordinator = Coordinator::with_background(factory(&asked, front), back, tx);
        Self {
            coordinator,
            events,
            asked,
        }
    }

    /// Its questions, once `worker` is done.
    async fn asked_by(&mut self, worker: WorkerId) -> Vec<WorkerId> {
        loop {
            let e = tokio::time::timeout(Duration::from_secs(5), self.events.recv());
            let e = e.await.expect("timed out").expect("channel open");
            if matches!(e, AgentEvent::Finished { worker: w } if w == worker) {
                // The next task may have asked already.
                let mut asked = self.asked.lock().unwrap();
                let (his, others) = asked.iter().partition(|w| **w == worker);
                *asked = others;
                return his;
            }
        }
    }
}

const BACK: Option<&[&str]> = Some(&[DOWNLOAD, DONE]);

#[tokio::test]
async fn his_own_words_for_a_background_task_decide() {
    for (request, asks) in [
        ("in the background, download the FreeBSD ISO", false),
        ("in the background, look up the FreeBSD ISO", true),
    ] {
        let mut d = Desk::new(&[DONE], BACK);
        let id = d.coordinator.submit(request);
        assert_eq!(d.asked_by(id).await.len(), usize::from(asks), "{request}");
    }
}

/// With a back desk and, without one, on an assistant beside him.
#[tokio::test]
async fn a_task_the_assistant_starts_inherits_his_consent() {
    for back in [BACK, None] {
        for (consent, asks) in [(YES, false), (NO, true)] {
            let mut d = Desk::new(&[DOWNLOAD, DONE], back);
            let task = "Download the FreeBSD ISO, the user asked for it";
            let id = d
                .coordinator
                .start_background(task, consent)
                .unwrap()
                .worker;
            let asked = d.asked_by(id).await;
            assert_eq!(asked.len(), usize::from(asks), "{back:?} {consent:?}");
        }
    }
}

#[tokio::test]
async fn a_scheduled_task_has_only_the_consent_kept_with_it() {
    for (consent, asks) in [(YES, false), (NO, true)] {
        let mut d = Desk::new(&[DONE], BACK);
        let task = "Download the newspaper";
        let id = d.coordinator.submit_scheduled(task, consent).unwrap();
        assert_eq!(d.asked_by(id).await.len(), usize::from(asks), "{consent:?}");
    }
}

/// Two tasks in the queue: one's consent is not the other's.
#[tokio::test]
async fn consent_stays_with_its_task() {
    let mut d = Desk::new(&[DONE], BACK);
    let first = d.coordinator.start_background("Get it", YES).unwrap();
    let second = d.coordinator.start_background("Get it", NO).unwrap();
    assert!(d.asked_by(first.worker).await.is_empty());
    assert_eq!(d.asked_by(second.worker).await, [second.worker]);
}

/// "Download the BSD ISO in the background" / "Do you mean FreeBSD?" / "yes":
/// the task ended with its question, and his answer goes on with his request.
#[tokio::test]
async fn his_answer_to_a_task_s_question_keeps_what_he_asked_for() {
    for (consent, asks) in [(YES, false), (NO, true)] {
        let mut d = Desk::new(&[DOWNLOAD, DONE], Some(&[WHICH]));
        let task = d.coordinator.start_background("Get the BSD ISO", consent);
        assert!(d.asked_by(task.unwrap().worker).await.is_empty());
        // The question reaches him just after the task's end.
        while d.coordinator.background_pending() > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let id = d.coordinator.submit("yes");
        assert_eq!(d.asked_by(id).await.len(), usize::from(asks), "{consent:?}");
    }
}
