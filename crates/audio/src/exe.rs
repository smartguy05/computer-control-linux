//! Names of the speech programs (`whisper-cli`, `piper`, `espeak-ng`) as the
//! platform needs them. On Windows a configured path like `C:\x\whisper-cli` must
//! become `C:\x\whisper-cli.exe` before it is checked with `Path::exists` or run;
//! elsewhere nothing changes. [`command`] is the one place the shared crates start a
//! program from (`tests/spawn_scope.rs`).

use std::path::{Path, PathBuf};

/// Extensions Windows can run directly, so a name ending in one is left alone.
const RUNNABLE: [&str; 4] = ["exe", "com", "cmd", "bat"];

/// The program to run for `bin` (a bare name or a configured path) on this platform.
pub fn program(bin: &str) -> PathBuf {
    program_for(bin, cfg!(windows))
}

/// [`program`] for a chosen platform (pure, so both rules are tested everywhere).
/// With `windows`, `.exe` is appended unless the name already ends in a runnable
/// extension (any case). Without it, `bin` is returned unchanged.
pub fn program_for(bin: &str, windows: bool) -> PathBuf {
    if !windows || bin.is_empty() || runnable(bin) {
        return PathBuf::from(bin);
    }
    PathBuf::from(format!("{bin}.exe"))
}

/// Windows' `CREATE_NO_WINDOW`: a console program runs without a console window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The process creation flags a helper program is started with on a chosen platform
/// (pure): [`CREATE_NO_WINDOW`] with `windows`, else 0, which means none are set.
pub fn creation_flags_for(windows: bool) -> u32 {
    if windows { CREATE_NO_WINDOW } else { 0 }
}

/// A command that runs [`program`]`(bin)` as a helper: its output is read by us, so on
/// Windows it gets no console window (ccwinw.exe has no console to share, so each run
/// would open one). Arguments, pipes and `kill_on_drop` are the caller's. Not for a
/// program the user is meant to see.
pub fn command(bin: &str) -> tokio::process::Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = tokio::process::Command::new(program(bin));
    #[cfg(windows)]
    cmd.creation_flags(creation_flags_for(true));
    cmd
}

/// True if the last part of `bin` (after `/` or `\\`) ends in a [`RUNNABLE`] extension.
fn runnable(bin: &str) -> bool {
    let name = bin.rsplit(['/', '\\']).next().unwrap_or(bin);
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && RUNNABLE.iter().any(|r| ext.eq_ignore_ascii_case(r))
    })
}

/// True if `bin` is a path (it has a directory part) rather than a bare name looked
/// up on `PATH`. A backslash or a drive (`C:`) only counts as one on Windows.
pub fn is_path_for(bin: &str, windows: bool) -> bool {
    if bin.contains('/') {
        return true;
    }
    if !windows {
        return false;
    }
    let b = bin.as_bytes();
    bin.contains('\\') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// Where `bin` is, or `None` if it cannot be found: a path is checked as given (with
/// [`program_for`] applied), a bare name is looked for in each of `dirs` in order.
/// `exists` decides whether a file is there (tests pass a fake).
pub fn locate_in(
    bin: &str,
    dirs: &[PathBuf],
    windows: bool,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if bin.trim().is_empty() {
        return None;
    }
    let program = program_for(bin, windows);
    if is_path_for(bin, windows) {
        return exists(&program).then_some(program);
    }
    dirs.iter().map(|d| d.join(&program)).find(|p| exists(p))
}

/// [`locate_in`] with this platform's rule, the real `PATH` and the real disk.
pub fn locate(bin: &str) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    locate_in(bin, &dirs, cfg!(windows), &|p: &Path| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_off_windows() {
        for bin in [
            "whisper-cli",
            "piper",
            "/usr/local/bin/whisper-cli",
            "~/bin/piper",
            "./build/bin/whisper-cli",
            "tool.exe",
        ] {
            assert_eq!(program_for(bin, false), PathBuf::from(bin), "{bin}");
        }
    }

    #[test]
    fn windows_appends_exe_to_names_and_paths() {
        assert_eq!(
            program_for("whisper-cli", true),
            PathBuf::from("whisper-cli.exe")
        );
        assert_eq!(program_for("piper", true), PathBuf::from("piper.exe"));
        assert_eq!(
            program_for(r"C:\x\whisper-cli", true),
            PathBuf::from(r"C:\x\whisper-cli.exe")
        );
        assert_eq!(
            program_for("C:/tools/piper/piper", true),
            PathBuf::from("C:/tools/piper/piper.exe")
        );
    }

    #[test]
    fn windows_keeps_runnable_extensions_in_any_case() {
        for bin in [
            "whisper-cli.exe",
            r"C:\x\whisper-cli.EXE",
            "piper.cmd",
            "piper.Bat",
            "tool.com",
        ] {
            assert_eq!(program_for(bin, true), PathBuf::from(bin), "{bin}");
        }
    }

    #[test]
    fn windows_appends_exe_after_a_dotted_name() {
        // `whisper-cli.v2` is not runnable as is; Windows needs the `.exe`.
        assert_eq!(
            program_for("whisper-cli.v2", true),
            PathBuf::from("whisper-cli.v2.exe")
        );
    }

    #[test]
    fn program_follows_this_platform() {
        assert_eq!(program("piper"), program_for("piper", cfg!(windows)));
    }

    #[test]
    fn a_helper_gets_no_console_window_on_windows() {
        // The documented value of CREATE_NO_WINDOW, and nothing else with it.
        assert_eq!(creation_flags_for(true), 0x0800_0000);
        assert_eq!(creation_flags_for(true), CREATE_NO_WINDOW);
    }

    #[test]
    fn no_creation_flags_off_windows() {
        assert_eq!(creation_flags_for(false), 0);
    }

    #[test]
    fn a_command_is_the_platform_s_program_and_nothing_more() {
        for bin in ["espeak-ng", "/opt/w/whisper-cli", "piper.exe"] {
            let cmd = command(bin);
            let cmd = cmd.as_std();
            assert_eq!(cmd.get_program(), program(bin).as_os_str(), "{bin}");
            assert_eq!(cmd.get_args().count(), 0, "{bin}");
            assert_eq!(cmd.get_envs().count(), 0, "{bin}");
            assert_eq!(cmd.get_current_dir(), None, "{bin}");
        }
    }

    #[test]
    fn tells_paths_from_bare_names() {
        assert!(!is_path_for("whisper-cli", false));
        assert!(!is_path_for("whisper-cli", true));
        assert!(is_path_for("/usr/bin/piper", false));
        assert!(is_path_for("./piper", false));
        assert!(is_path_for("C:/x/piper", true));
        assert!(is_path_for(r"C:\x\piper", true));
        assert!(is_path_for(r"bin\piper", true));
        assert!(is_path_for("C:piper", true));
        // A backslash is an ordinary file name character on Linux.
        assert!(!is_path_for(r"odd\name", false));
    }

    #[test]
    fn locates_a_bare_name_in_the_first_dir_that_has_it() {
        let dirs = [
            PathBuf::from("/a"),
            PathBuf::from("/b"),
            PathBuf::from("/c"),
        ];
        let have = |p: &Path| p == Path::new("/b/piper") || p == Path::new("/c/piper");
        assert_eq!(
            locate_in("piper", &dirs, false, &have),
            Some(PathBuf::from("/b/piper"))
        );
        assert_eq!(locate_in("whisper-cli", &dirs, false, &have), None);
        assert_eq!(locate_in("piper", &[], false, &have), None);
    }

    #[test]
    fn locates_the_exe_on_windows() {
        let dirs = [PathBuf::from("/tools")];
        let have = |p: &Path| p == Path::new("/tools/whisper-cli.exe");
        assert_eq!(
            locate_in("whisper-cli", &dirs, true, &have),
            Some(PathBuf::from("/tools/whisper-cli.exe"))
        );
        // Without the Windows rule the bare file is what is looked for.
        assert_eq!(locate_in("whisper-cli", &dirs, false, &have), None);
    }

    #[test]
    fn checks_a_configured_path_as_given_without_searching() {
        let dirs = [PathBuf::from("/a")];
        let have = |p: &Path| p == Path::new("/opt/w/whisper-cli") || p == Path::new("/a/w/piper");
        assert_eq!(
            locate_in("/opt/w/whisper-cli", &dirs, false, &have),
            Some(PathBuf::from("/opt/w/whisper-cli"))
        );
        assert_eq!(locate_in("/opt/w/missing", &dirs, false, &have), None);
        // A relative path is not joined onto PATH entries.
        assert_eq!(locate_in("w/piper", &dirs, false, &have), None);
        let win = |p: &Path| p == Path::new(r"C:\x\whisper-cli.exe");
        assert_eq!(
            locate_in(r"C:\x\whisper-cli", &dirs, true, &win),
            Some(PathBuf::from(r"C:\x\whisper-cli.exe"))
        );
    }
}
