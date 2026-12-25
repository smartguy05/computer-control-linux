//! The allow-list: each program that only looks, with the options it may be
//! given. An option, program or operand not listed here is not read-only.

use super::lex::{Command, Word};
use super::places::{is_web_page, ordinary};
use super::{Entry, Local};

/// A program that reads, lists or sums, and its harmless options.
struct Tool {
    names: &'static [&'static str],
    /// One-letter options without a value; they may be joined (`-lh`).
    short: &'static str,
    /// Options followed by a value.
    valued: &'static [&'static str],
    /// Long options, whole; one ending in `=` takes any value.
    long: &'static [&'static str],
    /// The fewest operands when nothing is piped in: with none it would wait
    /// for more typing, or is not meant as a command.
    min: usize,
    max: usize,
    /// Its name is an everyday word ("head to the shop"): every operand must
    /// look like a file.
    everyday: bool,
}

const ANY: usize = usize::MAX;

const TOOLS: &[Tool] = &[
    Tool {
        names: CHECKSUMS,
        short: "cbtwz",
        // shasum's and cksum's kind of sum; b2sum's length.
        valued: &["-a", "-l"],
        long: &[
            "--check",
            "--binary",
            "--text",
            "--tag",
            "--ignore-missing",
            "--quiet",
            "--status",
            "--strict",
            "--warn",
            "--zero",
            "--algorithm=",
            "--length=",
        ],
        min: 1,
        max: ANY,
        everyday: false,
    },
    Tool {
        names: &["ls"],
        short: "aAlhrtSR1dFisGgnopkcuXUvQmLHBbCxqNZ",
        valued: &[],
        long: &[
            "--all",
            "--almost-all",
            "--human-readable",
            "--si",
            "--reverse",
            "--recursive",
            "--size",
            "--directory",
            "--classify",
            "--full-time",
            "--group-directories-first",
            "--color",
            "--color=",
            "--sort=",
            "--time=",
            "--time-style=",
            "--format=",
        ],
        min: 0,
        max: ANY,
        everyday: false,
    },
    Tool {
        names: &["pwd"],
        short: "PL",
        valued: &[],
        long: &[],
        min: 0,
        max: 0,
        everyday: false,
    },
    Tool {
        names: &["cd"],
        short: "",
        valued: &[],
        long: &[],
        min: 0,
        max: 1,
        everyday: false,
    },
    Tool {
        names: &["cat"],
        short: "nbAETsv",
        valued: &[],
        long: &["--number"],
        min: 1,
        max: ANY,
        everyday: true,
    },
    Tool {
        names: &["head", "tail"],
        short: "qv",
        valued: &["-n", "-c"],
        long: &["--lines=", "--bytes="],
        min: 1,
        max: ANY,
        everyday: true,
    },
    Tool {
        names: &["wc"],
        short: "clwmL",
        valued: &[],
        long: &["--bytes", "--lines", "--words", "--chars"],
        min: 1,
        max: ANY,
        everyday: false,
    },
    Tool {
        names: &["file"],
        short: "bikL",
        valued: &[],
        long: &["--brief", "--mime", "--mime-type", "--dereference"],
        min: 1,
        max: ANY,
        everyday: true,
    },
    Tool {
        names: &["stat"],
        short: "Lft",
        valued: &["-c"],
        long: &["--format=", "--terse", "--dereference", "--file-system"],
        min: 1,
        max: ANY,
        everyday: true,
    },
    Tool {
        names: &["du"],
        short: "shcakmbx",
        valued: &["-d"],
        long: &[
            "--max-depth=",
            "--summarize",
            "--human-readable",
            "--total",
            "--apparent-size",
            "--all",
        ],
        min: 0,
        max: ANY,
        everyday: false,
    },
    Tool {
        names: &["df"],
        short: "hHTikal",
        valued: &[],
        long: &["--human-readable", "--total", "--local", "--print-type"],
        min: 0,
        max: ANY,
        everyday: false,
    },
    // Not `-r`: it reads hidden files too. Its first operand is the pattern.
    Tool {
        names: &["grep"],
        short: "incvwxFEohHlLq",
        valued: &["-m", "-A", "-B", "-C"],
        long: &[
            "--ignore-case",
            "--count",
            "--invert-match",
            "--line-number",
            "--color",
            "--color=",
        ],
        min: 2,
        max: ANY,
        everyday: false,
    },
];

/// Programs that check or make a sum.
const CHECKSUMS: &[&str] = &[
    "md5sum",
    "sha1sum",
    "sha224sum",
    "sha256sum",
    "sha384sum",
    "sha512sum",
    "b2sum",
    "cksum",
    "shasum",
];

/// Programs that open a folder's window (the first ones also a web page).
const OPENERS: &[&str] = &["xdg-open", "gio", "nautilus"];

/// What `find` may test and print, without a value and with one.
const FIND_FLAGS: &[&str] = &["-print", "-ls", "-empty", "-o", "-a", "-not"];
const FIND_VALUED: &[&str] = &[
    "-name",
    "-iname",
    "-path",
    "-ipath",
    "-maxdepth",
    "-mindepth",
    "-type",
    "-size",
    "-mtime",
    "-mmin",
    "-newer",
];

/// The program's name, only when it is written plainly.
fn name(command: &Command) -> Option<&str> {
    let first = command.words.first()?;
    (!first.quoted && !first.glob && !first.home).then_some(first.text.as_str())
}

/// It opens a window, which then has the keyboard.
pub(super) fn opens_a_window(command: &Command) -> bool {
    name(command).is_some_and(|n| OPENERS.contains(&n))
}

/// Whether `command` only looks; `next`: the command its output goes to.
pub(super) fn only_looks(command: &Command, next: Option<&Command>, local: Local<'_>) -> bool {
    let Some(name) = name(command) else {
        return false;
    };
    let args = &command.words[1..];
    match name {
        "find" => find(args, local),
        "xdg-open" => matches!(args, [w] if opens(w, true, local)),
        "nautilus" => matches!(args, [w] if opens(w, false, local)),
        "gio" => matches!(args, [open, w] if open.text == "open" && opens(w, true, local)),
        // Only to hand a published sum to the program that checks it.
        "echo" => {
            next.and_then(self::name)
                .is_some_and(|n| CHECKSUMS.contains(&n))
                && !args.is_empty()
                && args.iter().all(|w| !w.glob && !is_option(w))
        }
        _ => TOOLS
            .iter()
            .find(|t| t.names.contains(&name))
            .is_some_and(|t| t.allows(name, args, command.piped_in, local)),
    }
}

fn is_option(w: &Word) -> bool {
    w.text.len() > 1 && w.text.starts_with('-')
}

impl Tool {
    fn allows(&self, name: &str, args: &[Word], piped: bool, local: Local<'_>) -> bool {
        let mut operands: Vec<&Word> = Vec::new();
        let mut args = args.iter();
        while let Some(w) = args.next() {
            if !is_option(w) {
                operands.push(w);
            } else if self.valued.contains(&w.text.as_str()) {
                if args
                    .next()
                    .is_none_or(|v| v.glob || v.text.starts_with('-'))
                {
                    return false;
                }
            } else if w.glob || !self.allows_option(&w.text) {
                return false;
            }
        }
        // A file named like an option could become one.
        let may_turn_into_option = matches!(name, "file" | "grep");
        if may_turn_into_option && operands.iter().any(|w| w.leading_glob) {
            return false;
        }
        // A pattern may stand for a file that is not to be read out
        // (`pass*` for passwords.txt), so what prints files takes none.
        let prints = matches!(name, "cat" | "head" | "tail" | "grep");
        if prints && operands.iter().any(|w| w.glob) {
            return false;
        }
        let min = if piped {
            self.min.saturating_sub(1)
        } else {
            self.min
        };
        if operands.len() < min || operands.len() > self.max {
            return false;
        }
        let files = if name == "grep" {
            operands.get(1..)
        } else {
            Some(&operands[..])
        };
        files.unwrap_or_default().iter().all(|w| {
            (w.text == "-" && piped)
                || w.text != "-"
                    && (!self.everyday || looks_like_a_file(w))
                    && ordinary(&w.text, w.home, local).is_some()
        })
    }

    fn allows_option(&self, option: &str) -> bool {
        if option.starts_with("--") {
            return self
                .long
                .iter()
                .any(|l| *l == option || l.ends_with('=') && option.starts_with(l));
        }
        let letters = &option[1..];
        let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        // `-5` and `-n5`.
        let counts = self.valued.contains(&"-n") && number(letters.trim_start_matches('n'));
        counts || letters.chars().all(|c| self.short.contains(c))
    }
}

/// `~/x`, `/x`, `a/b`, `notes.txt`, `SHA256SUMS`: not a word of a sentence.
fn looks_like_a_file(w: &Word) -> bool {
    let t = w.text.as_str();
    let dotted = t.split('.').filter(|p| !p.is_empty()).count() > 1 && !t.ends_with('.');
    let sums = t.len() >= 4
        && t.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "-_".contains(c));
    w.home || t == "-" || t.contains('/') || dotted || sums
}

/// `find FOLDER… TESTS`: only tests and printing, never an action.
fn find(args: &[Word], local: Local<'_>) -> bool {
    if args.iter().any(|w| w.leading_glob) {
        return false;
    }
    let paths = args.iter().take_while(|w| !is_option(w)).count();
    let folder = |w: &Word| {
        (w.home || w.text.starts_with(['/', '.'])) && ordinary(&w.text, w.home, local).is_some()
    };
    if paths == 0 || !args[..paths].iter().all(folder) {
        return false;
    }
    let mut tests = args[paths..].iter();
    while let Some(w) = tests.next() {
        if FIND_VALUED.contains(&w.text.as_str()) {
            if tests.next().is_none_or(|v| v.text.starts_with('-')) {
                return false;
            }
        } else if !FIND_FLAGS.contains(&w.text.as_str()) {
            return false;
        }
    }
    true
}

/// What an opener is given is a folder that is there or (`web`) a web page.
/// Anything else could be a program, or a kind of link that starts one.
fn opens(w: &Word, web: bool, local: Local<'_>) -> bool {
    if web && !w.text.contains('*') && is_web_page(&w.text) {
        return true;
    }
    if w.glob {
        return false;
    }
    // The folder the terminal is in: always one.
    w.text == "."
        || ordinary(&w.text, w.home, local)
            .is_some_and(|p| p.has_root() && local.disk.entry(&p) == Entry::Folder)
}
