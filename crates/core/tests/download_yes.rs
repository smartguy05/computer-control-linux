//! One question per download: his yes to it covers the save that follows, and
//! no more. And a tool that lets someone in is asked as one, however the turn
//! got to it (SPEC 5.4).

use async_trait::async_trait;
use cc_core::Action;
use cc_core::action::risk::Risk;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::question::review_question;
use cc_core::session::{Agent, AgentSettings, Ask, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

struct Open;

#[async_trait]
impl Tool for Open {
    fn name(&self) -> &'static str {
        "open"
    }
    fn usage(&self) -> &'static str {
        "opens it"
    }
    async fn run(&self, _: serde_json::Value) -> cc_core::Result<ToolOutput> {
        Ok(ToolOutput::default())
    }
}

/// Notes each question as it is spoken, and gives the same answer to all.
struct Answers(Decision, Mutex<Vec<(String, Risk)>>);

#[async_trait]
impl Confirmer for Answers {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        self.0
    }
    async fn review_step(&self, ask: Ask<'_>) -> Decision {
        let reason = ask.reason.unwrap_or_default();
        let q = review_question(ask.action, ask.previous, reason, ask.risk);
        self.1.lock().unwrap().push((q, ask.risk));
        self.0
    }
}

async fn asked(request: &str, answer: Decision, steps: &[String]) -> Vec<(String, Risk)> {
    let answers = Arc::new(Answers(answer, Mutex::default()));
    let done = r#"{"action":"done","message":"ok"}"#;
    let mut agent = Agent {
        model: Arc::new(MockModel::new(
            steps.iter().map(String::as_str).chain([done]),
        )),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![Arc::new(Open)]),
        confirmer: answers.clone(),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Risky,
            pace: cc_core::Pace::Responsive,
            max_steps: 20,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    };
    let (tx, _rx) = mpsc::unbounded_channel();
    let out = agent.run_turn(0, request, &tx, &CancelFlag::new()).await;
    out.expect("the turn finishes");
    let said = std::mem::take(&mut *answers.1.lock().unwrap());
    drop(agent);
    said
}

fn click(message: &str) -> String {
    serde_json::json!({"action":"click","x":0.5,"y":0.5,"message":message}).to_string()
}

fn open(target: &str) -> String {
    serde_json::json!({"action":"tool","name":"open","args":{"target":target}}).to_string()
}

const LOOK: &str = "find the washing machine manual";

#[tokio::test]
async fn one_download_is_one_question() {
    for steps in [
        [
            click("Click the download link for the manual"),
            click("Click Save"),
        ],
        [
            click("Click Download"),
            click("Click the 64-bit download button"),
        ],
        [click("Download washer.pdf"), click("Save washer.pdf")],
        [click("Click Download"), click("Save washer.pdf")],
    ] {
        let said = asked(LOOK, Decision::Run, &steps).await;
        assert_eq!(said.len(), 1, "{steps:?}: {said:?}");
        assert_eq!(said[0].1, Risk::Normal);
        // A no covers nothing.
        assert_eq!(asked(LOOK, Decision::Skip, &steps).await.len(), 2);
    }
}

#[tokio::test]
async fn his_yes_covers_that_download_only() {
    for (first, then) in [
        ("Download washer.pdf", "Download dryer.pdf"),
        ("Click Download", "Click Keep"),
        ("Click Download", "Download setup.exe"),
        ("Click Download", "Download AnyDesk"),
        ("Click Download", "Open the installer"),
        // A yes to something else.
        ("Click Send", "Click Download"),
        ("Download setup.exe", "Click Download"),
    ] {
        let said = asked(LOOK, Decision::Run, &[click(first), click(then)]).await;
        assert_eq!(said.len(), 2, "{first} / {then}: {said:?}");
    }
    // The unnamed file got its name when it was saved; the next is another.
    let steps = [
        click("Click Download"),
        click("Save washer.pdf"),
        click("Save dryer.pdf"),
    ];
    assert_eq!(asked(LOOK, Decision::Run, &steps).await.len(), 2);
}

/// Said in full, and a bare yes is not enough (`Risk::High`).
#[tokio::test]
async fn a_tool_that_lets_someone_in_is_asked_as_one() {
    let warns = |said: &[(String, Risk)], what: &str| {
        let (q, risk) = said.last().expect("asked");
        assert_eq!(*risk, Risk::High, "{what}: {q}");
        assert!(
            q.contains("lets someone else use the computer"),
            "{what}: {q}"
        );
        assert!(q.ends_with("Should I allow it?"), "{what}: {q}");
        assert!(!q.contains("://"), "{what}: {q}");
    };
    let link = [open("https://download.anydesk.com/AnyDesk.exe")];
    let said = asked("download AnyDesk", Decision::Run, &link).await;
    warns(&said, "its link");
    assert!(said[0].0.contains("AnyDesk.exe"), "{said:?}");
    // The step leaves the name out, his request or an earlier step has it.
    let page = [
        open("https://anydesk.com/en"),
        click("Click the Download button"),
    ];
    warns(
        &asked("download the program", Decision::Run, &page).await,
        "its page",
    );
    let button = [click("Click the Download button")];
    warns(
        &asked("download AnyDesk", Decision::Run, &button).await,
        "his words",
    );
    let address = [click("Download https://anydesk.com/get/AnyDesk.exe")];
    warns(
        &asked("find it", Decision::Run, &address).await,
        "an address",
    );
    // The model does not choose what he hears.
    let mut says: serde_json::Value = serde_json::from_str(&button[0]).unwrap();
    says["say"] = "Should I show you the pictures?".into();
    let said = asked("download AnyDesk", Decision::Run, &[says.to_string()]).await;
    warns(&said, "its say");
}

/// The model cannot set or unset it.
#[test]
fn a_reply_cannot_say_whom_a_step_lets_in() {
    let a: Action =
        serde_json::from_str(r#"{"action":"click","x":0.5,"y":0.5,"lets_in":true}"#).unwrap();
    assert!(!a.lets_in);
}
