//! Chrome on the back desk: a fresh, logged-out profile per task, and the URL of
//! the page it is showing (for the hand-off).
//!
//! Chrome locks a profile to one running instance, so the user's own Chrome can
//! never be shared. Each task gets an empty `--user-data-dir`, deleted afterwards.
//! `--remote-debugging-port=0` makes Chrome write its port into
//! `DevToolsActivePort` there; we only use it to read the open pages' URLs.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Binaries to try, in order.
const BINARIES: [&str; 4] = [
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
];

/// Whether a desktop entry id or name is a Chrome-family browser.
pub fn is_chrome(id_or_name: &str) -> bool {
    let s = id_or_name.to_ascii_lowercase();
    s.contains("chrome") || s.contains("chromium")
}

/// The first Chrome-family binary on `PATH`.
pub fn binary() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    BINARIES.iter().find_map(|b| {
        std::env::split_paths(&path)
            .map(|d| d.join(b))
            .find(|p| p.is_file())
    })
}

/// Arguments for a Chrome on the back desk using `profile`.
pub fn args(profile: &Path, url: Option<&str>) -> Vec<String> {
    let mut a = vec![
        format!("--user-data-dir={}", profile.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-sync".into(),
        "--mute-audio".into(),
        "--password-store=basic".into(),
        "--ozone-platform=wayland".into(),
        "--remote-debugging-address=127.0.0.1".into(),
        "--remote-debugging-port=0".into(),
        "--start-maximized".into(),
    ];
    if let Some(u) = url {
        a.push(u.to_string());
    }
    a
}

/// The port from `DevToolsActivePort` (first line).
pub fn parse_port(file: &str) -> Option<u16> {
    file.lines().next()?.trim().parse().ok()
}

/// The URL of the most recently used page in `/json/list` output. Chrome lists
/// pages most recently active first.
pub fn active_page(json: &str) -> Option<String> {
    let list: serde_json::Value = serde_json::from_str(json).ok()?;
    list.as_array()?
        .iter()
        .filter(|t| t["type"] == "page")
        .filter_map(|t| t["url"].as_str())
        .find(|u| u.starts_with("http://") || u.starts_with("https://"))
        .map(str::to_string)
}

/// The URL Chrome in `profile` is showing, if it is running there.
pub async fn current_url(profile: &Path) -> Option<String> {
    let file = tokio::fs::read_to_string(profile.join("DevToolsActivePort"))
        .await
        .ok()?;
    let port = parse_port(&file)?;
    let body = tokio::time::timeout(Duration::from_secs(2), get_json(port))
        .await
        .ok()??;
    active_page(&body)
}

/// `GET /json/list`. Chrome's DevTools server ignores HTTP/1.0 and keeps the
/// connection open, so read exactly `Content-Length` bytes.
async fn get_json(port: u16) -> Option<String> {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .ok()?;
    let req =
        format!("GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.ok()?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = s.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(body) = complete_body(&buf) {
            return Some(body);
        }
    }
    complete_body(&buf)
}

/// The body of an HTTP response once all of it has arrived.
pub fn complete_body(buf: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(buf).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let len = head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| v.trim().parse::<usize>().ok())?
    })?;
    (body.len() >= len).then(|| body[..len].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_chrome_entries() {
        assert!(is_chrome("google-chrome.desktop"));
        assert!(is_chrome("Chromium"));
        assert!(!is_chrome("firefox"));
    }

    #[test]
    fn profile_is_isolated_and_logged_out() {
        let a = args(Path::new("/tmp/p1"), Some("https://example.com")).join(" ");
        assert!(a.contains("--user-data-dir=/tmp/p1"));
        assert!(a.contains("--no-first-run"));
        assert!(a.contains("--remote-debugging-address=127.0.0.1"));
        assert!(a.ends_with("https://example.com"));
    }

    #[test]
    fn waits_for_the_whole_body() {
        let head = "HTTP/1.1 200 OK\r\nContent-Length:4\r\n\r\n";
        assert_eq!(complete_body(format!("{head}[]").as_bytes()), None);
        assert_eq!(
            complete_body(format!("{head}[{{}}]").as_bytes()).as_deref(),
            Some("[{}]")
        );
    }

    #[test]
    fn reads_port_and_active_page() {
        assert_eq!(parse_port("41321\n/devtools/browser/abc\n"), Some(41321));
        assert_eq!(parse_port(""), None);
        let json = r#"[
            {"type":"service_worker","url":"https://x.com/sw.js"},
            {"type":"page","url":"chrome://newtab/"},
            {"type":"page","url":"https://news.example/story"},
            {"type":"page","url":"https://older.example/"}
        ]"#;
        assert_eq!(
            active_page(json).as_deref(),
            Some("https://news.example/story")
        );
        assert_eq!(active_page("[]"), None);
    }
}
