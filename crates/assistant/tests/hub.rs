//! The background hub opens "show me" on the user's own screen through the
//! `AppLauncher`, and without overlay cards hands off through a [`Notifier`].

use async_trait::async_trait;
use cc_assistant::{BackDeskLife, BackHost, Hub, Notifier, PeekFrame, PeekSource, UiEvent};
use cc_core::action::Button;
use cc_core::testing::{BackCall, LaunchCall, MockBackDesk, MockLauncher};
use cc_tools::handoff::HandOff;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// Records what it was asked to show and answers with `choice`.
struct FakeNotifier {
    choice: Option<String>,
    shown: Mutex<Vec<(String, Vec<String>)>>,
}

#[async_trait]
impl Notifier for FakeNotifier {
    async fn notify(&self, title: &str, _summary: &str, buttons: &[String]) -> Option<String> {
        self.shown
            .lock()
            .unwrap()
            .push((title.to_string(), buttons.to_vec()));
        self.choice.clone()
    }
}

fn flights() -> HandOff {
    HandOff {
        title: "Flights".into(),
        summary: "Cheapest is $212.".into(),
        url: Some("https://example.com/flights".into()),
        ..HandOff::default()
    }
}

async fn handoff_id(ui: &async_channel::Receiver<UiEvent>) -> u64 {
    match tokio::time::timeout(Duration::from_secs(5), ui.recv()).await {
        Ok(Ok(UiEvent::HandOff { id, title, .. })) => {
            assert_eq!(title, "Done: Flights");
            id
        }
        other => panic!("expected a hand-off card, got {other:?}"),
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(tokio::time::Instant::now() < deadline, "timed out: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn show_me_opens_the_page_on_the_users_screen() {
    let out = tempfile::tempdir().unwrap();
    let launcher = Arc::new(MockLauncher::default());
    let desk = Arc::new(MockBackDesk::default());
    let back = BackHost {
        desk: desk.clone(),
        life: Arc::new(IdleLife),
        peek: Arc::new(NoPeek),
    };
    let (ui_tx, ui_rx) = async_channel::unbounded();
    let hub = Hub::new(
        back,
        launcher.clone(),
        None,
        ui_tx,
        out.path().to_path_buf(),
    );
    (hub.sink())(flights());
    let id = handoff_id(&ui_rx).await;
    hub.card(id, "show").await;
    assert_eq!(
        launcher.calls(),
        [
            LaunchCall::FocusNext,
            LaunchCall::Open(PathBuf::from("https://example.com/flights"))
        ],
        "raise what opens next, then open the page with the default app"
    );
    assert!(desk.calls().contains(&BackCall::ReleaseTask));
}

#[tokio::test]
async fn without_cards_a_hand_off_becomes_a_notification() {
    let out = tempfile::tempdir().unwrap();
    let desk = Arc::new(MockBackDesk::default());
    let back = BackHost {
        desk: desk.clone(),
        life: Arc::new(IdleLife),
        peek: Arc::new(NoPeek),
    };
    let notifier = Arc::new(FakeNotifier {
        choice: Some("dismiss".into()),
        shown: Mutex::new(vec![]),
    });
    let (ui_tx, ui_rx) = async_channel::unbounded();
    let hub = Hub::new(
        back,
        Arc::new(MockLauncher::default()),
        Some(notifier.clone()),
        ui_tx,
        out.path().to_path_buf(),
    );
    (hub.sink())(flights());
    handoff_id(&ui_rx).await;
    until("the notification", || {
        !notifier.shown.lock().unwrap().is_empty()
    })
    .await;
    let (title, buttons) = notifier.shown.lock().unwrap()[0].clone();
    assert_eq!(title, "Done: Flights");
    assert!(buttons.iter().any(|b| b.starts_with("show=")));
    // Its answer is a card button: "dismiss" lets the back desk close the task.
    until("the dismissal", || {
        desk.calls().contains(&BackCall::ReleaseTask)
    })
    .await;
}

fn hub_with(
    launcher: Arc<MockLauncher>,
    out: &std::path::Path,
) -> (
    Arc<Hub>,
    async_channel::Receiver<UiEvent>,
    Arc<MockBackDesk>,
) {
    let desk = Arc::new(MockBackDesk::default());
    let back = BackHost {
        desk: desk.clone(),
        life: Arc::new(IdleLife),
        peek: Arc::new(NoPeek),
    };
    let (ui_tx, ui_rx) = async_channel::unbounded();
    let hub = Hub::new(back, launcher, None, ui_tx, out.to_path_buf());
    (hub, ui_rx, desk)
}

async fn buttons_of(ui: &async_channel::Receiver<UiEvent>) -> (u64, Vec<String>) {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ui.recv()).await {
            Ok(Ok(UiEvent::HandOff { id, buttons, .. })) => return (id, buttons),
            Ok(Ok(_)) => {}
            other => panic!("expected a hand-off card, got {other:?}"),
        }
    }
}

/// B2, the owner: "it opened a tab when I expected it to open the folder
/// where it downloaded it". The result is shown, never the page it came from,
/// and never the file opened or run.
#[tokio::test]
async fn show_me_shows_a_downloaded_file_in_its_folder() {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let downloads = home.path().join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    let launcher = Arc::new(MockLauncher::default());
    let (hub, ui, desk) = hub_with(launcher.clone(), out.path());
    hub.look_for_files(home.path().to_path_buf(), vec![downloads.clone()]);
    hub.on_event(&cc_core::AgentEvent::Started {
        worker: cc_core::workers::BACKGROUND_BASE,
        prompt: "download the latest fedora iso".into(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    hub.on_event(&download_click()).await;
    // The browser saved it; the model named only the page.
    let iso = downloads.join("Fedora-Workstation-Live-41.iso");
    std::fs::write(&iso, b"iso").unwrap();
    (hub.sink())(HandOff {
        title: "Fedora".into(),
        summary: "The Fedora 41 image is downloaded.".into(),
        url: Some("https://fedoraproject.org/workstation/download".into()),
        ..HandOff::default()
    });
    let (id, buttons) = buttons_of(&ui).await;
    assert_eq!(buttons[0], "show=Show the file", "{buttons:?}");
    assert!(
        buttons.contains(&"open=Open the page".to_string()),
        "{buttons:?}"
    );
    assert_eq!(
        hub.end_line("The Fedora 41 image is downloaded. It took four minutes."),
        "The Fedora 41 image is downloaded. It is in your Downloads folder."
    );
    hub.card(id, "show").await;
    let real = iso.canonicalize().unwrap();
    assert_eq!(
        launcher.calls(),
        [LaunchCall::FocusNext, LaunchCall::ShowInFolder(real)],
        "its folder, never the page or the file itself"
    );
    assert!(desk.calls().contains(&BackCall::ReleaseTask));
}

#[tokio::test]
async fn without_a_file_show_me_opens_the_page() {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let launcher = Arc::new(MockLauncher::default());
    let (hub, ui, _) = hub_with(launcher.clone(), out.path());
    hub.look_for_files(home.path().to_path_buf(), vec![home.path().to_path_buf()]);
    (hub.sink())(flights());
    let (id, buttons) = buttons_of(&ui).await;
    assert_eq!(buttons[0], "show=Open the page", "{buttons:?}");
    hub.card(id, "show").await;
    assert!(launcher.calls().contains(&LaunchCall::Open(PathBuf::from(
        "https://example.com/flights"
    ))));
}

const TASK: usize = cc_core::workers::BACKGROUND_BASE;

fn download_click() -> cc_core::AgentEvent {
    cc_core::AgentEvent::Executed {
        worker: TASK,
        action: serde_json::from_str(
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the Download button"}"#,
        )
        .unwrap(),
    }
}

async fn begin(hub: &Arc<Hub>, home: &std::path::Path, downloads: &std::path::Path) {
    hub.look_for_files(home.to_path_buf(), vec![downloads.to_path_buf()]);
    hub.poll_downloads(Duration::from_millis(20));
    hub.on_event(&cc_core::AgentEvent::Started {
        worker: TASK,
        prompt: "find the cheapest flight to Rome".into(),
    })
    .await;
    tokio::time::sleep(Duration::from_millis(20)).await;
}

/// He keeps working while the task runs: his own download is never taken as
/// its result.
#[tokio::test]
async fn his_own_download_is_never_the_tasks_result() {
    let (out, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let downloads = home.path().join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    let launcher = Arc::new(MockLauncher::default());
    let (hub, ui, _) = hub_with(launcher.clone(), out.path());
    begin(&hub, home.path(), &downloads).await;
    std::fs::write(downloads.join("attachment.pdf"), b"pdf").unwrap();
    (hub.sink())(flights());
    let (id, buttons) = buttons_of(&ui).await;
    assert_eq!(buttons[0], "show=Open the page", "{buttons:?}");
    assert_eq!(hub.end_line("Cheapest is $212.50."), "Cheapest is $212.50.");
    hub.card(id, "show").await;
    assert!(launcher.calls().contains(&LaunchCall::Open(PathBuf::from(
        "https://example.com/flights"
    ))));
}

/// A download still going when the task hands off: the back desk's browser
/// is never closed under it, the end says it is still going, and the card
/// (with the file) and one short line come when it is done.
#[tokio::test]
async fn a_download_still_going_keeps_the_browser_and_says_so() {
    let (out, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let downloads = home.path().join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    let launcher = Arc::new(MockLauncher::default());
    let (hub, ui, desk) = hub_with(launcher.clone(), out.path());
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let lines = said.clone();
    hub.on_speak(Arc::new(move |l: String| lines.lock().unwrap().push(l)));
    begin(&hub, home.path(), &downloads).await;
    hub.on_event(&download_click()).await;
    let partial = downloads.join("Fedora-41.iso.crdownload");
    std::fs::write(&partial, b"half").unwrap();
    (hub.sink())(HandOff {
        title: "Fedora".into(),
        summary: "I downloaded the Fedora ISO.".into(),
        url: Some("https://fedoraproject.org/workstation/download".into()),
        ..HandOff::default()
    });
    match tokio::time::timeout(Duration::from_secs(5), ui.recv()).await {
        Ok(Ok(UiEvent::Notice(n))) => assert!(n.contains("still going"), "{n}"),
        other => panic!("expected the notice, got {other:?}"),
    }
    assert_eq!(
        hub.end_line("I downloaded the Fedora ISO."),
        "Your download is still going. I'll tell you when it's done."
    );
    hub.on_event(&cc_core::AgentEvent::Finished { worker: TASK })
        .await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    let calls = desk.calls();
    assert!(!calls.contains(&BackCall::ReleaseTask), "{calls:?}");
    assert!(
        !calls.contains(&BackCall::FinishTask),
        "kept busy: {calls:?}"
    );
    // Chrome finishes it.
    std::fs::rename(&partial, downloads.join("Fedora-41.iso")).unwrap();
    let (id, buttons) = buttons_of(&ui).await;
    assert_eq!(buttons[0], "show=Show the file", "{buttons:?}");
    until("the end said", || !said.lock().unwrap().is_empty()).await;
    assert_eq!(
        said.lock().unwrap().as_slice(),
        ["Your download is done. It is in your Downloads folder."]
    );
    until("the task let go", || {
        desk.calls().contains(&BackCall::FinishTask)
    })
    .await;
    hub.card(id, "show").await;
    let real = downloads.join("Fedora-41.iso").canonicalize().unwrap();
    assert!(launcher.calls().contains(&LaunchCall::ShowInFolder(real)));
    assert!(desk.calls().contains(&BackCall::ReleaseTask));
}

/// A card pressed while any download is still being written never closes
/// the back desk's browser.
#[tokio::test]
async fn a_card_never_closes_the_browser_under_a_download() {
    let (out, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let downloads = home.path().join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    let (hub, ui, desk) = hub_with(Arc::new(MockLauncher::default()), out.path());
    begin(&hub, home.path(), &downloads).await;
    let partial = downloads.join("x.iso.part");
    std::fs::write(&partial, b"half").unwrap();
    (hub.sink())(flights());
    let (id, _) = buttons_of(&ui).await;
    hub.card(id, "dismiss").await;
    assert!(!desk.calls().contains(&BackCall::ReleaseTask));
    std::fs::remove_file(&partial).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
}

/// The download was over, and said to be, before the task's own end came to
/// be said: that is no second end, and the next task has its own again.
#[tokio::test]
async fn a_download_that_beat_its_tasks_end_is_told_once() {
    let (out, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let downloads = home.path().join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    let (hub, _ui, _) = hub_with(Arc::new(MockLauncher::default()), out.path());
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let lines = said.clone();
    hub.on_speak(Arc::new(move |l: String| lines.lock().unwrap().push(l)));
    begin(&hub, home.path(), &downloads).await;
    hub.on_event(&download_click()).await;
    let partial = downloads.join("Fedora-41.iso.crdownload");
    std::fs::write(&partial, b"half").unwrap();
    (hub.sink())(flights());
    std::fs::rename(&partial, downloads.join("Fedora-41.iso")).unwrap();
    until("the end said", || !said.lock().unwrap().is_empty()).await;
    assert_eq!(hub.end_line("I downloaded the Fedora ISO."), "");
    begin(&hub, home.path(), &downloads).await;
    // Its own hand-off, as before every end, with no file.
    (hub.sink())(flights());
    assert_eq!(hub.end_line("Cheapest is $212.50."), "Cheapest is $212.50.");
}

/// A second task that ends while the first one's download goes on has its own
/// end; the download's comes when it is done.
#[tokio::test]
async fn a_second_tasks_end_is_not_the_first_ones_download() {
    let (out, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let downloads = home.path().join("Downloads");
    std::fs::create_dir(&downloads).unwrap();
    let (hub, _ui, _) = hub_with(Arc::new(MockLauncher::default()), out.path());
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let lines = said.clone();
    hub.on_speak(Arc::new(move |l: String| lines.lock().unwrap().push(l)));
    begin(&hub, home.path(), &downloads).await;
    hub.on_event(&download_click()).await;
    let partial = downloads.join("Fedora-41.iso.crdownload");
    std::fs::write(&partial, b"half").unwrap();
    (hub.sink())(flights());
    assert!(hub.end_line("It is downloading.").contains("still going"));
    begin(&hub, home.path(), &downloads).await;
    (hub.sink())(flights());
    let ferry = "The next ferry is at 14:10.";
    assert_eq!(hub.end_line(ferry), ferry);
    std::fs::rename(&partial, downloads.join("Fedora-41.iso")).unwrap();
    until("the download's end", || !said.lock().unwrap().is_empty()).await;
    assert!(said.lock().unwrap()[0].starts_with("Your download is done."));
    assert_eq!(hub.end_line(ferry), ferry);
}
