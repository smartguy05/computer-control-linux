//! Which apps and files the back desk opens as they are. Only its own Chrome
//! has a fresh profile there: any other app starts on the user's real one, so
//! another browser, his mail or his chat would put a task he cannot see inside
//! his accounts. Browsers open as the task's own Chrome instead, and apps that
//! are signed in are refused, whoever chose the background.
//!
//! The app's own categories say what it is; the names are for apps that do not
//! say. An app neither knows opens as before.

use super::browser;
use cc_core::traits::AppEntry;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How something opens on the back desk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// In the task's own Chrome, logged out.
    OwnBrowser,
    /// Not at all: it is where he is signed in.
    Refused,
    AsItIs,
}

const BROWSERS: [&str; 12] = [
    "firefox",
    "brave",
    "vivaldi",
    "opera",
    "microsoft-edge",
    "epiphany",
    "librewolf",
    "waterfox",
    "falkon",
    "konqueror",
    "zen-browser",
    "web browser",
];

/// Apps that hold his accounts but may not say so in their categories.
const ACCOUNTS: [&str; 33] = [
    "thunderbird",
    "evolution",
    "geary",
    "kmail",
    "mailspring",
    "outlook",
    "slack",
    "discord",
    "telegram",
    "signal-desktop",
    "whatsapp",
    "messenger",
    "element-desktop",
    "fractal",
    "skype",
    "zoom",
    "teams",
    "spotify",
    "steam",
    "dropbox",
    "nextcloud",
    "onedrive",
    "insync",
    "bitwarden",
    "1password",
    "keepass",
    "seahorse",
    "chatgpt",
    "claude",
    "notion",
    "todoist",
    "online-accounts",
    "email client",
];

/// Categories of apps that are signed in to something.
const SIGNED_IN: [&str; 11] = [
    "Email",
    "Chat",
    "InstantMessaging",
    "IRCClient",
    "Telephony",
    "VideoConference",
    "ContactManagement",
    "Calendar",
    "News",
    "Feed",
    "RemoteAccess",
];

/// The categories in a `.desktop` file's text.
fn categories(entry: &str) -> Vec<&str> {
    entry
        .lines()
        .map(str::trim)
        .skip_while(|l| *l != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| l.strip_prefix("Categories")?.trim_start().strip_prefix('='))
        .map(|v| v.split(';').map(str::trim).collect())
        .unwrap_or_default()
}

/// How the app called `names` (its id, name, generic name), whose `.desktop`
/// file holds `entry`, opens.
fn opens(names: &[&str], entry: &str) -> Opens {
    let names: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let called = |of: &[&str]| names.iter().any(|n| of.iter().any(|a| n.contains(a)));
    let categories = categories(entry);
    let is = |of: &[&str]| categories.iter().any(|c| of.contains(c));
    if names.iter().any(|n| browser::is_chrome(n)) || called(&BROWSERS) || is(&["WebBrowser"]) {
        return Opens::OwnBrowser;
    }
    // Other network apps are most likely signed in too; one that only
    // transfers files is not.
    let network = is(&["Network"]) && !is(&["FileTransfer", "P2P"]);
    if called(&ACCOUNTS) || is(&SIGNED_IN) || network {
        return Opens::Refused;
    }
    Opens::AsItIs
}

/// How `app` opens on the back desk.
pub fn app(app: &AppEntry) -> Opens {
    let entry = std::fs::read_to_string(&app.path).unwrap_or_default();
    let generic = app.generic_name.as_deref().unwrap_or_default();
    opens(&[&app.id, &app.name, generic], &entry)
}

/// How the file at `path` opens, as far as its name says: a web page in the
/// task's browser, a message or a calendar entry not at all.
fn by_name(path: &Path) -> Option<Opens> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "eml" | "msg" | "mbox" | "ics" | "vcf" | "url" | "webloc" | "desktop" => {
            Some(Opens::Refused)
        }
        _ => cc_core::traits::is_page_file(path).then_some(Opens::OwnBrowser),
    }
}

/// How the file at `path` opens on the back desk: by its name, else by the app
/// that opens such files for him.
pub async fn file(path: &Path) -> Opens {
    if let Some(known) = by_name(path) {
        return known;
    }
    // A folder, or nothing there (`gio` says so).
    if !path.is_file() {
        return Opens::AsItIs;
    }
    let Some(entry) = handler(path).await else {
        return Opens::AsItIs;
    };
    let id = entry.file_name().unwrap_or_default().to_string_lossy();
    let text = std::fs::read_to_string(&entry).unwrap_or_default();
    opens(&[&id], &text)
}

/// The `.desktop` file of the app that opens `path` for him.
async fn handler(path: &Path) -> Option<PathBuf> {
    let kind = xdg_mime(&["query".as_ref(), "filetype".as_ref(), path.as_os_str()]).await?;
    let id = xdg_mime(&["query".as_ref(), "default".as_ref(), kind.as_ref()]).await?;
    crate::apps::entry_file(&id)
}

async fn xdg_mime(args: &[&std::ffi::OsStr]) -> Option<String> {
    let run = tokio::process::Command::new("xdg-mime")
        .args(args)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(5), run)
        .await
        .ok()?
        .ok()?;
    let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(categories: &str) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nCategories={categories}\n[Desktop Action x]\nCategories=Email;\n"
        )
    }

    #[test]
    fn only_apps_without_his_accounts_open_as_they_are() {
        for (names, categories, want) in [
            (
                ["firefox_firefox.desktop", "Firefox"],
                "GNOME;Network;WebBrowser;",
                Opens::OwnBrowser,
            ),
            (["firefox.desktop", "Firefox"], "", Opens::OwnBrowser),
            (
                ["brave_brave.desktop", "Brave"],
                "Network;WebBrowser;",
                Opens::OwnBrowser,
            ),
            (
                ["google-chrome.desktop", "Google Chrome"],
                "",
                Opens::OwnBrowser,
            ),
            (
                ["x.desktop", "Some Browser"],
                "WebBrowser;",
                Opens::OwnBrowser,
            ),
            (
                ["thunderbird.desktop", "Thunderbird"],
                "Network;Email;",
                Opens::Refused,
            ),
            (["slack_slack.desktop", "Slack"], "", Opens::Refused),
            (
                ["org.gnome.Calendar.desktop", "Calendar"],
                "Office;Calendar;Core;",
                Opens::Refused,
            ),
            (["my-bank.desktop", "My Bank"], "Network;", Opens::Refused),
            (
                ["steam_steam.desktop", "Steam"],
                "Network;FileTransfer;Game;",
                Opens::Refused,
            ),
            (
                ["transmission-gtk.desktop", "Transmission"],
                "Network;FileTransfer;P2P;",
                Opens::AsItIs,
            ),
            (
                ["org.gnome.Nautilus.desktop", "Files"],
                "GNOME;GTK;Utility;Core;FileManager;",
                Opens::AsItIs,
            ),
            (
                ["libreoffice-writer.desktop", "LibreOffice Writer"],
                "Office;WordProcessor;",
                Opens::AsItIs,
            ),
            (
                ["org.gnome.Calculator.desktop", "Calculator"],
                "Utility;Calculator;",
                Opens::AsItIs,
            ),
        ] {
            assert_eq!(opens(&names, &entry(categories)), want, "{names:?}");
        }
    }

    #[test]
    fn a_page_or_a_message_never_opens_his_own_browser_or_mail() {
        let of = |name: &str| by_name(Path::new(name));
        assert_eq!(of("/home/u/Saved.HTML"), Some(Opens::OwnBrowser));
        assert_eq!(of("/home/u/letter.eml"), Some(Opens::Refused));
        assert_eq!(of("/home/u/report.pdf"), None, "the app that opens it says");
        assert_eq!(of("/home/u/Documents"), None);
    }

    #[test]
    fn an_app_s_file_tells_what_it_is() {
        let dir = std::env::temp_dir().join(format!("cclinux-accounts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("letters.desktop");
        std::fs::write(&path, entry("Email;")).unwrap();
        let app_entry = AppEntry {
            id: "letters.desktop".into(),
            path,
            name: "Letters".into(),
            generic_name: None,
            keywords: vec![],
        };
        assert_eq!(app(&app_entry), Opens::Refused);
        let _ = std::fs::remove_dir_all(dir);
    }
}
