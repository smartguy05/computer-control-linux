//! Output written into files: how it is said ("write some text into
//! .bashrc") and the warnings it earns (outside his folders, his startup
//! files and SSH keys, a file replaced or added to).

use super::{Ctx, Warning, paths, programs};
use std::collections::BTreeSet;

/// The words for output written into files: "write some text into .bashrc"
/// (for `echo`) and "save the result in list.txt" (for anything else).
pub(super) struct Written {
    pub text: String,
    pub result: String,
}

pub(super) fn saved_in(writes: &[(String, bool)], ctx: &Ctx) -> Option<Written> {
    let real: Vec<&(String, bool)> = writes.iter().filter(|(t, _)| !is_nowhere(t)).collect();
    let (_, append) = real.first()?;
    let targets: Vec<&str> = real.iter().map(|(t, _)| t.as_str()).collect();
    let names = programs::names(&targets, ctx);
    Some(if *append {
        Written {
            text: format!("add some text to {names}"),
            result: format!("add the result to {names}"),
        }
    } else {
        Written {
            text: format!("write some text into {names}"),
            result: format!("save the result in {names}"),
        }
    })
}

/// Output thrown away (`/dev/null`, `NUL`, `$null`, a standard stream).
fn is_nowhere(target: &str) -> bool {
    let lower = target.to_lowercase();
    lower == "/dev/null" || lower == "nul" || lower == "$null" || lower.starts_with("/dev/std")
}

/// The warnings for output written to `target`.
pub(super) fn written(target: &str, append: bool, ctx: &Ctx, warnings: &mut BTreeSet<Warning>) {
    if paths::is_disk(target) {
        warnings.insert(Warning::ErasesDisk);
        return;
    }
    if is_nowhere(target) {
        return;
    }
    changed(target, ctx, warnings);
    warnings.insert(if append {
        Warning::AddsTo
    } else {
        Warning::Overwrites
    });
}

/// The warnings for changing `target`: outside his folders, or one of his
/// startup files or SSH keys ([`paths::special`]).
pub(super) fn changed(target: &str, ctx: &Ctx, warnings: &mut BTreeSet<Warning>) {
    if paths::outside(target, ctx.home, ctx.cwd) {
        warnings.insert(Warning::OutsideHome);
    }
    if let Some(w) = paths::special(target) {
        warnings.insert(w);
    }
}
