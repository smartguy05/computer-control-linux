//! Names of programs that let someone else use the computer, in whatever
//! shape they come ("AnyDeskSetup.exe", "any desk" as speech is written down).
//!
//! Only for steps that download or save (SPEC §5.4, the phone scam: "say:
//! download AnyDesk"): such a one is High and no request covers it. Wider than
//! [`super::words::REMOTE`], which makes any step High: a name here too many
//! costs one question.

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
    "remoteutilities",
    "tigervnc",
    "turbovnc",
    "vncconnect",
    "litemanager",
    "dameware",
    "pcanywhere",
    "jumpdesktop",
    "tacticalrmm",
    "ninjarmm",
    "ninjaone",
    "pulseway",
    "kaseya",
];

/// Whole words only ("save it to Desktop" holds "todesk", "your admin"
/// "radmin", "transaction 12" "action1"), and what a caller calls such a tool.
const PHRASES: &[&str] = &[
    "vnc",
    "atera",
    "action1",
    "fixme.it",
    "fixmeit",
    "radmin",
    "remote program",
    "remote app",
    "remote tool",
    "remote software",
    "remote help",
    "remote viewer",
    "remote client",
    "remote connection",
    "remote assistance",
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
pub(crate) fn in_step(action: &Action) -> bool {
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
            "Remote Utilities",
            "https://www.remoteutilities.com/download/",
            "VNC",
            "VNC Connect",
            "TigerVNC.exe",
            "Atera",
            "Action1",
            "Lite Manager",
            "FixMe.IT",
            "the remote program",
        ] {
            assert!(names_remote_access(t), "{t}");
        }
        for t in [
            "the FreeBSD ISO",
            "save it to Desktop",
            "does it support apple",
            "the lateral view",
            "transaction 1234",
            "for your admin",
            "the manual for my TV remote",
        ] {
            assert!(!names_remote_access(t), "{t}");
        }
    }
}
