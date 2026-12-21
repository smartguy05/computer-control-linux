//! The assistant without a platform: `Parts` built from the demo model, mocks
//! from `cc_core::testing`, a fake key store and no desktop, then one turn.

use async_trait::async_trait;
use cc_assistant::{BackDeskLife, BackHost, Host, Parts, PeekFrame, PeekSource, Secrets};
use cc_core::AgentEvent;
use cc_core::action::Button;
use cc_core::config::{Config, ProviderKind};
use cc_core::privacy::Policy;
use cc_core::session::{AutoConfirm, CancelFlag, Confirmer};
use cc_core::testing::{MockBackDesk, MockLauncher};
use std::sync::{Arc, Mutex};

/// Keys from a list; records which providers were asked for.
#[derive(Default)]
struct FakeSecrets {
    keys: Vec<(ProviderKind, String)>,
    asked: Mutex<Vec<ProviderKind>>,
}

impl Secrets for FakeSecrets {
    fn get(&self, provider: ProviderKind) -> Option<String> {
        self.asked.lock().unwrap().push(provider);
        self.keys
            .iter()
            .find(|(p, _)| *p == provider)
            .map(|(_, k)| k.clone())
    }
}

struct IdleLife;

#[async_trait]
impl BackDeskLife for IdleLife {
    async fn reap_leftovers(&self) {}
    fn watch_idle(&self) {}
    async fn stop(&self) {}
}

struct NoPeek;

#[async_trait]
impl PeekSource for NoPeek {
    fn size(&self) -> (u32, u32) {
        (1280, 800)
    }
    async fn frame(&self) -> cc_core::Result<Option<PeekFrame>> {
        Ok(None)
    }
    async fn move_pixels(&self, _x: f64, _y: f64) -> cc_core::Result<()> {
        Ok(())
    }
    async fn button(&self, _button: Button, _pressed: bool) -> cc_core::Result<()> {
        Ok(())
    }
    async fn wheel(&self, _steps: i32) -> cc_core::Result<()> {
        Ok(())
    }
    async fn keysym(&self, _keysym: u32, _pressed: bool) -> cc_core::Result<()> {
        Ok(())
    }
}

fn demo_config(out: &std::path::Path) -> Config {
    let mut cfg = Config::default();
    cfg.model.provider = ProviderKind::Demo;
    cfg.ui.output_dir = out.to_string_lossy().into_owned();
    cfg
}

fn host(secrets: Arc<dyn Secrets>, back: Option<BackHost>) -> Host {
    Host {
        desktop: None,
        back,
        platform: cc_tools::Platform {
            launcher: Arc::new(MockLauncher::default()),
            index: None,
        },
        secrets,
        privacy: Arc::new(Policy::new(&[], None)),
    }
}

fn mock_back() -> BackHost {
    BackHost {
        desk: Arc::new(MockBackDesk::default()),
        life: Arc::new(IdleLife),
        peek: Arc::new(NoPeek),
    }
}

#[tokio::test]
async fn a_demo_turn_runs_with_no_desktop_and_no_keys() {
    let out = tempfile::tempdir().unwrap();
    let cfg = demo_config(out.path());
    let secrets = Arc::new(FakeSecrets::default());
    let parts = Parts::new(&cfg, host(secrets.clone(), None)).unwrap();
    assert!(parts.desktop.is_none());
    assert!(parts.back.is_none());
    assert!(parts.memory.is_none(), "the demo model remembers nothing");
    assert!(parts.schedule.is_none());
    assert!(parts.tools.get("calculator").is_some());
    assert!(
        parts.tools.get("web_search").is_none(),
        "no OpenAI key, no web search"
    );

    let mut agent = parts.agent(Arc::new(AutoConfirm) as Arc<dyn Confirmer>);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let answer = agent
        .run_turn(0, "what is 7 plus 8 times 9", &tx, &CancelFlag::new())
        .await
        .unwrap();
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    assert!(answer.contains("135"), "{answer}");
    assert!(matches!(events.first(), Some(AgentEvent::Started { .. })));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::ToolOutput { .. }))
    );
    assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })));
}

#[tokio::test]
async fn keys_come_from_the_secrets_the_binary_passes_in() {
    let out = tempfile::tempdir().unwrap();
    let cfg = demo_config(out.path());
    let secrets = Arc::new(FakeSecrets {
        keys: vec![(ProviderKind::OpenAi, "sk-test-not-real".into())],
        ..FakeSecrets::default()
    });
    let parts = Parts::new(&cfg, host(secrets.clone(), None)).unwrap();
    assert!(
        secrets
            .asked
            .lock()
            .unwrap()
            .contains(&ProviderKind::OpenAi),
        "web search asks for the OpenAI key"
    );
    assert!(
        parts.tools.get("web_search").is_some(),
        "an OpenAI key turns on web search"
    );
}

#[tokio::test]
async fn the_back_desk_is_kept_only_when_background_tasks_can_run() {
    let out = tempfile::tempdir().unwrap();
    let mut cfg = demo_config(out.path());
    let secrets: Arc<dyn Secrets> = Arc::new(FakeSecrets::default());

    // Safety defaults (no screen context, no actions): offered, but not kept.
    let parts = Parts::new(&cfg, host(secrets.clone(), Some(mock_back()))).unwrap();
    assert!(parts.back.is_none(), "safety defaults keep it off");
    assert!(
        parts
            .background_agent(
                Arc::new(AutoConfirm),
                Arc::new(|_: cc_tools::handoff::HandOff| {})
            )
            .is_none()
    );

    // Control on, but no desktop: still off (needs a desktop session).
    cfg.control.screen_context = true;
    cfg.control.allow_actions = true;
    let parts = Parts::new(&cfg, host(secrets.clone(), Some(mock_back()))).unwrap();
    assert!(parts.back.is_none(), "needs a desktop");

    // With a desktop it is kept, and background agents run on it.
    let mut h = host(secrets, Some(mock_back()));
    h.desktop = Some(Arc::new(cc_core::testing::MockDesktop::default()));
    let parts = Parts::new(&cfg, h).unwrap();
    assert!(parts.back.is_some());
    let agent = parts
        .background_agent(
            Arc::new(AutoConfirm),
            Arc::new(|_: cc_tools::handoff::HandOff| {}),
        )
        .expect("a background agent on the back desk");
    assert!(agent.settings.background);
    assert!(agent.desktop.is_some());
    assert!(agent.tools.get("hand_off").is_some());
}
