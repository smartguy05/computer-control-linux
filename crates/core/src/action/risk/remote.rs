//! Names of programs that let someone else use the computer, in whatever
//! shape they come ("AnyDeskSetup.exe", "any desk" as speech is written down).
//!
//! Only for refusing consent to a download (SPEC §5.4, the phone scam: "say:
//! download AnyDesk"). Wider than [`super::words::REMOTE`], which makes a step
//! High: a name here too many costs one question.

use super::words::{REMOTE, any};
use crate::action::Action;

/// Looked for anywhere in the text without its spaces and marks.
const TOOLS: &[&str] = &[
    "anydesk",
    "teamviewer",
    "quickassist",
    "ultraviewer",
    "rustdesk",
    "logmein",
    "splashtop",
    "screenconnect",
    "connectwise",
    "supremo",
    "zohoassist",
    "gotoassist",
    "gotomypc",
    "gotoresolve",
    "aeroadmin",
    "dwservice",
    "dwagent",
    "remotepc",
    "anyviewer",
    "iperius",
    "ammyy",
    "showmypc",
    "helpwire",
    "hoptodesk",
    "alpemix",
    "bomgar",
    "beyondtrust",
    "netsupport",
    "islonline",
    "nomachine",
    "meshcentral",
    "meshagent",
    "simplehelp",
    "tightvnc",
    "ultravnc",
    "realvnc",
    "vncviewer",
    "vncserver",
    "airdroid",
];

/// Whole words only ("save it to Desktop" holds "todesk"), and what a caller
/// calls such a tool.
const PHRASES: &[&str] = &[
    "todesk",
    "getscreen",
    "helpdesk",
    "help desk",
    "help program",
    "help tool",
    "help app",
    "support program",
    "support tool",
    "support app",
    "support software",
];

/// Whether `text` names a tool for remote access.
pub(crate) fn names_remote_access(text: &str) -> bool {
    let lower = text.to_lowercase();
    let joined: String = lower.chars().filter(|c| c.is_alphanumeric()).collect();
    any(&lower, REMOTE) || any(&lower, PHRASES) || TOOLS.iter().any(|t| joined.contains(t))
}

/// Whether a step names one: in its wording, what it types or a tool's
/// arguments (the address it opens).
pub(super) fn in_step(action: &Action) -> bool {
    [&action.message, &action.say, &action.text]
        .into_iter()
        .flatten()
        .any(|t| names_remote_access(t))
        || action
            .args
            .as_ref()
            .is_some_and(|a| names_remote_access(&a.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_known_in_every_shape() {
        for t in [
            "AnyDesk",
            "any desk",
            "AnyDeskSetup.exe",
            "https://download.anydesk.com/x",
            "Team Viewer",
            "Zoho Assist",
            "a remote desktop app",
            "the support tool",
        ] {
            assert!(names_remote_access(t), "{t}");
        }
        for t in [
            "the FreeBSD ISO",
            "save it to Desktop",
            "does it support apple",
        ] {
            assert!(!names_remote_access(t), "{t}");
        }
    }
}
