//! One simple command: its prefixes (`sudo`, `env`, `VAR=1`, `nohup`) taken
//! off, its program named, and what it does from the table: files and folders
//! here, software and downloads in `software.rs`, the rest in `system.rs`.

use super::paths;
use super::{Ctx, Found, Said, UNKNOWN, Warning};

/// Programs that only pass text on in a pipeline: not said there.
const FILTERS: &[&str] = &[
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "head",
    "tail",
    "sort",
    "uniq",
    "wc",
    "less",
    "more",
    "cat",
    "tr",
    "cut",
    "column",
    "awk",
    "sed",
    "jq",
    "findstr",
    "select-string",
    "out-host",
    "tee",
];

/// What `words` (one simple command) does.
pub(super) fn segment(words: &[String], ctx: &mut Ctx) -> Found {
    let mut admin = false;
    let mut i = 0;
    while let Some(w) = words.get(i) {
        let name = program_name(w);
        match name.as_str() {
            "sudo" | "doas" | "pkexec" | "run0" | "gsudo" => {
                admin = true;
                i += 1;
                while let Some(o) = words.get(i).filter(|o| o.starts_with('-')) {
                    // Options that take a value: `-u root`.
                    let takes = matches!(
                        o.as_str(),
                        "-u" | "-g" | "-p" | "-C" | "-D" | "-r" | "-t" | "-U" | "-h"
                    );
                    i += 1 + usize::from(takes);
                }
            }
            "env" => {
                i += 1;
                while words
                    .get(i)
                    .is_some_and(|o| o.starts_with('-') || is_assignment(o))
                {
                    i += 1;
                }
            }
            "nohup" | "time" | "command" | "builtin" | "exec" | "stdbuf" | "nice" | "ionice"
            | "timeout" => {
                i += 1;
                while words.get(i).is_some_and(|o| o.starts_with('-')) {
                    i += 1;
                }
                // `nice -n 5`, `timeout 10`: a number before the program.
                if matches!(name.as_str(), "nice" | "timeout")
                    && words.get(i).is_some_and(|n| {
                        n.chars()
                            .all(|c| c.is_ascii_digit() || c == 's' || c == '.')
                    })
                {
                    i += 1;
                }
            }
            _ if is_assignment(w) => i += 1,
            _ => break,
        }
    }
    let mut found = match words.get(i) {
        None if admin => Found::known("become the administrator"),
        None => Found {
            known: true,
            ..Found::default()
        },
        Some(raw) => program(raw, &words[i + 1..], ctx),
    };
    if admin {
        found.warnings.insert(Warning::Admin);
    }
    found
}

/// `VAR=value`.
fn is_assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(k, _)| {
        !k.is_empty()
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !k.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// The program's name as the table knows it: the last part of its path, lower
/// case, without `.exe`.
pub(super) fn program_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).to_lowercase();
    base.strip_suffix(".exe")
        .map(str::to_string)
        .unwrap_or(base)
}

/// The arguments that are not options. `switches`: a Windows program, whose
/// `/s` is an option, not a path.
pub(super) fn operands(args: &[String], switches: bool) -> Vec<&str> {
    args.iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with('-') || *a == "-")
        .filter(|a| !(switches && a.starts_with('/') && a.len() <= 3))
        .collect()
}

pub(super) fn has_flag(args: &[String], short: char, long: &str) -> bool {
    args.iter().any(|a| {
        a == long
            || (a.starts_with('-') && !a.starts_with("--") && a[1..].contains(short))
            || (a.starts_with('/')
                && a.len() == 2
                && a[1..].eq_ignore_ascii_case(&short.to_string()))
    })
}

fn program(raw: &str, args: &[String], ctx: &mut Ctx) -> Found {
    let name = program_name(raw);
    if ctx.piped_in && FILTERS.contains(&name.as_str()) && name != "tee" {
        return Found {
            known: true,
            ..Found::default()
        };
    }
    if let Some(f) = super::files::found(&name, args, ctx)
        .or_else(|| super::software::found(&name, args, ctx))
        .or_else(|| super::system::found(&name, args, ctx))
    {
        return f;
    }
    // A program by its path (`./install.sh`, `~/bin/tool`).
    if looks_like_a_path(raw) {
        let n = paths::name(raw, ctx.home);
        let mut f = Found::known(format!("run the program {n}")).warn(Warning::RunsProgram);
        f.runs = true;
        return f;
    }
    Found {
        said: Some(Said::same(UNKNOWN)),
        ..Found::default()
    }
}

/// `./install.sh`, `/opt/x/run`, `~/bin/tool`, `C:\\Tools\\x.exe`: a program
/// started by its path (not "12/28" typed into a form).
fn looks_like_a_path(raw: &str) -> bool {
    let b = raw.as_bytes();
    ["./", "../", "/", "~/", ".\\", "..\\", "\\"]
        .iter()
        .any(|p| raw.starts_with(p))
        || (b.len() > 2
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'\\' | b'/'))
}

/// The names of `paths` as said ("old and older").
pub(super) fn names(paths: &[&str], ctx: &Ctx) -> String {
    let names: Vec<String> = paths.iter().map(|p| paths::name(p, ctx.home)).collect();
    paths::listed(&names)
}

/// Each of `targets` that is outside his folders warns so.
pub(super) fn check_outside(targets: &[&str], ctx: &Ctx, f: &mut Found) {
    if targets.iter().any(|t| paths::outside(t, ctx.home, ctx.cwd)) {
        f.warnings.insert(Warning::OutsideHome);
    }
}
