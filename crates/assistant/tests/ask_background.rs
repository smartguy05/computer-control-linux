//! `cc_assistant::background::ask`: one background task in the terminal
//! (`<app> ask --background`), on a mock back desk.

mod common;

use cc_assistant::{BackHost, Host, NoSecrets, Parts};
use cc_core::testing::{BackCall, MockBackDesk, MockDesktop, MockLauncher, MockModel};
use cc_core::traits::Desktop;
use common::{Life, NoPeek, Setup};
use std::sync::Arc;
use std::sync::atomic::Ordering;

struct Desk {
    parts: Parts,
    model: Arc<MockModel>,
    back: Arc<MockBackDesk>,
    life: Arc<Life>,
    cfg: cc_core::config::Config,
    dir: tempfile::TempDir,
}

fn desk(replies: Vec<&'static str>, control: bool) -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let cfg = common::config(
        &Setup {
            control,
            back: true,
            ..Setup::default()
        },
        dir.path(),
    );
    let (back, life) = (Arc::new(MockBackDesk::default()), Arc::new(Life::default()));
    let host = Host {
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        back: Some(BackHost {
            desk: back.clone(),
            life: life.clone(),
            peek: Arc::new(NoPeek),
        }),
        platform: cc_tools::Platform {
            launcher: Arc::new(MockLauncher::default()),
            index: None,
        },
        secrets: Arc::new(NoSecrets),
        privacy: Arc::new(cc_core::privacy::Policy::new(&[], None)),
    };
    let mut parts = Parts::new(&cfg, host).unwrap();
    let model = Arc::new(MockModel::new(replies));
    parts.model = model.clone();
    Desk {
        parts,
        model,
        back,
        life,
        cfg,
        dir,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_task_runs_on_the_back_desk_and_writes_its_report() {
    let d = desk(
        vec![
            r#"{"action":"tool","name":"hand_off","args":{"summary":"Found it.","title":"Found X","url":"https://example.com/x"}}"#,
        ],
        true,
    );
    let out = d.dir.path().join("out");
    cc_assistant::background::ask(d.cfg.clone(), d.parts.clone(), "find X")
        .await
        .expect("the task ends");
    assert_eq!(d.model.calls(), 1);
    assert_eq!(d.life.reaped.load(Ordering::SeqCst), 1, "leftovers first");
    assert_eq!(d.life.stopped.load(Ordering::SeqCst), 1, "stopped after");
    assert!(d.back.calls().contains(&BackCall::BeginTask));
    let reports: Vec<_> = walk(&out)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "html"))
        .collect();
    assert_eq!(reports.len(), 1, "one report page under {}", out.display());
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_back_desk_it_fails_before_asking_the_model() {
    // Safety defaults: no screen context or actions, so no back desk is kept.
    let d = desk(vec![r#"{"action":"done","message":"no"}"#], false);
    assert!(d.parts.back.is_none());
    let result = cc_assistant::background::ask(d.cfg.clone(), d.parts.clone(), "find X").await;
    assert!(result.is_err());
    assert_eq!(d.model.calls(), 0);
    assert_eq!(d.life.reaped.load(Ordering::SeqCst), 0);
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                found.extend(walk(&p));
            } else {
                found.push(p);
            }
        }
    }
    found
}
