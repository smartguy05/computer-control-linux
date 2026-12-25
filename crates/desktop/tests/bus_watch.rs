//! `shell::watch::owners` on a bus of its own: the overlay extension's name
//! coming, going and being taken over; and a connection to the overlay let go.

use cc_desktop::shell::overlay::{Overlay, OverlayProxy};
use cc_desktop::shell::watch::owners;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use zbus::fdo::RequestNameFlags;

const NAME: &str = "dev.cclinux.Overlay";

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

async fn connect(bus: &Bus) -> zbus::Connection {
    zbus::connection::Builder::address(bus.address.as_str())
        .build()
        .await
        .unwrap()
}

async fn next(rx: &mut tokio::sync::mpsc::UnboundedReceiver<bool>) -> Option<bool> {
    tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("a change is told")
}

#[tokio::test]
async fn an_owner_is_told_as_it_comes_and_goes() {
    let Some(bus) = Bus::start() else { return };
    let ours = connect(&bus).await;
    let mut seen = owners(&ours, NAME).await.unwrap();
    assert_eq!(next(&mut seen).await, Some(false), "not there yet");

    let shell = connect(&bus).await;
    let flags = RequestNameFlags::ALLOW_REPLACEMENT;
    shell.request_name_with_flags(NAME, flags).await.unwrap();
    assert_eq!(next(&mut seen).await, Some(true));
    // Another name is none of it.
    shell.request_name("dev.cclinux.Other").await.unwrap();

    // The shell started again took it over: a new overlay, which shows nothing.
    let again = connect(&bus).await;
    let flags = RequestNameFlags::REPLACE_EXISTING;
    again.request_name_with_flags(NAME, flags).await.unwrap();
    assert_eq!(next(&mut seen).await, Some(true));

    again.close().await.unwrap();
    let mut last = next(&mut seen).await;
    // The first one may have waited in the name's queue.
    if last == Some(true) {
        shell.close().await.unwrap();
        last = next(&mut seen).await;
    }
    assert_eq!(last, Some(false));
}

#[tokio::test]
async fn one_that_is_there_already_is_told_at_once() {
    let Some(bus) = Bus::start() else { return };
    let shell = connect(&bus).await;
    shell.request_name(NAME).await.unwrap();
    let ours = connect(&bus).await;
    let mut seen = owners(&ours, NAME).await.unwrap();
    assert_eq!(next(&mut seen).await, Some(true));
}

/// Each unlock makes a new connection: the last one must not stay open until
/// the next click on the pill.
#[tokio::test]
async fn an_overlay_nobody_listens_to_any_more_leaves_the_bus() {
    let Some(bus) = Bus::start() else { return };
    let conn = connect(&bus).await;
    let name = conn.unique_name().unwrap().to_string();
    let overlay = Overlay {
        proxy: OverlayProxy::new(&conn).await.unwrap(),
        version: 5,
    };
    drop(conn);
    let signals = overlay.signals().await.unwrap();
    drop(overlay);
    let ours = connect(&bus).await;
    let dbus = zbus::fdo::DBusProxy::new(&ours).await.unwrap();
    let there = || async {
        let name = name.as_str().try_into().unwrap();
        dbus.name_has_owner(name).await.unwrap()
    };
    assert!(there().await, "listened to");
    drop(signals);
    let gone = async {
        while there().await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(3), gone)
        .await
        .expect("it leaves");
}
