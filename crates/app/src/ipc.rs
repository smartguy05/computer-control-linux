//! A Unix socket so `cclinux toggle|talk|stop` (e.g. from a GNOME custom shortcut)
//! can reach the running assistant. Protocol: one command per line, answered with
//! `ok`; `status` is answered here, without the session, with one line of JSON
//! (`doctor::running::Status`).

use crate::doctor::running::Status;
use crate::instance::OwnSocket;
use cc_ui::{StopSource, UiCommand};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc::UnboundedSender;

/// What a client asked for (the global shortcuts send these too).
pub use cc_assistant::Request;

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("cclinux.sock")
}

/// Parse one line.
pub fn parse(line: &str) -> Option<Request> {
    let line = line.trim();
    Some(match line {
        "toggle" => Request::Toggle,
        "talk" => Request::Command(UiCommand::ToggleVoice),
        "stop" => Request::Command(UiCommand::StopFrom(StopSource::Pipe)),
        "show" => Request::Command(UiCommand::ShowPanel),
        "quit" => Request::Command(UiCommand::Quit),
        // `cclinux settings`: the user's own command, from a terminal.
        "settings" => Request::Command(UiCommand::Settings),
        _ => Request::Command(UiCommand::Submit(line.strip_prefix("ask ")?.to_string())),
    })
}

/// Another instance is listening on the socket.
pub async fn running() -> bool {
    UnixStream::connect(socket_path()).await.is_ok()
}

/// What a second `cclinux run` sends to the one already running: a click on the
/// launcher shows it, a hidden start (autostart) leaves it alone.
pub fn second_start(hidden: bool) -> Option<&'static str> {
    (!hidden).then_some("show")
}

/// Listen for clients; returns an error if another instance owns the socket.
/// The caller holds the instance lock, so a socket that still answers belongs to
/// a copy that takes no lock (a build from before it had one).
/// `status` says what this copy shows now.
pub async fn serve(
    requests: UnboundedSender<Request>,
    status: impl Fn() -> Status + Clone + Send + 'static,
) -> anyhow::Result<OwnSocket> {
    let path = socket_path();
    if UnixStream::connect(&path).await.is_ok() {
        anyhow::bail!(
            "an older cclinux is still running; quit it first (`cclinux quit` or its tray menu)"
        );
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    let own = OwnSocket::bound(&path)?;
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (tx, status) = (requests.clone(), status.clone());
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let reply = answer(&line, &tx, &status);
                    let _ = write.write_all(format!("{reply}\n").as_bytes()).await;
                }
            });
        }
    });
    Ok(own)
}

/// The reply to one line; a request goes to the session on `requests`.
fn answer(line: &str, requests: &UnboundedSender<Request>, status: impl Fn() -> Status) -> String {
    if line.trim() == "status" {
        return serde_json::to_string(&status()).unwrap_or_default();
    }
    match parse(line) {
        Some(r) => {
            let _ = requests.send(r);
            "ok".into()
        }
        None => "unknown command".into(),
    }
}

/// What the running copy answers to `status`; `None` when none runs or answers.
pub async fn status() -> Option<String> {
    let ask = async {
        let mut stream = UnixStream::connect(socket_path()).await.ok()?;
        stream.write_all(b"status\n").await.ok()?;
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).await.ok()?;
        Some(reply)
    };
    tokio::time::timeout(std::time::Duration::from_secs(2), ask)
        .await
        .ok()
        .flatten()
}

/// Client side.
pub async fn send(command: &str) -> anyhow::Result<()> {
    let mut stream = UnixStream::connect(socket_path())
        .await
        .map_err(|_| anyhow::anyhow!("cclinux is not running; start it with `cclinux`"))?;
    stream.write_all(format!("{command}\n").as_bytes()).await?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).await?;
    anyhow::ensure!(reply.trim() == "ok", "assistant replied: {}", reply.trim());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(parse("toggle"), Some(Request::Toggle));
        assert_eq!(
            parse("ask open files"),
            Some(Request::Command(UiCommand::Submit("open files".into())))
        );
        assert_eq!(parse("bogus"), None);
    }

    /// Without the session: it answers also while that is busy.
    #[test]
    fn status_is_answered_at_once_and_is_no_request() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let shown = Status {
            overlay: true,
            tray: false,
        };
        let reply = answer("status", &tx, || shown);
        assert_eq!(serde_json::from_str::<Status>(&reply).unwrap(), shown);
        assert!(rx.try_recv().is_err());
        assert_eq!(answer("show", &tx, || shown), "ok");
        assert_eq!(rx.try_recv(), Ok(Request::Command(UiCommand::ShowPanel)));
        assert_eq!(answer("bogus", &tx, || shown), "unknown command");
    }

    #[test]
    fn a_stop_from_a_terminal_says_so() {
        let stop = UiCommand::StopFrom(StopSource::Pipe);
        assert_eq!(parse("stop"), Some(Request::Command(stop)));
    }

    #[test]
    fn the_settings_command_asks_for_the_settings_window() {
        assert_eq!(
            parse("settings"),
            Some(Request::Command(UiCommand::Settings))
        );
    }

    #[test]
    fn a_second_start_shows_the_running_one() {
        let command = second_start(false).expect("a launcher click does something");
        assert_eq!(parse(command), Some(Request::Command(UiCommand::ShowPanel)));
        assert_eq!(second_start(true), None);
    }
}
