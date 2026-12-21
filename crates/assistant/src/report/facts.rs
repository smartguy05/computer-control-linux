//! The facts a report is built from (`cc_core::report::Facts`): who and where
//! from `[report]` and the machine, the binary's version, the settings, the
//! log's tail. The turns and the reason come from the caller.

use super::About;
use cc_core::config::Config;
use cc_core::report::{Facts, LOG_LINES, Reason, TurnFacts, flags, log::shareable};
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

/// File endings that are not part of an app's name.
const SUFFIXES: [&str; 5] = [".desktop", ".lnk", ".exe", ".appref-ms", ".url"];

/// What to keep out of a report for the hidden apps `ids`: desktop IDs on
/// Linux; `.lnk`/`.exe` names, paths and AUMIDs (`Vendor.App_hash!Entry`) on
/// Windows. Each ID without its file ending, and its app name
/// ("org.signal.Signal" → also "Signal"; "Bitwarden.lnk" → "Bitwarden";
/// "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App" → also
/// "WindowsCalculator"), case ignored by the builder.
pub(crate) fn hidden_names(ids: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        let id = without_suffix(id.trim());
        // A path: its file name.
        let file = id.rsplit(['\\', '/']).next().unwrap_or(id);
        let file = without_suffix(file);
        // An AUMID: the package family's name, without its publisher hash.
        let base = match file.split_once('!') {
            Some((family, _)) => family.split('_').next().unwrap_or(family),
            None => file,
        };
        let last = base.rsplit('.').next().unwrap_or(base);
        for name in [id, base, last] {
            if name.chars().count() >= 3
                && !out.iter().any(|o: &String| o.eq_ignore_ascii_case(name))
            {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// `name` without a file ending in [`SUFFIXES`] (case ignored).
fn without_suffix(name: &str) -> &str {
    for suffix in SUFFIXES {
        let cut = name.len().saturating_sub(suffix.len());
        if cut > 0 && name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(suffix) {
            return &name[..cut];
        }
    }
    name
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

/// The last [`LOG_LINES`] lines of the log at `path` that may be shared
/// (`report::log::shareable`: no transcripts, no model output), or `None` if
/// it cannot be read.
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
    let kept: Vec<String> = lines.iter().filter_map(|l| shareable(l)).collect();
    let from = kept.len().saturating_sub(LOG_LINES);
    Some(kept[from..].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_tail_is_its_last_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.log");
        let text: String = (0..500)
            .map(|i| format!("2026-12-21T10:00:00Z  WARN cc_x: line {i}\n"))
            .collect();
        std::fs::write(&path, text).unwrap();
        let tail = log_tail(&path).unwrap();
        assert_eq!(tail.len(), LOG_LINES);
        assert_eq!(
            tail.last().unwrap(),
            "2026-12-21T10:00:00Z  WARN cc_x: line 499"
        );
        assert_eq!(log_tail(&dir.path().join("none.log")), None);
    }

    #[test]
    fn the_log_tail_leaves_out_what_was_heard() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.log");
        let heard = "my PIN is the same as my birthday, 0412";
        let text = format!(
            "2026-12-21T10:00:00Z  INFO cc_assistant::voice::follow_up: hands-free: follow-up not for me: {heard:?}\n\
             2026-12-21T10:00:01Z  INFO cc_assistant::voice::turn: turn check: 0.90 finished for {heard:?}\n\
             2026-12-21T10:00:02Z  WARN cc_assistant::voice::stream: text to speech failed: reset\n"
        );
        std::fs::write(&path, text).unwrap();
        let tail = log_tail(&path).unwrap();
        assert_eq!(tail.len(), 1, "{tail:?}");
        assert!(tail[0].ends_with("text to speech failed: reset"));
    }

    #[test]
    fn hidden_apps_are_named_by_id_and_by_their_last_part() {
        let names = hidden_names(&["org.signal.Signal".into(), "keepassxc.desktop".into()]);
        assert_eq!(names, ["org.signal.Signal", "Signal", "keepassxc"]);
    }

    #[test]
    fn windows_names_give_the_app_name() {
        let names = hidden_names(&["Bitwarden.lnk".into()]);
        assert_eq!(names, ["Bitwarden"], "no bare \"lnk\"");
        let names = hidden_names(&["C:\\Program Files\\KeePass\\KeePass.exe".into()]);
        assert!(names.iter().any(|n| n == "KeePass"), "{names:?}");
        assert!(
            !names.iter().any(|n| n.eq_ignore_ascii_case("exe")),
            "{names:?}"
        );
        let names = hidden_names(&[
            "8bitSolutionsLLC.bitwardendesktop_h4e712dmw3xyy!bitwardendesktop".into(),
        ]);
        assert!(names.iter().any(|n| n == "bitwardendesktop"), "{names:?}");
        assert!(
            !names.iter().any(|n| n.contains('!') && n.len() < 20),
            "{names:?}"
        );
        let names = hidden_names(&["Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into()]);
        assert!(names.iter().any(|n| n == "WindowsCalculator"), "{names:?}");
        assert!(
            !names.iter().any(|n| n == "App"),
            "a generic entry point is no name: {names:?}"
        );
        assert_eq!(
            hidden_names(&["Bänk€".into()]),
            ["Bänk€"],
            "no panic on other letters"
        );
        let names = hidden_names(&["signal-desktop.desktop".into(), "Signal.LNK".into()]);
        assert!(names.iter().any(|n| n == "signal-desktop"), "{names:?}");
        assert!(names.iter().any(|n| n == "Signal"), "{names:?}");
    }
}
