//! Minimal `.desktop` file parser and app search.

use cc_core::traits::AppEntry;
use std::path::{Path, PathBuf};

/// The fields we need from a desktop entry.
#[derive(Debug, Clone, PartialEq)]
pub struct DesktopEntry {
    /// File id, e.g. `org.gnome.Calculator.desktop`.
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub generic_name: Option<String>,
    pub keywords: Vec<String>,
    pub exec: String,
}

/// Parse the `[Desktop Entry]` group. Returns `None` for hidden or non-application entries.
pub fn parse(path: &Path, text: &str) -> Option<DesktopEntry> {
    let mut in_main = false;
    let (mut name, mut generic, mut exec, mut keywords) = (None, None, None, Vec::new());
    let mut app = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "Name" => name = Some(v.trim().to_string()),
            "GenericName" => generic = Some(v.trim().to_string()),
            "Exec" => exec = Some(v.trim().to_string()),
            "Keywords" => {
                keywords = v
                    .split(';')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.trim().to_lowercase())
                    .collect()
            }
            "Type" => app = v.trim() == "Application",
            "NoDisplay" | "Hidden" if v.trim() == "true" => return None,
            _ => {}
        }
    }
    if !app {
        return None;
    }
    Some(DesktopEntry {
        id: path.file_name()?.to_string_lossy().into_owned(),
        path: path.to_path_buf(),
        name: name?,
        generic_name: generic,
        keywords,
        exec: exec?,
    })
}

/// XDG application directories, user first.
fn app_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    dirs.extend(data_home);
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(
        data_dirs
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    );
    // Flatpak and Snap apps.
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share"));
    dirs.push(PathBuf::from("/var/lib/snapd/desktop"));
    dirs.into_iter().map(|d| d.join("applications")).collect()
}

/// The `.desktop` file with this id (`firefox.desktop`), visible or not.
pub(crate) fn entry_file(id: &str) -> Option<PathBuf> {
    // An id is a file name, never a path.
    let name = Path::new(id).file_name().filter(|n| *n == id)?;
    app_dirs()
        .into_iter()
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// All visible installed applications (first id wins, like the desktop does).
pub fn installed() -> Vec<DesktopEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for dir in app_dirs() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            if !seen.insert(id) {
                continue;
            }
            if let Some(e) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| parse(&path, &t))
            {
                out.push(e);
            }
        }
    }
    out
}

/// Best match for a spoken app name, with the shared
/// [`cc_core::app_match::find_best`] rules (exact name, prefix, then keywords).
pub fn find_best<'a>(entries: &'a [DesktopEntry], query: &str) -> Option<&'a DesktopEntry> {
    let apps: Vec<AppEntry> = entries.iter().map(AppEntry::from).collect();
    let hit = cc_core::app_match::find_best(&apps, query)?;
    let i = apps.iter().position(|a| std::ptr::eq(a, hit))?;
    entries.get(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALC: &str = "[Desktop Entry]\nType=Application\nName=Calculator\nGenericName=Calculator\nKeywords=math;arithmetic;\nExec=gnome-calculator\n[Desktop Action x]\nName=Other\n";

    #[test]
    fn parses_and_finds() {
        let calc = parse(Path::new("/a/org.gnome.Calculator.desktop"), CALC).unwrap();
        assert_eq!(calc.name, "Calculator");
        assert_eq!(calc.keywords, ["math", "arithmetic"]);
        let ff = parse(Path::new("/a/firefox.desktop"), "[Desktop Entry]\nType=Application\nName=Firefox Web Browser\nGenericName=Web Browser\nExec=firefox %u\n").unwrap();
        let all = vec![calc, ff];
        assert_eq!(
            find_best(&all, "calculator").unwrap().id,
            "org.gnome.Calculator.desktop"
        );
        assert_eq!(find_best(&all, "firefox").unwrap().id, "firefox.desktop");
        assert_eq!(
            find_best(&all, "web browser").unwrap().id,
            "firefox.desktop"
        );
        assert_eq!(find_best(&all, "math").unwrap().name, "Calculator");
        assert!(find_best(&all, "gimp").is_none());
        assert!(
            parse(
                Path::new("/a/x.desktop"),
                "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n"
            )
            .is_none()
        );
    }
}
