//! The place is given only when it is known to be current.

use super::*;
use cc_core::testing::MockBackDesk;

fn step(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn planned(action: &Action) -> AgentEvent {
    AgentEvent::Planned {
        worker: cc_core::workers::BACKGROUND_BASE,
        action: action.clone(),
        at: None,
        plan: cc_core::StepPlan::Runs,
    }
}

fn started() -> AgentEvent {
    AgentEvent::Started {
        worker: cc_core::workers::BACKGROUND_BASE,
        prompt: "x".into(),
    }
}

fn open_page() -> Action {
    step(
        r#"{"action":"tool","name":"open","args":{"target":"https://www.ubuntu.com/download?x=1"}}"#,
    )
}

fn open_app(name: &str) -> Action {
    step(&format!(
        r#"{{"action":"tool","name":"open_app","args":{{"name":"{name}"}}}}"#
    ))
}

fn key(chord: &str) -> Action {
    step(&format!(r#"{{"action":"key","text":"{chord}"}}"#))
}

fn click() -> Action {
    step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the Download button"}"#)
}

fn typed(text: &str) -> Action {
    Action {
        action: ActionKind::Type,
        text: Some(text.into()),
        message: Some("Type the download link".into()),
        ..Action::default()
    }
}

/// A place over a desk whose browser shows ubuntu.com.
fn place() -> (Arc<MockBackDesk>, TaskPlace) {
    let desk = Arc::new(MockBackDesk::default());
    *desk.url.lock().unwrap() = Some("https://www.ubuntu.com/download?x=1".into());
    (desk.clone(), TaskPlace::new(desk))
}

/// `steps` followed, then where `reviewed` (after the last of them) happens.
async fn after(p: &TaskPlace, steps: &[Action], reviewed: &Action) -> Option<Place> {
    for s in steps {
        p.note(&planned(s));
    }
    p.place(reviewed, steps.last()).await
}

fn site() -> Option<Place> {
    Some(Place::Site("ubuntu.com".into()))
}

fn terminal() -> Option<Place> {
    Some(Place::App("Terminal".into()))
}

#[tokio::test]
async fn nothing_is_known_before_the_task_opens_anything() {
    let (_, p) = place();
    p.note(&started());
    assert_eq!(
        p.place(&click(), None).await,
        None,
        "not the browser's site"
    );
}

#[tokio::test]
async fn the_browser_is_its_pages_site_while_it_is_focused() {
    let (desk, p) = place();
    assert_eq!(after(&p, &[open_page()], &click()).await, site());
    assert_eq!(after(&p, &[click(), key("ctrl+l")], &click()).await, site());
    *desk.url.lock().unwrap() = Some("about:blank".into());
    assert_eq!(p.place(&click(), None).await, None);
}

/// The owner's case: a terminal opened with Ctrl+Alt+T from the browser.
#[tokio::test]
async fn a_terminal_opened_by_its_chord_is_the_place_not_the_site() {
    let (_, p) = place();
    let wget = typed("wget -c https://releases.ubuntu.com/24.04/x.iso -O ~/Downloads/x.iso");
    let steps = [open_page(), key("ctrl+alt+t"), wget.clone()];
    assert_eq!(after(&p, &steps, &key("Return")).await, terminal());
    // So its Enter runs a command, read in full.
    let ab = cc_core::action::about::about(&key("Return"), Some(&wget), terminal());
    assert!(matches!(
        ab.stake,
        Some(cc_core::action::about::Stake::Command(_))
    ));
}

#[tokio::test]
async fn a_chord_that_may_switch_windows_forgets_the_place() {
    for chord in [
        "alt+tab",
        "super",
        "ctrl+q",
        "ctrl+w",
        "alt+F4",
        "nonsense+key",
    ] {
        let (_, p) = place();
        let steps = [open_page(), open_app("Terminal"), key(chord)];
        assert_eq!(after(&p, &steps, &click()).await, None, "{chord}");
    }
}

#[tokio::test]
async fn switching_back_to_the_browser_is_never_the_old_app() {
    let (_, p) = place();
    // Opened the terminal, then clicked on some window: either could be focused.
    let steps = [open_page(), open_app("Terminal"), click()];
    assert_eq!(after(&p, &steps, &typed("hello")).await, None);
    // The browser again by its link: its site.
    assert_eq!(after(&p, &[open_page()], &click()).await, site());
}

#[tokio::test]
async fn a_click_in_the_only_window_keeps_it() {
    let (_, p) = place();
    let steps = [open_app("Terminal"), click(), typed("ls")];
    assert_eq!(after(&p, &steps, &key("Return")).await, terminal());
}

#[tokio::test]
async fn a_file_or_the_browsers_name_opened() {
    let (_, p) = place();
    let file = step(r#"{"action":"tool","name":"open","args":{"target":"~/Documents/a.pdf"}}"#);
    assert_eq!(after(&p, &[file], &click()).await, None, "not the site");
    assert_eq!(
        after(&p, &[open_app("Google Chrome")], &click()).await,
        site()
    );
}

/// The step under review is asked where it happens before it runs, whether
/// its own event was followed yet or not.
#[tokio::test]
async fn the_reviewed_steps_own_effect_is_left_out() {
    for followed in [false, true] {
        let (_, p) = place();
        // Two windows: the reviewed click itself would forget the place.
        let steps = [open_page(), open_app("Terminal"), typed("ls")];
        let reviewed = click();
        for s in &steps {
            p.note(&planned(s));
        }
        if followed {
            p.note(&planned(&reviewed));
        }
        assert_eq!(
            p.place(&reviewed, steps.last()).await,
            terminal(),
            "followed: {followed}"
        );
        // A repeated step: the focus after the first is right either way.
        p.note(&planned(&reviewed));
        assert_eq!(p.place(&reviewed, Some(&reviewed)).await, None);
    }
}

#[tokio::test]
async fn a_new_task_forgets_the_last_ones_app() {
    let (_, p) = place();
    p.note(&planned(&open_app("Files")));
    p.note(&started());
    assert_eq!(p.place(&click(), None).await, None);
}
