//! Which log lines may go in a problem report. The log holds what was heard
//! (overheard conversations in the room too) and what the model said, so the
//! rule is positive: only warnings and errors, and the few kinds of INFO line
//! known to carry no user content (timings, state changes, start-up, devices,
//! versions), are kept. Debug lines, anything not in the logger's format and
//! every other INFO line are left out. In what is kept, quoted text (`{:?}`
//! of a string: a transcript, a model reply, a window title) becomes `"…"`,
//! what follows an error that quotes the model ("the model declined: …")
//! becomes `…`, and the two warnings known to carry model output are left
//! out whole.

/// INFO messages that carry no user content, by how they start.
const SAFE_INFO: &[&str] = &[
    "voice timing: ",
    crate::timing::PREFIX,
    "answer began ",
    "tokens (",
    "model: ",
    "microphone: ",
    "spoken approvals: ",
    "overlay extension ",
    "portals: ",
    "global shortcut ",
    "screen cast ",
    "screen stream ",
    "screen capture: ",
    "starting the back desk",
    "stopping the back desk",
    "stopping a back desk",
    "background tasks run on the back desk",
    "the last run did not exit cleanly",
    "offering a problem report: ",
    "the user asked for a problem report",
    "problem report: ended by the Stop key",
    "problem report card: ",
    "spoken approval: no answer in time",
    "spoken approval: only silence was heard",
    "spoken approval: ended by the Stop key",
    "spoken approval: stopped by voice",
    "spoken approval: the question was cut off",
    "spoken approval: ignored speech that began",
    "held back a request while",
    "stopped by a request while",
    "retrying the last request on the stronger model",
    "model.priority has no effect",
    "hands-free: wake word (score ",
    "hotkeys: ",
    "tray: icon shown",
    "ccwin is running",
    "cclinux is running",
];

/// INFO messages that carry no user content, whole.
const SAFE_INFO_EXACT: &[&str] = &[
    "hands-free: follow-up",
    "hands-free: listening for the wake word",
    "hands-free: that sounds unfinished; still listening",
    "hands-free: the user went on talking",
];

/// Warnings that carry what the model wrote (its reply, or a parse error
/// quoting it).
const WARN_WITH_CONTENT: &[&str] = &["model reply rejected", "follow-up check gave no verdict"];

/// `line` as a report may show it, or `None` to leave it out.
pub fn shareable(line: &str) -> Option<String> {
    let (level, message) = parse(line)?;
    let keep = match level {
        "WARN" | "ERROR" => !WARN_WITH_CONTENT.iter().any(|w| message.starts_with(w)),
        "INFO" => {
            SAFE_INFO_EXACT.contains(&message.trim_end())
                || SAFE_INFO.iter().any(|p| message.starts_with(p))
                || step_timing(message)
        }
        _ => false,
    };
    keep.then(|| without_model_words(&unquoted(line)))
}

/// Errors whose text goes on with the model's reply or refusal.
const MODEL_WORDS_AFTER: &[&str] = &[
    "could not read the model reply",
    "invalid action from model",
    "the model declined",
];

/// `line` with what follows a [`MODEL_WORDS_AFTER`] error made `…`: to the
/// last `)` when the error is in brackets, else to the end.
fn without_model_words(line: &str) -> String {
    let Some((at, marker)) = MODEL_WORDS_AFTER
        .iter()
        .filter_map(|m| line.find(m).map(|at| (at, *m)))
        .min()
    else {
        return line.to_string();
    };
    let from = at + marker.len();
    let (head, rest) = line.split_at(from);
    let bracketed = head.matches('(').count() > head.matches(')').count();
    let tail = match rest.rfind(')') {
        Some(close) if bracketed => &rest[close..],
        _ => "",
    };
    format!("{head}: …{tail}")
}

/// The level and the message of a line in `tracing_subscriber`'s format
/// (`2026-12-21T10:00:00.123Z  INFO cc_core::x: message`).
fn parse(line: &str) -> Option<(&str, &str)> {
    let levels = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR"];
    let (at, level) = line
        .split_whitespace()
        .take(3)
        .find(|w| levels.contains(w))
        .and_then(|w| Some((line.find(w)?, w)))?;
    let rest = &line[at + level.len()..];
    let (_, message) = rest.split_once(": ")?;
    Some((level, message.trim_start()))
}

/// "step 3 timing: …" (`session::timing`).
fn step_timing(message: &str) -> bool {
    message.strip_prefix("step ").is_some_and(|r| {
        let (n, rest) = r.split_once(' ').unwrap_or((r, ""));
        !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && rest.starts_with("timing: ")
    })
}

/// `line` with every double-quoted string replaced by `"…"`.
fn unquoted(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        out.push(c);
        if c != '"' {
            continue;
        }
        out.push('…');
        let mut escaped = false;
        for c in chars.by_ref() {
            match c {
                '\\' if !escaped => escaped = true,
                '"' if !escaped => break,
                _ => escaped = false,
            }
        }
        out.push('"');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "2026-12-21T10:00:00.123456Z";

    fn line(level: &str, target: &str, message: &str) -> String {
        format!("{AT} {level:>5} {target}: {message}")
    }

    /// Lines the real log sites write with what was heard or what the model
    /// said (`voice/turn.rs`, `voice/follow_up.rs`, `voice/listen.rs`,
    /// `approve/dialogue.rs`, `voice/speak.rs`, `voice/greet.rs`,
    /// `voice/intent.rs`, `session/turn.rs`, `memory/learn.rs`).
    fn planted() -> Vec<String> {
        let pin = "my PIN is the same as my birthday, 0412";
        vec![
            line(
                "INFO",
                "cc_assistant::voice::turn",
                &format!("turn check: 0.81 finished for {pin:?}"),
            ),
            line(
                "INFO",
                "cc_assistant::voice::follow_up",
                &format!("hands-free: follow-up not for me: {pin:?}"),
            ),
            line(
                "INFO",
                "cc_assistant::voice::listen",
                &format!("hands-free: ignored a look-alike (score 0.41, {pin:?})"),
            ),
            line(
                "INFO",
                "cc_assistant::approve::dialogue",
                &format!("spoken approval: \"yes, {pin}\""),
            ),
            line(
                "INFO",
                "cc_assistant::voice::speak",
                &format!("greeting: Good morning! You told me {pin}"),
            ),
            line(
                "INFO",
                "cc_assistant::voice::greet",
                &format!("greeting: model line not usable (\"{pin}\"); using a stock one"),
            ),
            line(
                "INFO",
                "cc_core::session::turn",
                &format!("step: say Your note says {pin}"),
            ),
            line(
                "INFO",
                "cc_assistant::memory::learn",
                &format!("memory: noted how to \"{pin}\""),
            ),
            line(
                "INFO",
                "cc_assistant::memory::learn",
                &format!("memory: not saved: {pin}"),
            ),
            line(
                "WARN",
                "cc_assistant::voice::intent",
                &format!("follow-up check gave no verdict (\"He said {pin}\"); accepting"),
            ),
            line(
                "WARN",
                "cc_core::session::turn",
                &format!("model reply rejected: expected `,` in {{say: {pin}}}"),
            ),
            line(
                "ERROR",
                "cc_assistant::session",
                &format!("could not handle {pin:?}"),
            ),
            // Errors that quote the model's reply or refusal, unquoted.
            line(
                "WARN",
                "cc_assistant::voice::turn",
                &format!(
                    "turn check failed (model request failed: the model declined: I won't \
                     repeat {pin}); taking the command as finished"
                ),
            ),
            line(
                "WARN",
                "cc_assistant::voice::intent",
                &format!(
                    "follow-up check failed (could not read the model reply: bad {pin}); accepting"
                ),
            ),
            line(
                "ERROR",
                "cc_assistant::session",
                &format!("turn failed: invalid action from model: say {pin}"),
            ),
            line("DEBUG", "cc_assistant::voice", &format!("heard {pin}")),
            format!("  heard: {pin}"),
        ]
    }

    #[test]
    fn what_was_heard_or_said_by_the_model_never_goes_in() {
        for l in planted() {
            if let Some(kept) = shareable(&l) {
                assert!(!kept.contains("0412"), "kept {kept:?} from {l:?}");
                assert!(!kept.contains("birthday"), "kept {kept:?} from {l:?}");
            }
        }
    }

    #[test]
    fn warnings_errors_and_safe_info_lines_are_kept() {
        for (l, want) in [
            (
                line(
                    "WARN",
                    "cc_assistant::voice::stream",
                    "text to speech failed: reset",
                ),
                None,
            ),
            (
                line(
                    "ERROR",
                    "cc_desktop",
                    "capture failed: Os { code: 5, message: \"Access is denied.\" }",
                ),
                Some(line(
                    "ERROR",
                    "cc_desktop",
                    "capture failed: Os { code: 5, message: \"…\" }",
                )),
            ),
            (
                line(
                    "INFO",
                    "cc_assistant::voice::listen",
                    "voice timing: speech end to transcript 420 ms",
                ),
                None,
            ),
            (
                line(
                    "INFO",
                    "cc_core::session::turn",
                    "step 2 timing: screenshot 120 ms, model 2300 ms (total 2420 ms)",
                ),
                None,
            ),
            (line("INFO", "cclinux::daemon", "model: anthropic"), None),
            (
                line(
                    "WARN",
                    "cc_assistant::voice::turn",
                    "turn check failed (model request failed: the model declined: no); taking \
                     the command as finished",
                ),
                Some(line(
                    "WARN",
                    "cc_assistant::voice::turn",
                    "turn check failed (model request failed: the model declined: …); taking \
                     the command as finished",
                )),
            ),
            (line("INFO", "cc_audio", "microphone: USB Headset"), None),
            (
                line(
                    "INFO",
                    "cc_assistant::voice::follow_up",
                    "hands-free: follow-up",
                ),
                None,
            ),
            (
                line(
                    "INFO",
                    "cc_assistant::report",
                    "offering a problem report: Failures",
                ),
                None,
            ),
        ] {
            let want = want.unwrap_or_else(|| l.clone());
            assert_eq!(shareable(&l), Some(want), "{l:?}");
        }
    }

    #[test]
    fn other_lines_are_left_out() {
        for l in [
            line(
                "INFO",
                "cc_assistant::report::send",
                "problem report sent: Filed(3)",
            ),
            line("INFO", "cc_core::session::turn", "step: click Send"),
            line("DEBUG", "cc_core", "voice timing: 3 ms"),
            "INFO started".to_string(),
            "not a log line".to_string(),
            String::new(),
        ] {
            assert_eq!(shareable(&l), None, "{l:?}");
        }
    }
}
