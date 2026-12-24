//! A Unix socket so `cclinux toggle|talk|stop` (e.g. from a GNOME custom shortcut)
//! can reach the running assistant. Protocol: one command per line.

use crate::instance::OwnSocket;
use cc_ui::UiCommand;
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
        "stop" => Request::Command(UiCommand::StopAll),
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
pub async fn serve(requests: UnboundedSender<Request>) -> anyhow::Result<OwnSocket> {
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
            let tx = requests.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let reply = match parse(&line) {
                        Some(r) => {
                            let _ = tx.send(r);
                            "ok\n"
                        }
                        None => "unknown command\n",
                    };
                    let _ = write.write_all(reply.as_bytes()).await;
                }
            });
        }
    });
    Ok(own)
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

    #[test]
    fn a_stop_from_a_terminal_says_so() {
        let stop = UiCommand::StopFrom(cc_ui::StopSource::Pipe);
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
