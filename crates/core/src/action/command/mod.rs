//! A terminal command in plain words, for someone who does not know the
//! command line (SPEC §4.1): what it does in one short sentence ("download a
//! file from fedoraproject.org"), never its flags or paths, and the fixed
//! warnings ([`Warning`]) that the WHOLE command earns, whatever any wording
//! says: every part of a chain, a pipeline or a substitution, `sudo`, what
//! output is written to, and parts too many to be said.
//!
//! Pure and deterministic: a table of the common programs ([`programs`]). A
//! command it does not know is never described from anyone's words (not the
//! model's, not a page's): it is "a command I cannot describe simply", with
//! its warnings. [`danger_of`] raises a step's risk through the existing
//! [`Danger`] types, so a dangerous command needs the stronger spoken yes.

mod download;
mod files;
mod paths;
mod programs;
mod software;
mod split;
mod system;
#[cfg(test)]
mod tests;

use crate::action::risk::Danger;
use paths::Cwd;
use std::collections::BTreeSet;

/// Said for a command, or a part of one, that is not in the table.
pub const UNKNOWN: &str = "run a command I cannot describe simply";

/// How many parts the sentence names before "and N more steps".
const SAID_PARTS: usize = 2;
/// How many parts "what is it" names.
const DETAIL_PARTS: usize = 4;
/// How deep `sh -c "…"` inside `sudo sh -c "…"` is followed.
const MAX_DEPTH: u8 = 4;

/// A fixed warning, said whenever the command earns it. In the order said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Warning {
    /// `dd` onto a disk, `mkfs`, `fdisk`, `format`, a write to `/dev/sdX`.
    ErasesDisk,
    /// `rm`, `del`, `shred`, `find -delete`, `git clean`, `rsync --delete`.
    Deletes,
    /// Something downloaded and run in the same command (`curl … | sh`).
    RunsDownload,
    /// `sudo`, `doas`, `pkexec`, `su`, `runas`.
    Admin,
    /// A package manager installs, removes or updates software.
    Software,
    /// A script or a program file is started (`./x`, `bash x.sh`, `eval`).
    RunsProgram,
    /// A change to a file or folder outside his own folders.
    OutsideHome,
    /// `chmod`, `chown`, `icacls`.
    Permissions,
    /// Output written over a file (`> file`, `tee file`).
    Overwrites,
    /// `shutdown`, `reboot`, `poweroff`.
    Restarts,
    /// `kill`, `pkill`, `taskkill`.
    StopsPrograms,
}

impl Warning {
    /// The sentence said and shown for it.
    pub fn sentence(self) -> &'static str {
        match self {
            Self::ErasesDisk => "It can erase a whole disk.",
            Self::Deletes => "It deletes files.",
            Self::RunsDownload => "It runs a program it has just downloaded.",
            Self::Admin => "It needs administrator rights.",
            Self::Software => "It installs or removes software.",
            Self::RunsProgram => "It starts a program.",
            Self::OutsideHome => "It changes files outside your own folders.",
            Self::Permissions => "It changes who may use files.",
            Self::Overwrites => "It replaces what is in a file.",
            Self::Restarts => "It turns off or restarts the computer.",
            Self::StopsPrograms => "It closes running programs.",
        }
    }

    /// The risk it raises a step to; `None`: said, but the step stays Normal.
    pub fn danger(self) -> Option<Danger> {
        match self {
            Self::ErasesDisk | Self::Deletes => Some(Danger::Deletion),
            Self::RunsDownload | Self::Software | Self::RunsProgram => Some(Danger::Software),
            Self::Admin
            | Self::OutsideHome
            | Self::Permissions
            | Self::Restarts
            | Self::StopsPrograms => Some(Danger::Command),
            Self::Overwrites => None,
        }
    }
}

/// A command in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plain {
    /// What it does, lower case, no full stop, at most about fifteen words:
    /// "download a file from fedoraproject.org", "go to the Downloads folder,
    /// then list the files here, and 3 more steps", or [`UNKNOWN`].
    pub sentence: String,
    /// A little more, for "what is it": what, where from, where to. "It will
    /// download fedora.iso from fedoraproject.org into your Downloads folder."
    pub detail: String,
    /// Every warning the whole command earns, in the order said.
    pub warnings: Vec<Warning>,
    /// Every part of it was in the table.
    pub known: bool,
}

/// `command` in plain words (relative to the user's own home folder).
pub fn describe(command: &str) -> Plain {
    let home = crate::home::home_dir().map(|h| h.to_string_lossy().into_owned());
    describe_in(command, home.as_deref())
}

/// The highest risk `command`'s warnings raise a step to (the order of
/// [`Warning`]: a deletion before software before other changes).
pub fn danger_of(command: &str) -> Option<Danger> {
    describe(command).warnings.iter().find_map(|w| w.danger())
}

/// What one part says: its words, and a little more for "what is it".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Said {
    pub short: String,
    pub detail: String,
}

impl Said {
    pub fn same(words: impl Into<String>) -> Self {
        let short = words.into();
        Self {
            detail: short.clone(),
            short,
        }
    }
}

/// What one simple command does.
#[derive(Debug, Default)]
pub(super) struct Found {
    /// `None`: nothing worth saying (a filter in a pipeline, `true`), or say
    /// what `nested` says.
    pub said: Option<Said>,
    pub known: bool,
    pub warnings: BTreeSet<Warning>,
    pub downloads: bool,
    pub runs: bool,
    /// Command lines it runs (`sh -c "…"`, `su -c "…"`).
    pub lines: Vec<String>,
    /// Commands it runs, as words (`xargs rm`, `find -exec rm {} ;`).
    pub runs_words: Vec<Vec<String>>,
}

impl Found {
    pub fn known(words: impl Into<String>) -> Self {
        Self {
            said: Some(Said::same(words)),
            known: true,
            ..Self::default()
        }
    }

    pub fn warn(mut self, w: Warning) -> Self {
        self.warnings.insert(w);
        self
    }
}

/// What the parts said so far add up to.
#[derive(Default)]
struct Sum {
    said: Vec<Said>,
    known: bool,
    warnings: BTreeSet<Warning>,
    downloads: bool,
    runs: bool,
}

/// The context one part is looked at in.
pub(super) struct Ctx<'a> {
    pub home: Option<&'a str>,
    pub cwd: Cwd,
    pub piped_in: bool,
}

pub(super) fn describe_in(command: &str, home: Option<&str>) -> Plain {
    let mut sum = Sum {
        known: true,
        ..Sum::default()
    };
    let mut cwd = Cwd::Home;
    line(command, home, &mut cwd, 0, true, &mut sum);
    if sum.downloads && sum.runs {
        sum.warnings.remove(&Warning::RunsProgram);
        sum.warnings.insert(Warning::RunsDownload);
    }
    if sum.said.is_empty() {
        sum.said.push(Said::same(UNKNOWN));
        sum.known = false;
    }
    let short: Vec<&str> = sum.said.iter().map(|s| s.short.as_str()).collect();
    let detail: Vec<&str> = sum.said.iter().map(|s| s.detail.as_str()).collect();
    Plain {
        sentence: joined(&short, SAID_PARTS),
        detail: format!("It will {}.", joined(&detail, DETAIL_PARTS)),
        warnings: sum.warnings.into_iter().collect(),
        known: sum.known,
    }
}

/// "a", "a, then b", "a, then b, and 3 more steps".
fn joined(parts: &[&str], said: usize) -> String {
    let mut out = parts
        .iter()
        .take(said)
        .copied()
        .collect::<Vec<_>>()
        .join(", then ");
    match parts.len().saturating_sub(said) {
        0 => {}
        1 => out.push_str(", and 1 more step"),
        n => out.push_str(&format!(", and {n} more steps")),
    }
    out
}

/// Look at every part of `text`; `say`: its parts are said (not a substitution's).
fn line(text: &str, home: Option<&str>, cwd: &mut Cwd, depth: u8, say: bool, sum: &mut Sum) {
    if depth > MAX_DEPTH {
        sum.known = false;
        sum.warnings.insert(Warning::RunsProgram);
        return;
    }
    let split = split::split(text);
    for seg in &split.segments {
        let mut ctx = Ctx {
            home,
            cwd: *cwd,
            piped_in: seg.piped_in,
        };
        for (target, append) in &seg.writes {
            written(target, *append, &ctx, &mut sum.warnings);
        }
        let found = programs::segment(&seg.words, &mut ctx);
        *cwd = ctx.cwd;
        add(found, home, cwd, depth, say, sum);
    }
    for sub in &split.subs {
        line(sub, home, cwd, depth + 1, false, sum);
    }
}

fn add(found: Found, home: Option<&str>, cwd: &mut Cwd, depth: u8, say: bool, sum: &mut Sum) {
    sum.known &= found.known;
    sum.warnings.extend(found.warnings);
    sum.downloads |= found.downloads;
    sum.runs |= found.runs;
    let says_nested = found.said.is_none();
    if let Some(s) = found.said.filter(|_| say) {
        sum.said.push(s);
    }
    for l in &found.lines {
        line(l, home, cwd, depth + 1, say && says_nested, sum);
    }
    for words in found.runs_words {
        let mut ctx = Ctx {
            home,
            cwd: *cwd,
            piped_in: false,
        };
        let inner = programs::segment(&words, &mut ctx);
        add(inner, home, cwd, depth + 1, say && says_nested, sum);
    }
}

/// The warnings for output written to `target`.
pub(super) fn written(target: &str, append: bool, ctx: &Ctx, warnings: &mut BTreeSet<Warning>) {
    if paths::is_disk(target) {
        warnings.insert(Warning::ErasesDisk);
        return;
    }
    let lower = target.to_lowercase();
    if lower == "/dev/null" || lower == "nul" || lower == "$null" || lower.starts_with("/dev/std") {
        return;
    }
    if paths::outside(target, ctx.home, ctx.cwd) {
        warnings.insert(Warning::OutsideHome);
    }
    if !append {
        warnings.insert(Warning::Overwrites);
    }
}
