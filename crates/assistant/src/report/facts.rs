//! The facts a report is built from (`cc_core::report::Facts`): who and where
//! from `[report]` and the machine, the binary's version, the settings, the
//! log's tail. The turns and the reason come from the caller.

use super::About;
use cc_core::config::Config;
use cc_core::report::{Facts, LOG_LINES, Reason, TurnFacts, flags};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The most of the log file read from its end.
const LOG_TAIL_BYTES: u64 = 128 * 1024;

/// The facts for a report on `reason`. `hidden`: names of hidden apps (left out).
pub(crate) fn facts(
    cfg: &Config,
    about: &About,
    reason: Reason,
    note: &str,
    turns: Vec<TurnFacts>,
    hidden: Vec<String>,
) -> Facts {
    let r = &cfg.report;
    Facts {
        reporter: r.reporter.trim().to_string(),
        email: r.reporter_email.trim().to_string(),
        machine: machine_name(),
        app: cc_core::app::name().to_string(),
        version: about.version.clone(),
        os: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        time: jiff::ZonedDateTime::now(),
        reason,
        note: note.trim().to_string(),
        turns,
        provider: cfg.model.provider.key_name().to_string(),
        model: cfg.model.model_id().to_string(),
        flags: flags(cfg),
        log: about.log.as_deref().and_then(log_tail),
        hidden,
    }
}

/// What to keep out of a report for the hidden apps `ids` (desktop IDs, or
/// `.lnk`/exe names on Windows): each ID and its last part
/// ("org.signal.Signal" → also "signal"), case ignored by the builder.
pub(crate) fn hidden_names(ids: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        let id = id.trim();
        let id = id.strip_suffix(".desktop").unwrap_or(id);
        let id = id.strip_suffix(".exe").unwrap_or(id);
        let last = id.rsplit(['.', '\\', '/']).next().unwrap_or(id);
        for name in [id, last] {
            if name.chars().count() >= 3
                && !out.iter().any(|o: &String| o.eq_ignore_ascii_case(name))
            {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// This computer's name: `COMPUTERNAME` (Windows), `HOSTNAME`, `/etc/hostname`.
fn machine_name() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .chain(std::fs::read_to_string("/etc/hostname").ok())
        .map(|n| n.trim().to_string())
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| "this computer".to_string())
}

/// The last [`LOG_LINES`] lines of the log at `path` (`None` if it cannot be read).
fn log_tail(path: &Path) -> Option<Vec<String>> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(LOG_TAIL_BYTES);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<&str> = text.lines().collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0); // Most likely cut in the middle.
    }
    let from = lines.len().saturating_sub(LOG_LINES);
    Some(lines[from..].iter().map(|l| l.to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_tail_is_its_last_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.log");
        let text: String = (0..500).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&path, text).unwrap();
        let tail = log_tail(&path).unwrap();
        assert_eq!(tail.len(), LOG_LINES);
        assert_eq!(tail.last().unwrap(), "line 499");
        assert_eq!(log_tail(&dir.path().join("none.log")), None);
    }

    #[test]
    fn hidden_apps_are_named_by_id_and_by_their_last_part() {
        let names = hidden_names(&["org.signal.Signal".into(), "keepassxc.desktop".into()]);
        assert_eq!(names, ["org.signal.Signal", "Signal", "keepassxc"]);
    }
}
