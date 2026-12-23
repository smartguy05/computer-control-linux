//! Paths in a command: whether one is outside the user's own folders, a whole
//! disk, and how it is said ("Downloads", never a path).

use super::Warning;
use super::split::SUBSTITUTED;

/// Longest file or folder name said; a longer one is said by its kind ("a
/// Fedora disk image"), never cut or counted.
const NAME_CHARS: usize = 30;

/// Files that run by themselves when a terminal opens or he logs in.
const STARTUP_FILES: &[&str] = &[
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".bash_logout",
    ".bash_aliases",
    ".profile",
    ".zshrc",
    ".zprofile",
    ".zshenv",
    ".zlogin",
    ".cshrc",
    ".tcshrc",
    ".kshrc",
    ".xprofile",
    ".xinitrc",
    ".xsession",
    ".xsessionrc",
    ".pam_environment",
    "config.fish",
    "profile.ps1",
    "microsoft.powershell_profile.ps1",
];

/// Folders whose files run by themselves (as `/`-separated, lower case).
const STARTUP_DIRS: &[&str] = &[
    ".config/autostart",
    ".config/systemd/user",
    ".local/share/systemd/user",
    ".config/environment.d",
    ".config/fish",
    ".local/bin",
    "start menu/programs/startup",
];

/// A file or folder whose change is a danger of its own, wherever the
/// command is: his SSH keys ([`Warning::GivesAccess`]) or what starts by
/// itself ([`Warning::Startup`]: shell startup files, autostart, his own
/// programs folders).
pub(super) fn special(path: &str) -> Option<Warning> {
    let lower = path.trim().to_lowercase().replace('\\', "/");
    let parts: Vec<&str> = lower.split('/').filter(|p| !p.is_empty()).collect();
    let last = *parts.last()?;
    if last.starts_with("authorized_keys") || last == ".ssh" {
        return Some(Warning::GivesAccess);
    }
    if parts.contains(&".ssh") {
        // `~/.ssh/rc` and `config` run commands as he connects.
        return Some(Warning::Startup);
    }
    let joined = format!("/{}", parts.join("/"));
    let in_dir = STARTUP_DIRS
        .iter()
        .any(|d| joined.contains(&format!("/{d}/")) || joined.ends_with(&format!("/{d}")));
    // `~/bin`: his own programs, found before the system's.
    let home_bin = parts.len() >= 2 && HOME_SIGNS.contains(&parts[0]) && parts[1] == "bin";
    (STARTUP_FILES.contains(&last) || in_dir || home_bin).then_some(Warning::Startup)
}

/// A long file name as said: its kind, with its first word when that is a
/// name ("a Fedora disk image", "an archive").
fn by_kind(name: &str) -> String {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    let kind = match ext.as_str() {
        "iso" | "img" | "dmg" | "vhd" | "vhdx" | "qcow2" | "raw" => "disk image",
        "zip" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" | "tar" => "archive",
        "deb" | "rpm" | "msi" | "exe" | "appimage" | "flatpakref" | "pkg" | "snap" => "installer",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "rtf" | "md" => "document",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "svg" => "picture",
        "mp4" | "mkv" | "avi" | "mov" | "webm" => "video",
        "mp3" | "ogg" | "flac" | "wav" | "m4a" => "sound file",
        "sh" | "ps1" | "py" | "bat" | "cmd" => "script",
        _ => "file",
    };
    let stem: String = name.chars().take_while(char::is_ascii_alphabetic).collect();
    if stem.len() >= 3 && stem.starts_with(|c: char| c.is_ascii_uppercase()) {
        return format!("a {stem} {kind}");
    }
    let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {kind}")
}

/// Where the command's relative paths are, as far as its `cd`s say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::action) enum Cwd {
    /// The home folder or below it (a terminal starts there).
    #[default]
    Home,
    /// Somewhere else, or not known.
    Elsewhere,
}

/// The ways of writing the home folder at a path's start.
const HOME_SIGNS: &[&str] = &[
    "~",
    "$home",
    "${home}",
    "%userprofile%",
    "$env:userprofile",
    "$env:home",
];

/// Folders anyone may write to that hold nothing of his.
const SCRATCH: &[&str] = &[
    "/tmp",
    "/var/tmp",
    "/dev/null",
    "/dev/stdout",
    "/dev/stderr",
];

/// Whether writing to `path` changes something outside his own folders:
/// anywhere not under the home folder (`home`, `~` and its other spellings)
/// or a scratch folder, a path that climbs out with `..`, one made from a
/// variable or a substitution (not known), and, after a `cd` elsewhere,
/// every relative one.
pub(super) fn outside(path: &str, home: Option<&str>, cwd: Cwd) -> bool {
    let p = path.trim();
    if p.is_empty() {
        return false;
    }
    let lower = p.to_lowercase();
    if lower.split(['/', '\\']).any(|c| c == "..") {
        return true;
    }
    if HOME_SIGNS.iter().any(|h| {
        lower == *h || lower.starts_with(&format!("{h}/")) || lower.starts_with(&format!("{h}\\"))
    }) {
        return false;
    }
    if p.contains(SUBSTITUTED) || p.starts_with('$') || p.starts_with('%') {
        return true;
    }
    let unix_home = home.map(|h| h.trim_end_matches('/'));
    if p.starts_with('/') {
        let under = |root: &str| p == root || p.starts_with(&format!("{root}/"));
        return !(unix_home.is_some_and(|h| !h.is_empty() && under(h))
            || SCRATCH.iter().any(|s| under(s)));
    }
    if is_windows_absolute(p) {
        // C:\Users\<his name>\… is his.
        let name = unix_home
            .and_then(|h| h.rsplit(['/', '\\']).next())
            .map(str::to_lowercase);
        let users = lower.replace('/', "\\");
        return !name.is_some_and(|n| {
            users
                .get(1..)
                .is_some_and(|rest| rest.starts_with(&format!(":\\users\\{n}")))
        });
    }
    cwd == Cwd::Elsewhere
}

fn is_windows_absolute(p: &str) -> bool {
    let b = p.as_bytes();
    p.starts_with("\\\\") || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// Whether `path` is a whole disk or partition (`/dev/sdb`, `\\.\PhysicalDrive1`).
pub(super) fn is_disk(path: &str) -> bool {
    let p = path.trim().to_lowercase();
    (p.starts_with("/dev/")
        && !SCRATCH.contains(&p.as_str())
        && p != "/dev/zero"
        && p != "/dev/random"
        && p != "/dev/urandom")
        || p.contains("physicaldrive")
}

/// `path` names a file, not a folder: no `/` at its end and a dot in its last
/// part (`b.txt`, `.bashrc`). A copy or move onto it may replace it.
pub(super) fn is_file_name(path: &str) -> bool {
    let p = path.trim();
    if p.ends_with(['/', '\\']) {
        return false;
    }
    let last = p.rsplit(['/', '\\']).next().unwrap_or(p);
    last.contains('.') && last != "." && last != ".." && last != "*.*"
}

/// Where `cd path` goes.
pub(super) fn cd(path: Option<&str>, home: Option<&str>, cwd: Cwd) -> Cwd {
    match path {
        None | Some("~") => Cwd::Home,
        Some("-") => Cwd::Elsewhere,
        Some(p) if outside(p, home, cwd) => Cwd::Elsewhere,
        Some(_) => cwd,
    }
}

/// A path as said: its last part ("Downloads" of `~/Downloads/`), "your home
/// folder" for the home folder, "this folder" for `.`, "all the files here"
/// for `*`; a name made from a substitution or variable is "a file".
pub(super) fn name(path: &str, home: Option<&str>) -> String {
    let p = path.trim().trim_end_matches(['/', '\\']);
    let lower = p.to_lowercase();
    if p.is_empty() {
        return "the top folder".into();
    }
    if HOME_SIGNS.contains(&lower.as_str()) || home.is_some_and(|h| h.trim_end_matches('/') == p) {
        return "your home folder".into();
    }
    if p == "." {
        return "this folder".into();
    }
    if lower == "/dev/null" || lower == "nul" || lower == "$null" {
        return "an empty file".into();
    }
    let last = p.rsplit(['/', '\\']).next().unwrap_or(p);
    if last == "*" || last == "*.*" {
        return "all the files here".into();
    }
    if last.contains(SUBSTITUTED) || last.contains('$') || last.contains('%') || last.is_empty() {
        return "a file".into();
    }
    if last.chars().count() > NAME_CHARS {
        return by_kind(last);
    }
    last.to_string()
}

/// "a", "a and b", "a, b and 3 more".
pub(super) fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// The folder `path` is in, as "into your Downloads folder" / "into your home
/// folder"; `None` for a bare name (the current folder is not known).
pub(super) fn into_folder(path: &str, home: Option<&str>) -> Option<String> {
    let p = path.trim();
    let (dir, _) = p.rsplit_once(['/', '\\'])?;
    let named = name(dir, home);
    Some(match named.as_str() {
        "your home folder" => "into your home folder".into(),
        "a file" | "the top folder" => return None,
        n => {
            let at_home = HOME_SIGNS.iter().any(|h| dir.to_lowercase().starts_with(h))
                || home.is_some_and(|h| dir.starts_with(h.trim_end_matches('/')));
            if at_home {
                format!("into your {n} folder")
            } else {
                format!("into the {n} folder")
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Option<&str> = Some("/home/ann");

    #[test]
    fn outside_his_folders() {
        for p in [
            "/etc/hosts",
            "/usr/local/bin",
            "../x",
            "~/../bob",
            "$DIR/x",
            "C:\\Windows",
            "/",
        ] {
            assert!(outside(p, HOME, Cwd::Home), "{p}");
        }
        for p in [
            "notes.txt",
            "~/x",
            "/home/ann/x",
            "/tmp/a",
            "$HOME/x",
            "C:\\Users\\Ann\\x",
            "*",
        ] {
            assert!(!outside(p, HOME, Cwd::Home), "{p}");
        }
        assert!(outside("notes.txt", HOME, Cwd::Elsewhere));
        assert!(
            outside("/home/annie/x", HOME, Cwd::Home),
            "a prefix is not a folder"
        );
    }

    #[test]
    fn names_as_said() {
        assert_eq!(name("~/Downloads/", HOME), "Downloads");
        assert_eq!(name("~", HOME), "your home folder");
        assert_eq!(name("/home/ann", HOME), "your home folder");
        assert_eq!(name("*", HOME), "all the files here");
        assert_eq!(
            listed(&["a".into(), "b".into(), "c".into(), "d".into()]),
            "a, b and 2 more"
        );
        assert_eq!(
            into_folder("~/Downloads/x.iso", HOME).as_deref(),
            Some("into your Downloads folder")
        );
        assert_eq!(into_folder("x.iso", HOME), None);
    }
}
