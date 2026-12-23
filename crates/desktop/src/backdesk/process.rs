//! Start and stop the back desk's headless gnome-shell.
//!
//! It runs inside its own `dbus-run-session`, so it has a private session bus:
//! its Mutter APIs, portals and D-Bus activated apps never touch the user's bus.
//! `XDG_CONFIG_HOME` and `GSETTINGS_BACKEND=keyfile` are set before the bus starts,
//! so nothing in that session writes the user's dconf database.
//!
//! It also gets its own `XDG_RUNTIME_DIR`: every gnome-shell writes
//! `gnome-shell-disable-extensions` there for its first 60 s, and GNOME's systemd
//! unit turns the user's extensions off if their shell crashes while that file
//! exists. A back desk stopped early would leave it behind in the user's runtime
//! dir. PipeWire stays the user's (`PIPEWIRE_RUNTIME_DIR`), so frames still flow.

use cc_core::{CoreError, Result};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

/// The running shell. Dropping it kills the process group.
pub struct Shell {
    child: Child,
    pid_file: std::path::PathBuf,
    /// The private bus (`unix:path=…`).
    pub bus: String,
    /// The Wayland socket, as an absolute path (valid as `WAYLAND_DISPLAY`).
    pub display: String,
}

/// The back desk's own runtime dir, inside the user's.
pub fn runtime_dir(user_runtime: &Path) -> std::path::PathBuf {
    user_runtime.join("cclinux-backdesk")
}

fn private_dir(p: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(p).map_err(|e| err("runtime dir", e))?;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| err("runtime dir", e))?;
    // Sockets of earlier back desks. Only plain entries named by us: the folder
    // also holds the document portal's FUSE mount, which is never walked.
    if let Ok(entries) = std::fs::read_dir(p) {
        for e in entries.flatten() {
            let stale = e.file_name().to_string_lossy().starts_with("cclinux-back-")
                && e.file_type().is_ok_and(|t| !t.is_dir());
            if stale {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

/// Settings for the back desk's own shell: no welcome tour, no user extensions.
pub const KEYFILE: &str = "[org/gnome/shell]\n\
welcome-dialog-last-shown-version='999'\n\
enabled-extensions=@as []\n\
disable-user-extensions=true\n";

/// Arguments for `gnome-shell`.
pub fn shell_args(width: u32, height: u32, display: &str) -> Vec<String> {
    vec![
        "--headless".into(),
        "--virtual-monitor".into(),
        format!("{width}x{height}"),
        "--wayland".into(),
        "--no-x11".into(),
        "--wayland-display".into(),
        display.into(),
    ]
}

/// Whether a process command line (`/proc/PID/cmdline`, NUL-separated) is a
/// back desk's `dbus-run-session`.
pub fn is_back_desk(cmdline: &[u8]) -> bool {
    let text = String::from_utf8_lossy(cmdline);
    let mut args = text.split('\0');
    args.next().is_some_and(|a| a.ends_with("dbus-run-session"))
        && text.contains("--wayland-display\0cclinux-back-")
}

/// Where the running shell's process group is recorded.
pub fn pid_file(dir: &Path) -> std::path::PathBuf {
    dir.join("shell.pid")
}

/// Stop a back desk an earlier run left behind (it crashed or was killed before
/// it could stop it). Only a process group recorded in `pid_file` whose leader
/// still is a back desk is touched.
pub async fn reap(pid_file: &Path) {
    let Some(pid) = std::fs::read_to_string(pid_file)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
    else {
        return;
    };
    let ours = std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| is_back_desk(&c));
    if ours {
        tracing::info!("stopping a back desk left over from an earlier run");
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(format!("-{pid}"))
            .status()
            .await;
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let _ = std::fs::remove_file(pid_file);
}

/// The first line `dbus-run-session` gives us is the bus address.
pub fn parse_address(line: &str) -> Option<String> {
    let line = line.trim();
    (line.starts_with("unix:") || line.starts_with("tcp:")).then(|| line.to_string())
}

fn err(what: &str, e: impl std::fmt::Display) -> CoreError {
    CoreError::Desktop(format!("back desk {what}: {e}"))
}

/// The bus name a running app with the desktop id `id` owns
/// (`org.gnome.Ptyxis.desktop`); `None` for an id that is no such name
/// (`kitty.desktop`).
pub fn app_bus_name(id: &str) -> Option<&str> {
    let name = id.strip_suffix(".desktop").unwrap_or(id);
    zbus::names::WellKnownName::try_from(name).ok()?;
    Some(name)
}

/// Whether the app that owns `name` may be running on `bus`: true also when the
/// bus does not answer.
pub async fn may_be_running(bus: &str, name: &str) -> bool {
    let ask = async {
        let conn = zbus::connection::Builder::address(bus).build().await.ok()?;
        let dbus = zbus::fdo::DBusProxy::new(&conn).await.ok()?;
        let name = zbus::names::BusName::try_from(name).ok()?;
        dbus.name_has_owner(name).await.ok()
    };
    tokio::time::timeout(Duration::from_secs(2), ask)
        .await
        .ok()
        .flatten()
        .unwrap_or(true)
}

/// Seed the shell's settings under `dir/config`.
fn seed(dir: &Path) -> Result<()> {
    let settings = dir.join("config/glib-2.0/settings");
    std::fs::create_dir_all(&settings).map_err(|e| err("settings", e))?;
    std::fs::write(settings.join("keyfile"), KEYFILE).map_err(|e| err("settings", e))
}

impl Shell {
    /// The process group of the shell and everything started on the back desk.
    pub fn pgid(&self) -> Option<u32> {
        self.child.id()
    }

    /// Start the shell and wait until Mutter's ScreenCast API is on its bus.
    pub async fn start(dir: &Path, width: u32, height: u32) -> Result<Self> {
        seed(dir)?;
        let pid_file = pid_file(dir);
        reap(&pid_file).await;
        let user_runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| err("start", "XDG_RUNTIME_DIR is not set"))?;
        let runtime = runtime_dir(&user_runtime);
        private_dir(&runtime)?;
        let name = format!("cclinux-back-{}", std::process::id());
        let display = runtime.join(&name).to_string_lossy().into_owned();
        let mut child = Command::new("dbus-run-session")
            .arg("--")
            .arg("sh")
            .arg("-c")
            .arg(r#"echo "$DBUS_SESSION_BUS_ADDRESS"; exec gnome-shell "$@" >"$CCLINUX_BACKDESK_LOG" 2>&1"#)
            .arg("sh")
            .args(shell_args(width, height, &name))
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("PIPEWIRE_RUNTIME_DIR", &user_runtime)
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("GSETTINGS_BACKEND", "keyfile")
            .env("CCLINUX_BACKDESK_LOG", dir.join("shell.log"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| err("could not start dbus-run-session", e))?;
        if let Some(pid) = child.id() {
            let _ = std::fs::write(&pid_file, pid.to_string());
        }
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| err("start", "no stdout"))?;
        let mut line = String::new();
        let mut reader = BufReader::new(stdout);
        tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut line))
            .await
            .map_err(|_| err("start", "no bus address"))?
            .map_err(|e| err("start", e))?;
        let bus = parse_address(&line).ok_or_else(|| err("start", "no bus address"))?;
        let shell = Self {
            child,
            pid_file,
            bus,
            display,
        };
        shell.wait_ready().await?;
        Ok(shell)
    }

    async fn wait_ready(&self) -> Result<()> {
        let conn = zbus::connection::Builder::address(self.bus.as_str())
            .build()
            .await
            .map_err(|e| err("bus", e))?;
        let dbus = zbus::fdo::DBusProxy::new(&conn)
            .await
            .map_err(|e| err("bus", e))?;
        let name = zbus::names::BusName::try_from("org.gnome.Mutter.ScreenCast")
            .map_err(|e| err("bus", e))?;
        let until = Instant::now() + Duration::from_secs(25);
        while Instant::now() < until {
            if dbus.name_has_owner(name.clone()).await.unwrap_or(false) {
                // D-Bus activated apps (Files, Settings…) start from the bus, which
                // does not know the display yet.
                let vars = super::app_env(&self.bus, &self.display);
                let mut env: std::collections::HashMap<&str, &str> = vars
                    .iter()
                    .filter(|(k, _)| {
                        !matches!(*k, "DBUS_SESSION_BUS_ADDRESS" | "GSETTINGS_BACKEND")
                    })
                    .map(|(k, v)| (*k, v.as_str()))
                    .collect();
                // Never X11: that display is the user's screen.
                env.insert("DISPLAY", "");
                if let Err(e) = dbus.update_activation_environment(env).await {
                    tracing::warn!("back desk activation environment: {e}");
                }
                // The shell owns the name a moment before its first frame is drawn.
                tokio::time::sleep(Duration::from_millis(1500)).await;
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Err(err("start", "gnome-shell did not come up (see shell.log)"))
    }

    /// Stop the whole process group (bus, shell and everything started in it).
    pub async fn stop(mut self) {
        if let Some(pid) = self.child.id() {
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(format!("-{pid}"))
                .status()
                .await;
        }
        if tokio::time::timeout(Duration::from_secs(3), self.child.wait())
            .await
            .is_err()
        {
            let _ = self.child.kill().await;
        }
        let _ = std::fs::remove_file(&self.pid_file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bus_address() {
        assert_eq!(
            parse_address("unix:path=/tmp/dbus-x,guid=1\n").as_deref(),
            Some("unix:path=/tmp/dbus-x,guid=1")
        );
        assert_eq!(parse_address("\n"), None);
        assert_eq!(parse_address("gnome-shell: oops"), None);
    }

    #[test]
    fn an_app_s_bus_name_is_its_desktop_id() {
        assert_eq!(
            app_bus_name("org.gnome.Ptyxis.desktop"),
            Some("org.gnome.Ptyxis")
        );
        assert_eq!(app_bus_name("kitty.desktop"), None);
    }

    #[tokio::test]
    async fn an_app_on_a_bus_that_does_not_answer_may_be_running() {
        assert!(may_be_running("unix:path=/nonexistent/bus", "org.gnome.Ptyxis").await);
    }

    #[test]
    fn shell_runs_headless_with_one_monitor() {
        let a = shell_args(1280, 720, "cclinux-back-1").join(" ");
        assert!(a.contains("--headless"));
        assert!(a.contains("--virtual-monitor 1280x720"));
        assert!(a.contains("--wayland-display cclinux-back-1"));
    }

    #[test]
    fn only_reaps_our_own_shells() {
        let ours = b"dbus-run-session\0--\0sh\0-c\0echo\0sh\0--headless\0--wayland-display\0cclinux-back-42\0";
        assert!(is_back_desk(ours));
        assert!(is_back_desk(
            b"/usr/bin/dbus-run-session\0--\0sh\0--wayland-display\0cclinux-back-1\0"
        ));
        assert!(!is_back_desk(
            b"gnome-shell\0--wayland-display\0cclinux-back-1\0"
        ));
        assert!(!is_back_desk(b"dbus-run-session\0--\0my-script\0"));
        assert!(!is_back_desk(b""));
    }

    #[test]
    fn runtime_dir_is_private_to_the_back_desk() {
        assert_eq!(
            runtime_dir(Path::new("/run/user/1000")),
            Path::new("/run/user/1000/cclinux-backdesk")
        );
    }

    #[test]
    fn seeded_settings_skip_the_tour_and_extensions() {
        assert!(KEYFILE.contains("welcome-dialog-last-shown-version"));
        assert!(KEYFILE.contains("disable-user-extensions=true"));
    }
}
