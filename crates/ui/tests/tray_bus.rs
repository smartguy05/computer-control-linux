//! The tray icon where the tray host (the AppIndicator extension) comes later,
//! goes and comes back. Reported 2026-12-23: started while the screen was locked
//! the icon never came, until the assistant was started again.
//!
//! On a bus of its own, never the user's: the icon library only knows the
//! session bus of its process, so the test runs in a child whose session bus is
//! that one (and which has no display).

use cc_ui::tray;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Set in the child only.
const CHILD: &str = "CC_TRAY_TEST_CHILD";

/// A session bus of the test's own (never the user's), with nothing on it and
/// nothing it could start. `None` where dbus-daemon is not installed.
struct Bus {
    daemon: Child,
    address: String,
    _dir: tempfile::TempDir,
}

impl Bus {
    fn start() -> Option<Self> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        let config = path.join("bus.conf");
        let text = format!(
            "<busconfig><type>session</type><listen>unix:dir={}</listen>\
             <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
             <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>",
            path.display()
        );
        std::fs::write(&config, text).unwrap();
        let daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--nopidfile", "--print-address"])
            .stdout(Stdio::piped())
            .spawn();
        let Ok(mut daemon) = daemon else {
            eprintln!("skipped: dbus-daemon is not installed");
            return None;
        };
        let mut address = String::new();
        let out = daemon.stdout.take().unwrap();
        BufReader::new(out).read_line(&mut address).unwrap();
        Some(Self {
            daemon,
            address: address.trim().into(),
            _dir: dir,
        })
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

#[test]
fn the_icon_comes_with_the_tray_host_whenever_that_is() {
    let Some(bus) = Bus::start() else { return };
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "in_the_child", "--ignored", "--nocapture"])
        .env(CHILD, "1")
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A tray host that notes who registers.
struct Host(tokio::sync::mpsc::UnboundedSender<String>);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Host {
    fn register_status_notifier_item(&self, service: &str) {
        let _ = self.0.send(service.into());
    }
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }
}

async fn host() -> (
    zbus::Connection,
    tokio::sync::mpsc::UnboundedReceiver<String>,
) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let conn = zbus::connection::Builder::session()
        .serve_at("/StatusNotifierWatcher", Host(tx))
        .name("org.kde.StatusNotifierWatcher")
        .build()
        .await
        .unwrap();
    (conn, rx)
}

async fn becomes(online: &AtomicBool, want: bool) {
    let wait = async {
        while online.load(Ordering::SeqCst) != want {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), wait)
        .await
        .unwrap_or_else(|_| panic!("online never became {want}"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by the_icon_comes_with_the_tray_host_whenever_that_is"]
async fn in_the_child() {
    // Run by hand this would reach the user's own tray.
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
    let online = Arc::new(AtomicBool::new(false));
    // It waits for the host by itself, however long: no tries that run out.
    tokio::time::timeout(
        Duration::from_secs(5),
        tray::spawn(commands, online.clone()),
    )
    .await
    .expect("the tray starts with no tray host there");
    assert!(!online.load(Ordering::SeqCst));
    for time in ["first", "second"] {
        let (conn, mut registered) = host().await;
        tokio::time::timeout(Duration::from_secs(5), registered.recv())
            .await
            .unwrap_or_else(|_| panic!("no icon for the {time} tray host"));
        becomes(&online, true).await;
        conn.close().await.unwrap();
        becomes(&online, false).await;
    }
}
