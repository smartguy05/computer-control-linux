//! `open` on a file's own link downloads it: asked like a click that does,
//! unless his own words asked for a download (the owner's rule, 2026-12-23).

use async_trait::async_trait;
use cc_core::action::risk::Consent;
use cc_core::config::ConfirmPolicy;
use cc_core::event::{StepPlan, WorkerId};
use cc_core::session::{Agent, AgentSettings, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::workers::HANDED_BASE;
use cc_core::{Action, AgentEvent};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

const ISO: &str = "https://download.freebsd.org/x/FreeBSD-15.2-disc1.iso";

#[derive(Default)]
struct Opened(Arc<AtomicUsize>);

#[async_trait]
impl Tool for Opened {
    fn name(&self) -> &'static str {
        "open"
    }
    fn usage(&self) -> &'static str {
        "opens it"
    }
    async fn run(&self, _: serde_json::Value) -> cc_core::Result<ToolOutput> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(ToolOutput::default())
    }
}

/// Says no to everything.
#[derive(Default)]
struct No(Mutex<usize>);

#[async_trait]
impl Confirmer for No {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        *self.0.lock().unwrap() += 1;
        Decision::Skip
    }
}

struct Ran {
    asked: usize,
    opened: usize,
}

async fn open(target: &str, confirm: ConfirmPolicy, request: &str, task: Option<Consent>) -> Ran {
    let step = serde_json::json!({"action":"tool","name":"open","args":{"target":target}});
    let done = r#"{"action":"done","message":"ok"}"#;
    let (tool, no) = (Opened::default(), Arc::new(No::default()));
    let opened = tool.0.clone();
    let mut a = Agent {
        model: Arc::new(MockModel::new([step.to_string().as_str(), done])),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![Arc::new(tool)]),
        confirmer: no.clone(),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm,
            max_steps: 4,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    };
    let (tx, mut rx) = mpsc::unbounded_channel();
    let cancel = CancelFlag::new();
    match task {
        Some(c) => a.run_task(HANDED_BASE, request, c, &tx, &cancel).await,
        None => a.run_turn(0, request, &tx, &cancel).await,
    }
    .unwrap();
    drop(tx);
    let mut planned = 0;
    while let Some(e) = rx.recv().await {
        planned += usize::from(matches!(
            e,
            AgentEvent::Planned {
                plan: StepPlan::Asked,
                ..
            }
        ));
    }
    let asked = *no.0.lock().unwrap();
    assert_eq!(planned, asked, "what is announced is what happens");
    Ran {
        asked,
        opened: opened.load(Ordering::SeqCst),
    }
}

#[tokio::test]
async fn a_file_s_link_is_asked_unless_he_asked_for_the_download() {
    use ConfirmPolicy::{Every, Never, Risky};
    let anydesk = "https://download.anydesk.com/AnyDesk.exe";
    for (target, confirm, request, asks) in [
        (ISO, Risky, "look up the FreeBSD ISO", true),
        (ISO, Risky, "download the FreeBSD ISO", false),
        // Asked where every step is; a page is not, as every other tool.
        (ISO, Every, "look up the FreeBSD ISO", true),
        ("https://freebsd.org/where/", Every, "look it up", false),
        (ISO, Never, "look up the FreeBSD ISO", false),
        ("https://freebsd.org/where/", Risky, "look it up", false),
        // Shown, not saved.
        ("https://freebsd.org/a.pdf", Risky, "look it up", false),
        (anydesk, Risky, "download the program", true),
    ] {
        let ran = open(target, confirm, request, None).await;
        assert_eq!(ran.asked, usize::from(asks), "{target} / {request}");
        assert_eq!(ran.opened, usize::from(!asks), "{target} / {request}");
    }
}

/// The model may learn which tool he means only after he asked ("the program"):
/// a task's text that names one takes his consent back.
#[tokio::test]
async fn a_task_that_names_a_remote_access_tool_has_no_consent() {
    let yes = Some(Consent { download: true });
    let file = "https://example.com/get/setup.exe";
    let ran = open(file, ConfirmPolicy::Risky, "Download AnyDesk", yes).await;
    assert_eq!(ran.asked, 1);
    let ran = open(file, ConfirmPolicy::Risky, "Download VLC", yes).await;
    assert_eq!(ran.asked, 0);
}
