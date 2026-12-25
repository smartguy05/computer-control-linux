//! Whether a typed command fetches, copies or unpacks files, and into which
//! folder: so the app can tell when it is done (`crate::transfer`). It only
//! ever decides which folder is looked at, never whether the command runs.

use super::programs::program_name;
use super::split::{SUBSTITUTED, split};
use super::wrappers;
use crate::transfer::Kind;

/// What `command` starts, and the folder (or file) it writes to as written.
/// `None` in it: a download whose folder the command does not say. The last
/// part that starts one counts.
pub fn transfer(command: &str) -> Option<(Kind, Option<String>)> {
    let mut cwd: Option<String> = None;
    // The folders `popd` goes back to.
    let mut left: Vec<Option<String>> = vec![];
    let mut found = None;
    for seg in split(command).segments {
        let words = wrappers::strip(&seg.words).words;
        let Some((raw, args)) = words.split_first() else {
            continue;
        };
        let name = program_name(raw);
        match name.as_str() {
            "cd" | "chdir" | "pushd" => {
                let to = match args {
                    // cmd's switch to change the drive too.
                    [switch, to, ..] if switch.eq_ignore_ascii_case("/d") => Some(to),
                    _ => args.first(),
                };
                let to = to.map(|to| within(cwd.as_deref(), to));
                let before = std::mem::replace(&mut cwd, to);
                if name == "pushd" {
                    left.push(before);
                }
                continue;
            }
            "popd" => {
                cwd = left.pop().flatten();
                continue;
            }
            _ => {}
        }
        let here = |to: &str| within(cwd.as_deref(), to);
        let to = |to: Option<String>| to.map(|t| here(&t));
        let part = match name.as_str() {
            "cp" | "mv" | "rsync" | "scp" => copied_to(args).map(|t| (Kind::Copy, Some(here(t)))),
            "unzip" => value(args, &["-d"]).map(|t| (Kind::Copy, Some(here(&t)))),
            "tar" => {
                let unpacks = args.first().is_some_and(|a| {
                    !a.starts_with("--") && a.trim_start_matches('-').contains('x')
                }) || args.iter().any(|a| a == "--extract");
                value(args, &["-C", "--directory"])
                    .filter(|_| unpacks)
                    .map(|t| (Kind::Copy, Some(here(&t))))
            }
            _ if super::fetches(&seg.words.join(" ")) => {
                let file = ["-O", "--output-document", "-o", "--output"];
                let named = match name.as_str() {
                    "wget" => value(args, &["-P", "--directory-prefix"])
                        .or_else(|| value(args, &file[..2])),
                    "curl" => value(args, &["--output-dir"]).or_else(|| value(args, &file[2..])),
                    _ => None,
                };
                Some((Kind::Download, to(named).or_else(|| cwd.clone())))
            }
            _ => None,
        };
        found = part.or(found);
    }
    found.filter(|(_, to)| !to.as_ref().is_some_and(|t| t.contains(SUBSTITUTED)))
}

/// `to` as seen from the folder `cwd`; from an unknown one, his home folder,
/// where a terminal begins.
fn within(cwd: Option<&str>, to: &str) -> String {
    if to.starts_with(['/', '~']) || to.starts_with(r"\\") || is_on_a_drive(to) {
        return to.to_string();
    }
    let cwd = cwd.unwrap_or("~").trim_end_matches(['/', '\\']);
    format!("{cwd}/{to}")
}

/// `C:\…` or `C:/…`, a whole path of Windows.
fn is_on_a_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\')
}

/// Where `cp a b to` puts them, when that is on this computer.
fn copied_to(args: &[String]) -> Option<&str> {
    let ops: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with('-'))
        .collect();
    let (to, from) = ops.split_last()?;
    let remote = !is_on_a_drive(to)
        && to
            .split_once(':')
            .is_some_and(|(host, _)| !host.contains('/'));
    (!from.is_empty() && !remote).then_some(to)
}

/// The value of one of `flags`: the word after it, or after its `=`.
fn value(args: &[String], flags: &[&str]) -> Option<String> {
    let at = args.iter().position(|a| flags.contains(&a.as_str()));
    let joined = args.iter().find_map(|a| {
        let (flag, value) = a.split_once('=')?;
        flags.contains(&flag).then(|| value.to_string())
    });
    at.and_then(|at| args.get(at + 1).cloned()).or(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_where_the_command_writes() {
        let copy = |to: &str| Some((Kind::Copy, Some(to.to_string())));
        let get = |to: Option<&str>| Some((Kind::Download, to.map(str::to_string)));
        for (command, want) in [
            (
                "cd ~/Videos && wget https://a.org/x.iso",
                get(Some("~/Videos")),
            ),
            ("wget -P ~/iso https://a.org/x.iso", get(Some("~/iso"))),
            (
                "wget --directory-prefix=/mnt/a https://a.org/x",
                get(Some("/mnt/a")),
            ),
            (
                "curl -o ~/iso/x.iso https://a.org/x.iso",
                get(Some("~/iso/x.iso")),
            ),
            ("curl -LO https://a.org/x.iso", get(None)),
            ("cp a.txt Backup", copy("~/Backup")),
            (
                "cd /media/ann/STICK; cp ~/a.txt .",
                copy("/media/ann/STICK/."),
            ),
            ("nice cp -r ~/a ~/b", copy("~/b")),
            ("tar xzf a.tgz -C /mnt/a", copy("/mnt/a")),
            ("tar czf a.tgz -C /mnt/a .", None),
            ("cp a \"$(mktemp)\"", None),
            ("rsync -a ~/a host:b", None),
            ("ls", None),
        ] {
            assert_eq!(transfer(command), want, "{command}");
        }
    }

    /// Windows' own paths are whole paths too: `curl` and `cp` are there as
    /// well (PowerShell, Git Bash).
    #[test]
    fn a_windows_path_is_where_it_says() {
        let copy = |to: &str| Some((Kind::Copy, Some(to.to_string())));
        let get = |to: &str| Some((Kind::Download, Some(to.to_string())));
        for (command, want) in [
            (
                r"curl -o C:\iso\x.iso https://a.org/x.iso",
                get(r"C:\iso\x.iso"),
            ),
            (
                "curl -o D:/iso/x.iso https://a.org/x.iso",
                get("D:/iso/x.iso"),
            ),
            (r"cd D:\iso && wget https://a.org/x.iso", get(r"D:\iso")),
            (r"cp a.txt E:\Backup", copy(r"E:\Backup")),
            // Another computer's folder: named as it is, so that it is seen
            // for one and not taken for a folder in his home.
            (r"cp a.txt \\nas\films", copy(r"\\nas\films")),
            // In quotes, as Windows needs them for a space.
            (
                r#"curl -L -o "D:\iso\x.iso" https://a.org/x.iso"#,
                get(r"D:\iso\x.iso"),
            ),
            (
                r#"cd "C:\Users\Ann Smith\Videos" && curl -LO https://a.org/x.iso"#,
                get(r"C:\Users\Ann Smith\Videos"),
            ),
            (r#"cp a.txt "E:\Backup""#, copy(r"E:\Backup")),
            (r#"cp a.txt "\\nas\my films""#, copy(r"\\nas\my films")),
            // cmd's way to change the drive too.
            (
                r"cd /d D:\iso && curl -LO https://a.org/x.iso",
                get(r"D:\iso"),
            ),
            (
                r#"chdir /D "D:\my iso" && curl -LO https://a.org/x.iso"#,
                get(r"D:\my iso"),
            ),
            (r"pushd D:\iso && wget https://a.org/x.iso", get(r"D:\iso")),
            (
                r"cd E:\a && pushd D:\iso && popd && wget https://a.org/x.iso",
                get(r"E:\a"),
            ),
            // A folder of that name (Git Bash's drive D).
            ("cd /d && wget https://a.org/x.iso", get("/d")),
            // Still another computer, not a drive.
            ("scp a.txt nas:films", None),
        ] {
            assert_eq!(transfer(command), want, "{command}");
        }
    }
}
