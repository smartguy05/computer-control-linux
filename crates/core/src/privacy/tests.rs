use super::regions::{self, Area, PAD, Window, blocks, focused_hidden, hidden};
use super::*;
use std::time::{Duration, Instant};

fn policy(ids: &[&str]) -> Policy {
    let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    Policy::new(&ids, None)
}

fn win(app: &str, name: &str, x: f64, y: f64, w: f64, h: f64) -> Window {
    Window {
        app: app.into(),
        name: name.into(),
        area: Area::new(x, y, w, h),
        focused: false,
    }
}

#[test]
fn ids_match_whatever_the_case_or_suffix() {
    let p = policy(&["org.signal.Signal.desktop"]);
    assert!(p.is_sensitive("org.signal.signal"));
    assert!(p.is_sensitive("Org.Signal.Signal.desktop"));
    assert!(!p.is_sensitive("org.mozilla.firefox"));
    assert!(!p.is_sensitive(""));
    assert!(!policy(&[]).is_active());
}

#[test]
fn a_timed_allow_runs_out() {
    let p = policy(&["signal"]);
    let now = Instant::now();
    assert!(p.is_hidden("signal", now));
    p.allow_for("Signal", Some(Duration::from_secs(300)), now);
    assert!(!p.is_hidden("signal", now + Duration::from_secs(299)));
    assert_eq!(p.snapshot(now + Duration::from_secs(290))[0].seconds, 10);
    assert!(p.is_hidden("signal", now + Duration::from_secs(300)));
    assert!(!p.snapshot(now + Duration::from_secs(300))[0].allowed);
}

#[test]
fn an_open_allow_lasts_until_hidden_again() {
    let p = policy(&["signal"]);
    let now = Instant::now();
    p.allow_for("signal", None, now);
    assert!(!p.is_hidden("signal", now + Duration::from_secs(86_400)));
    let s = &p.snapshot(now)[0];
    assert!(s.allowed && s.seconds == 0 && s.locked);
    p.hide("signal");
    assert!(p.is_hidden("signal", now));
}

#[test]
fn a_request_allow_ends_with_that_request_only() {
    let p = policy(&["signal", "keepassxc"]);
    let now = Instant::now();
    p.allow_request(1, "signal");
    p.allow_request(2, "keepassxc");
    p.end_request(2);
    assert!(!p.is_hidden("signal", now));
    assert!(p.is_hidden("keepassxc", now));
    p.end_request(1);
    assert!(p.is_hidden("signal", now));
}

#[test]
fn a_request_allow_does_not_shorten_a_longer_one() {
    let p = policy(&["signal"]);
    let now = Instant::now();
    p.allow_for("signal", None, now);
    p.allow_request(1, "signal");
    p.end_request(1);
    assert!(!p.is_hidden("signal", now));
}

#[test]
fn marks_are_kept_in_the_file_and_config_ones_are_locked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("privacy.toml");
    let p = Policy::new(&["signal".into()], Some(path.clone()));
    p.mark("org.keepassxc.KeePassXC.desktop").unwrap();
    assert!(p.is_sensitive("org.keepassxc.keepassxc"));
    let again = Policy::new(&[], Some(path));
    assert!(again.is_active() && again.is_sensitive("org.keepassxc.KeePassXC"));
    assert!(!p.unmark("signal").unwrap(), "set in config.toml");
    assert!(p.is_sensitive("signal"));
    assert!(p.unmark("org.keepassxc.KeePassXC").unwrap());
    assert!(!again.is_active());
}

#[test]
fn unmarking_ends_the_allow_too() {
    let p = policy(&[]);
    let now = Instant::now();
    p.mark("signal").unwrap();
    p.allow_for("signal", None, now);
    p.unmark("signal").unwrap();
    p.mark("signal").unwrap();
    assert!(p.is_hidden("signal", now));
}

#[test]
fn minus_cuts_out_the_overlap() {
    let a = Area::new(0.0, 0.0, 100.0, 100.0);
    assert_eq!(a.minus(&Area::new(200.0, 0.0, 10.0, 10.0)), vec![a]);
    assert!(a.minus(&Area::new(-5.0, -5.0, 200.0, 200.0)).is_empty());
    let parts = a.minus(&Area::new(40.0, 40.0, 20.0, 20.0));
    assert_eq!(parts.len(), 4);
    let left: f64 = parts.iter().map(|p| p.width * p.height).sum();
    assert_eq!(left, 100.0 * 100.0 - 20.0 * 20.0);
    assert!(parts.iter().all(|p| !p.contains(50.0, 50.0)));
    assert!(parts.iter().any(|p| p.contains(10.0, 50.0)));
}

#[test]
fn a_window_on_top_of_a_hidden_app_stays_readable() {
    let p = policy(&["signal"]);
    let now = Instant::now();
    let windows = [
        win("firefox", "Firefox", 50.0, 50.0, 100.0, 100.0),
        win("signal", "Signal", 0.0, 0.0, 100.0, 100.0),
        win("files", "Files", 0.0, 0.0, 500.0, 500.0),
    ];
    let h = hidden(&windows, &p, now);
    assert!(!h.is_empty() && h.iter().all(|r| r.name == "Signal"));
    assert_eq!(blocks(10.0, 10.0, &h), Some("Signal"));
    assert_eq!(blocks(-2.0, 10.0, &h), Some("Signal"), "padding");
    assert_eq!(blocks(75.0, 75.0, &h), None, "Firefox covers this");
    assert_eq!(blocks(300.0, 300.0, &h), None, "Files, below");
    assert_eq!(blocks(100.0 + PAD + 1.0, 10.0, &h), None);
    let apps = regions::apps(&h);
    assert_eq!(apps.len(), 1);
    assert_eq!(
        (apps[0].app.as_str(), apps[0].name.as_str()),
        ("signal", "Signal")
    );
}

#[test]
fn an_allowed_app_is_not_hidden_and_covers_like_any_other() {
    let p = policy(&["signal", "keepassxc"]);
    let now = Instant::now();
    p.allow_for("signal", None, now);
    let windows = [
        win("signal", "Signal", 0.0, 0.0, 100.0, 100.0),
        win("keepassxc", "", 20.0, 20.0, 50.0, 50.0),
    ];
    assert!(hidden(&windows, &p, now).is_empty(), "fully covered");
    p.hide("signal");
    assert_eq!(hidden(&windows, &p, now).len(), 2);
}

#[test]
fn a_nameless_window_is_labelled_with_its_id() {
    let p = policy(&["keepassxc"]);
    let h = hidden(
        &[win("keepassxc", " ", 0.0, 0.0, 9.0, 9.0)],
        &p,
        Instant::now(),
    );
    assert_eq!(h[0].name, "keepassxc");
}

#[test]
fn focus_on_a_hidden_app_is_noticed() {
    let p = policy(&["signal"]);
    let now = Instant::now();
    let mut windows = [
        win("firefox", "Firefox", 0.0, 0.0, 10.0, 10.0),
        win("signal", "Signal", 0.0, 0.0, 10.0, 10.0),
    ];
    windows[0].focused = true;
    assert_eq!(focused_hidden(&windows, &p, now), None);
    windows[0].focused = false;
    windows[1].focused = true;
    assert_eq!(focused_hidden(&windows, &p, now).as_deref(), Some("Signal"));
    p.allow_request(0, "signal");
    assert_eq!(focused_hidden(&windows, &p, now), None);
}

#[test]
fn the_shells_window_list_is_parsed() {
    let json = r#"[{"app":"org.signal.Signal.desktop","name":"Signal","x":10,"y":20.5,"w":300,"h":200,"focused":true},
                   {"x":0,"y":0,"w":1,"h":1}]"#;
    let w = regions::parse(json).unwrap();
    assert_eq!(w[0].area, Area::new(10.0, 20.5, 300.0, 200.0));
    assert!(w[0].focused && w[1].app.is_empty() && !w[1].focused);
    assert!(regions::parse("{}").is_none());
}

#[test]
fn only_whole_words_name_an_app() {
    let names = vec!["Signal".to_string(), "KeePassXC".to_string()];
    assert_eq!(
        named_in("reply to Sam in signal, please", &names),
        ["Signal"]
    );
    assert_eq!(named_in("Open KeePassXC.", &names), ["KeePassXC"]);
    assert!(named_in("the signalling server is down", &names).is_empty());
    assert!(named_in("what is on my screen?", &names).is_empty());
    assert!(named_in("anything", &[" ".to_string()]).is_empty());
}

#[test]
fn while_strict_every_sensitive_app_is_hidden_whatever_is_allowed() {
    let p = policy(&["org.signal.Signal", "org.example.Bank", "org.gnome.Notes"]);
    let now = Instant::now();
    p.allow_for("org.signal.Signal", Some(Duration::from_secs(600)), now);
    p.allow_for("org.example.Bank", None, now);
    p.allow_request(3, "org.gnome.Notes");
    let windows = [
        win("org.signal.Signal", "Signal", 0.0, 0.0, 100.0, 100.0),
        win("org.example.Bank", "Bank", 200.0, 0.0, 100.0, 100.0),
        win("org.gnome.Notes", "Notes", 400.0, 0.0, 100.0, 100.0),
        win("org.mozilla.firefox", "Firefox", 600.0, 0.0, 100.0, 100.0),
    ];
    assert!(hidden(&windows, &p, now).is_empty(), "all three allowed");
    {
        let _strict = p.strict();
        let nested = p.strict();
        let apps: Vec<String> = regions::apps(&hidden(&windows, &p, now))
            .into_iter()
            .map(|a| a.app)
            .collect();
        assert_eq!(
            apps,
            ["org.signal.Signal", "org.example.Bank", "org.gnome.Notes"]
        );
        drop(nested);
        assert!(p.is_hidden("org.example.Bank", now), "still strict");
        assert!(
            !p.is_hidden("org.mozilla.firefox", now),
            "only sensitive apps"
        );
        let menu = p.snapshot(now);
        assert!(
            menu.iter().all(|a| a.allowed),
            "the menu shows the allowances"
        );
    }
    assert!(!p.is_hidden("org.example.Bank", now), "allowances kept");
    assert!(!p.is_hidden("org.signal.Signal", now));
}
