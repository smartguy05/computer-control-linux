//! Shells and script interpreters: a script, a real shell's inline line
//! (looked at as a command of its own), an interpreter's own code ("a small
//! program", never read as a command line), or what a pipeline gives it.

use super::paths;
use super::programs::operands;
use super::software::{MANAGERS, manager};
use super::split::SUBSTITUTED;
use super::{Ctx, Found, Warning};

/// Real shells: the line after `-c` is a command line, looked at as one.
const REAL_SHELLS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "fish",
    "ksh",
    "mksh",
    "tcsh",
    "csh",
    "pwsh",
    "powershell",
    "cmd",
];

/// Script interpreters: their `-c`/`-e` code is a small program, never a
/// command line.
const INTERPRETERS: &[&str] = &[
    "python",
    "python3",
    "python2",
    "py",
    "perl",
    "ruby",
    "node",
    "nodejs",
    "deno",
    "php",
    "lua",
    "osascript",
    "rscript",
    "source",
    ".",
];

/// A shell or an interpreter.
pub(super) fn is_shell(name: &str) -> bool {
    REAL_SHELLS.contains(&name) || INTERPRETERS.contains(&name)
}

/// A shell or interpreter: a script, an inline command (a real shell's line
/// is looked at as a command of its own; an interpreter's code is "a small
/// program"), or what a pipeline gives it.
pub(super) fn shell(name: &str, args: &[String], ctx: &Ctx) -> Found {
    if INTERPRETERS.contains(&name) && runs_code(name, args) {
        let mut f = Found::known("run a small program").warn(Warning::RunsProgram);
        f.runs = true;
        return f;
    }
    let inline = REAL_SHELLS
        .contains(&name)
        .then(|| inline_at(name, args))
        .flatten();
    if let Some(at) = inline {
        // cmd and PowerShell run all the words after it as the line.
        let body = if matches!(name, "cmd" | "pwsh" | "powershell") {
            args.get(at + 1..).map(|r| r.join(" ")).unwrap_or_default()
        } else {
            args.get(at + 1).cloned().unwrap_or_default()
        };
        let encoded =
            matches!(name, "pwsh" | "powershell") && args[at].to_lowercase().starts_with("-e");
        if body.contains(SUBSTITUTED) || encoded {
            let mut f = Found::known("run the commands it is given").warn(Warning::RunsProgram);
            f.runs = true;
            return f;
        }
        return Found {
            known: true,
            lines: vec![body],
            ..Found::default()
        };
    }
    // `python -m pip install x` is pip.
    if let Some(at) = args.iter().position(|a| a == "-m")
        && let Some(module) = args.get(at + 1)
    {
        if MANAGERS.contains(&module.as_str()) {
            return manager(module, &args[at + 2..], ctx);
        }
        let mut f = Found::known(format!("run the program {}", paths::name(module, ctx.home)))
            .warn(Warning::RunsProgram);
        f.runs = true;
        return f;
    }
    let ops = operands(args, name == "cmd");
    let mut f = match ops.first() {
        Some(script) => Found::known(format!("run the script {}", paths::name(script, ctx.home))),
        None if ctx.piped_in => Found::known("run the commands it is given"),
        None => return Found::known("start a new command shell"),
    };
    f.runs = true;
    f.warn(Warning::RunsProgram)
}

/// Where a real shell's inline line is: `sh -c`, `bash -lc`, `cmd /c`,
/// `pwsh -Command` (or its encoded form).
fn inline_at(name: &str, args: &[String]) -> Option<usize> {
    args.iter().position(|a| {
        let lower = a.to_lowercase();
        match name {
            "cmd" => matches!(lower.as_str(), "/c" | "/k"),
            "pwsh" | "powershell" => matches!(
                lower.as_str(),
                "-c" | "-command" | "-e" | "-ec" | "-enc" | "-encodedcommand"
            ),
            _ => short_cluster_with(a, 'c'),
        }
    })
}

/// `-lc`, `-xc`: short options run together, one of them `letter`.
fn short_cluster_with(arg: &str, letter: char) -> bool {
    arg.strip_prefix('-').is_some_and(|c| {
        !c.is_empty()
            && !c.starts_with('-')
            && c.chars().all(|ch| ch.is_ascii_alphabetic())
            && c.contains(letter)
    })
}

/// An interpreter given its code on the command line: `python -c`, `perl -e`
/// (or `-pe`), `node -e`/`-p`/`--eval`, `php -r`, `deno eval`, `osascript -e`.
fn runs_code(name: &str, args: &[String]) -> bool {
    let letters: &[char] = match name {
        "python" | "python3" | "python2" | "py" => &['c'],
        "perl" | "ruby" => &['e', 'E'],
        "node" | "nodejs" => &['e', 'p'],
        "php" => &['r'],
        "deno" => return args.first().is_some_and(|a| a == "eval"),
        "lua" | "osascript" | "rscript" => &['e'],
        _ => return false,
    };
    args.iter().any(|a| {
        matches!(a.as_str(), "--eval" | "--print" | "--command")
            || letters.iter().any(|l| short_cluster_with(a, *l))
    })
}
