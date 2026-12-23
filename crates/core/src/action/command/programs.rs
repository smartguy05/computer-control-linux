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

/// What `words` (one simple command) does: its wrappers taken off
/// ([`super::wrappers`]), then its program from the table. When which word is
/// the program is not certain, every later word is looked at as one too (its
/// warnings count) and the part is one it cannot describe.
pub(super) fn segment(words: &[String], ctx: &mut Ctx) -> Found {
    let st = super::wrappers::strip(words);
    let mut found = match (&st.line, st.words.first()) {
        (Some((line, said)), _) => Found {
            said: said.map(Said::same),
            known: true,
            lines: vec![line.clone()],
            ..Found::default()
        },
        (None, None) => match st.alone {
            Some(said) => Found::known(said),
            None if st.admin => Found::known("become the administrator"),
            None => Found {
                known: true,
                ..Found::default()
            },
        },
        (None, Some(raw)) => program(raw, &st.words[1..], ctx),
    };
    if st.uncertain {
        for at in 1..st.words.len() {
            let mut scratch = Ctx {
                home: ctx.home,
                cwd: ctx.cwd,
                piped_in: false,
            };
            let f = program(&st.words[at], &st.words[at + 1..], &mut scratch);
            found.warnings.extend(f.warnings);
            found.downloads |= f.downloads;
            found.runs |= f.runs;
            found.lines.extend(f.lines);
            found.runs_words.extend(f.runs_words);
        }
        found.said = Some(Said::same(UNKNOWN));
        found.known = false;
    }
    if st.admin {
        found.warnings.insert(Warning::Admin);
    }
    found
}

/// Programs in the table that are also everyday words ("find cheap flights",
/// "open the door"): a command only with an option, a path or an operator.
const EVERYDAY: &[&str] = &[
    "find", "open", "start", "time", "make", "kill", "type", "more", "less", "head", "tail",
    "sort", "copy", "move", "clear", "reset", "date", "file", "help", "man", "free", "ping",
    "read", "wait", "sleep", "exit", "install", "touch", "cat", "which", "where", "history",
    "format", "at", "rename", "trash", "fetch", "watch", "script", "true", "false", "port", "snap",
    "brew", "cargo", "gem", "erase", "tree", "top", "who", "id", "info", "list", "remove", "set",
    "env", "logout", "ip", "stat", "nice", "command", "exec", "builtin", "alias", "go", "say",
    "do", "yes", "no",
];

/// Whether one simple command's `words` look like a command (see
/// [`super::is_command_line`]); `operators`: the line holds `&&`, `|`, a
/// redirection or a substitution.
pub(super) fn looks_like_a_command(words: &[String], operators: bool) -> bool {
    let st = super::wrappers::strip(words);
    if st.admin || words.first().is_some_and(|w| is_assignment(w)) {
        return true;
    }
    if let Some((line, _)) = &st.line {
        return super::is_command_line(line);
    }
    let Some(first) = st.words.first() else {
        return false;
    };
    if first.starts_with('$') || looks_like_a_path(first) {
        return true;
    }
    let args = &st.words[1..];
    let option = args.iter().any(|a| is_option(a));
    let path = args.iter().any(|a| {
        a.starts_with("~/")
            || a.starts_with("./")
            || a.starts_with("../")
            || a.contains("://")
            || (a.starts_with('/') && a.len() > 1 && !a[1..].starts_with(char::is_numeric))
            || is_drive(a)
    });
    let name = program_name(first);
    let mut scratch = Ctx {
        home: None,
        cwd: super::paths::Cwd::Home,
        piped_in: false,
    };
    let f = program(first, args, &mut scratch);
    let known = f.known && f.said.as_ref().is_some_and(|s| s.short != UNKNOWN);
    let program_like = first
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'));
    if known {
        !EVERYDAY.contains(&name.as_str()) || option || path || operators
    } else {
        program_like && option
    }
}

/// `-x`, `--all`, `/s` is not one (a path or a date).
fn is_option(a: &str) -> bool {
    let body = a.trim_start_matches('-');
    a.starts_with('-')
        && a.len() - body.len() <= 2
        && body.starts_with(|c: char| c.is_ascii_alphabetic())
}

/// `D:`, `C:\Windows`.
fn is_drive(a: &str) -> bool {
    let b = a.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b.len() == 2 || matches!(b[2], b'\\' | b'/'))
}

/// `VAR=value`.
pub(super) fn is_assignment(w: &str) -> bool {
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

/// Each of `targets` that is outside his folders, or is one of his startup
/// files or SSH keys, warns so ([`super::writes::changed`]).
pub(super) fn check_outside(targets: &[&str], ctx: &Ctx, f: &mut Found) {
    for t in targets {
        super::writes::changed(t, ctx, &mut f.warnings);
    }
}
