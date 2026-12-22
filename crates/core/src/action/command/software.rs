//! Downloads, package managers, scripts and code projects.

use super::paths;
use super::programs::operands;
use super::split::SUBSTITUTED;
use super::{Ctx, Found, Said, Warning};

/// Package managers, and their subcommands by what they do.
const MANAGERS: &[&str] = &[
    "apt",
    "apt-get",
    "aptitude",
    "dnf",
    "yum",
    "zypper",
    "snap",
    "flatpak",
    "pip",
    "pip3",
    "pipx",
    "npm",
    "pnpm",
    "yarn",
    "brew",
    "winget",
    "choco",
    "scoop",
    "gem",
    "conda",
    "apk",
    "pkg",
    "port",
    "cargo",
    "pacman",
    "yay",
    "paru",
    "install-package",
    "uninstall-package",
];
const INSTALL: &[&str] = &["install", "add", "in", "i", "reinstall", "install-package"];
const REMOVE: &[&str] = &[
    "remove",
    "uninstall",
    "purge",
    "erase",
    "autoremove",
    "rm",
    "un",
    "uninstall-package",
];
const UPDATE: &[&str] = &[
    "update",
    "upgrade",
    "full-upgrade",
    "dist-upgrade",
    "refresh",
    "up",
];
const LOOKUP: &[&str] = &[
    "search",
    "find",
    "list",
    "show",
    "info",
    "policy",
    "outdated",
    "query",
    "view",
    "freeze",
    "help",
    "--version",
    "-v",
];
/// Where a package comes from, not its name (`flatpak install flathub x`).
const REMOTES: &[&str] = &["flathub", "fedora", "flathub-beta"];

const SHELLS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "fish",
    "ksh",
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
    "pwsh",
    "powershell",
    "cmd",
    "osascript",
    "rscript",
    "source",
    ".",
];

pub(super) fn found(name: &str, args: &[String], ctx: &mut Ctx) -> Option<Found> {
    Some(match name {
        "wget" | "curl" | "aria2c" | "axel" | "invoke-webrequest" | "iwr" | "invoke-restmethod"
        | "irm" | "start-bitstransfer" | "fetch" => super::download::found(args, ctx),
        "dpkg" | "rpm" | "msiexec" | "add-appxpackage" if is_package_install(name, args) => {
            let ops = operands(args, name == "msiexec");
            let mut f = Found::known(format!(
                "install the package {}",
                ops.first()
                    .map_or("file".into(), |p| paths::name(p, ctx.home))
            ))
            .warn(Warning::Software);
            f.runs = true;
            f
        }
        n if MANAGERS.contains(&n) => manager(n, args, ctx),
        n if SHELLS.contains(&n) => shell(n, args, ctx),
        "eval" | "iex" | "invoke-expression" | "invoke-command" | "icm" => {
            let mut f = Found::known("run the commands it is given").warn(Warning::RunsProgram);
            f.runs = true;
            f.known = false;
            f
        }
        "make" | "cmake" | "ninja" | "meson" => {
            let install = args.iter().any(|a| a == "install");
            let mut f = Found::known(if install {
                "build and install a program"
            } else {
                "build a program"
            })
            .warn(Warning::RunsProgram);
            if install {
                f.warnings.insert(Warning::Software);
            }
            f.runs = true;
            f
        }
        "git" => git(args),
        "xdg-open" | "open" | "start" | "invoke-item" | "ii" | "explorer" | "gnome-open"
        | "kde-open" | "start-process" | "saps" => open(name, args, ctx),
        "gio" if args.first().is_some_and(|a| a == "open") => open(name, &args[1..], ctx),
        _ => return None,
    })
}

fn is_package_install(name: &str, args: &[String]) -> bool {
    match name {
        "dpkg" => args.iter().any(|a| a == "-i" || a == "--install"),
        "rpm" => args
            .iter()
            .any(|a| a.starts_with("-i") || a.starts_with("-U")),
        _ => true,
    }
}

/// `apt install vlc`, `pip install x`, `winget upgrade`.
fn manager(name: &str, args: &[String], ctx: &Ctx) -> Found {
    let ops = operands(args, false);
    let (sub, rest) = if name == "pacman" || name == "yay" || name == "paru" {
        let flag = args
            .iter()
            .find(|a| a.starts_with('-'))
            .map_or("", String::as_str);
        let sub = match flag {
            f if f.starts_with("-S") && (f.contains('s') || f.contains('i')) => "search",
            f if f.starts_with("-Sy") && f.contains('u') => "update",
            f if f.starts_with("-S") => "install",
            f if f.starts_with("-R") => "remove",
            f if f.starts_with("-Q") => "query",
            _ => "",
        };
        (sub.to_string(), ops.as_slice())
    } else if name.ends_with("-package") {
        (name.to_string(), ops.as_slice())
    } else {
        match ops.split_first() {
            Some((s, r)) => (s.to_lowercase(), r),
            None => (String::new(), &[][..]),
        }
    };
    let names: Vec<String> = rest
        .iter()
        .filter(|r| !REMOTES.contains(r))
        .map(|r| paths::name(r, ctx.home))
        .collect();
    let mut f = if INSTALL.contains(&sub.as_str()) {
        let mut f = Found::known(if names.is_empty() {
            "install software".to_string()
        } else {
            format!("install {}", paths::listed(&names))
        });
        // A package file (`apt install ./x.deb`) runs what is in it.
        f.runs = rest.iter().any(|r| r.contains(['/', '\\']));
        f
    } else if REMOVE.contains(&sub.as_str()) {
        Found::known(if names.is_empty() {
            "remove software".to_string()
        } else {
            format!("remove the program {}", paths::listed(&names))
        })
    } else if UPDATE.contains(&sub.as_str()) {
        Found::known("update the installed software")
    } else if sub == "run" {
        return Found::known(match names.first() {
            Some(n) => format!("start the app {n}"),
            None => "start an app".to_string(),
        });
    } else if LOOKUP.contains(&sub.as_str()) {
        return Found::known("look up software");
    } else if name == "cargo" && matches!(sub.as_str(), "build" | "run" | "test" | "check") {
        let mut f = Found::known("build a program").warn(Warning::RunsProgram);
        f.runs = true;
        return f;
    } else {
        // Something else a package manager does: still about software.
        Found {
            said: Some(Said::same(super::UNKNOWN)),
            ..Found::default()
        }
    };
    f.warnings.insert(Warning::Software);
    f
}

/// A shell or interpreter: a script, an inline command (looked at as a
/// command of its own), or what a pipeline gives it.
fn shell(name: &str, args: &[String], ctx: &Ctx) -> Found {
    let inline = args.iter().position(|a| {
        matches!(
            a.to_lowercase().as_str(),
            "-c" | "-command" | "/c" | "/k" | "-e" | "-encodedcommand" | "-enc"
        )
    });
    if let Some(at) = inline {
        let body = args.get(at + 1).cloned().unwrap_or_default();
        let encoded = args[at].to_lowercase().starts_with("-enc");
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

/// `git clone https://github.com/x/y`: copy a project from github.com.
fn git(args: &[String]) -> Found {
    let ops = operands(args, false);
    let sub = ops.first().copied().unwrap_or("");
    match sub {
        "clone" => match ops.get(1).and_then(|u| repo_site(u)) {
            Some(h) => Found::known(format!("copy a project from {h}")),
            None => Found::known("copy a code project"),
        },
        "pull" | "fetch" => Found::known("update a code project"),
        "push" => Found::known("send changes of a code project online"),
        "clean" => Found::known("delete files in a code project").warn(Warning::Deletes),
        "reset" | "checkout" | "restore" | "stash"
            if args
                .iter()
                .any(|a| a == "--hard" || a == "--" || sub == "restore") =>
        {
            Found::known("undo changes in a code project").warn(Warning::Overwrites)
        }
        "status" | "log" | "diff" | "show" | "branch" | "remote" => {
            Found::known("show the state of a code project")
        }
        _ => Found::known("work with a code project"),
    }
}

/// The site of a repository link: `https://github.com/x` or `git@github.com:x`.
fn repo_site(url: &str) -> Option<String> {
    match url.strip_prefix("git@") {
        Some(rest) => super::download::site(rest.split(':').next()?),
        None => super::download::site(url),
    }
}

/// Opening a file or a page with its usual app; a program file is started.
fn open(name: &str, args: &[String], ctx: &Ctx) -> Found {
    let ops = operands(args, name == "start");
    let Some(target) = ops.first() else {
        return Found::known("open a window");
    };
    let what = match super::download::site(target).filter(|_| target.contains("://")) {
        Some(h) => format!("a page on {h}"),
        None => paths::name(target, ctx.home),
    };
    let mut f = Found::known(format!("open {what}"));
    if crate::action::risk::names_a_program(target) || name == "start-process" || name == "saps" {
        f.warnings.insert(Warning::RunsProgram);
        f.runs = true;
    }
    // `Start-Process x -Verb RunAs`.
    if args.iter().any(|a| a.eq_ignore_ascii_case("runas")) {
        f.warnings.insert(Warning::Admin);
    }
    f
}
