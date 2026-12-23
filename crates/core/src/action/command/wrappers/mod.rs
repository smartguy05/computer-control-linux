//! Programs that start another program (`sudo`, `env`, `timeout`, `nice`,
//! `busybox`, `ssh`, `watch` …), each with its options that take a value and
//! the words that come before the program, so the program is found as the
//! shell finds it: `timeout -s KILL 10 rm …` runs `rm`, not `kill`. An option
//! a wrapper's table does not know leaves the program uncertain
//! ([`Strip::uncertain`]): every later word is then looked at as one.

mod specs;

use super::programs::{is_assignment, program_name};
use specs::{SPECS, Spec};

/// The program a simple command runs, once its wrappers are taken off.
#[derive(Debug, Default)]
pub(super) struct Strip {
    /// The program and its arguments (empty: none, as in `sudo -i`).
    pub words: Vec<String>,
    /// Run as the administrator (`sudo`, `doas`, `pkexec`, `run0`).
    pub admin: bool,
    /// A wrapper had an option its table does not know: which word is the
    /// program is not certain.
    pub uncertain: bool,
    /// A command line it runs instead of [`words`](Self::words) (`ssh host
    /// "…"`, `watch …`, `script -c "…"`, `flock -c "…"`), and what is said for
    /// it (`None`: what the line says).
    pub line: Option<(String, Option<&'static str>)>,
    /// Said when it runs nothing (`ssh host`, `script`).
    pub alone: Option<&'static str>,
}

/// One option: the words it takes, its names (`-x`, `--exec`) and its value.
struct Opt {
    used: usize,
    names: Vec<String>,
    value: Option<String>,
}

fn spec_of(name: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.names.contains(&name))
}

/// The option of `spec` at `words[i]`; `None` when its table does not know it.
fn option(spec: &Spec, words: &[String], i: usize) -> Option<Opt> {
    let w = &words[i];
    let next = || words.get(i + 1).cloned();
    if let Some(long) = w.strip_prefix("--") {
        let (name, value) = match long.split_once('=') {
            Some((n, v)) => (format!("--{n}"), Some(v.to_string())),
            None => (w.clone(), None),
        };
        let valued = spec.long_valued.contains(&name.as_str());
        if !valued && !spec.long_flags.contains(&name.as_str()) && !spec.any_long {
            return None;
        }
        let (used, value) = match value {
            None if valued => (2, next()),
            v => (1, v),
        };
        return Some(Opt {
            used,
            names: vec![name],
            value,
        });
    }
    let cluster = w.strip_prefix('-')?;
    if spec.numbers && cluster.chars().all(|c| c.is_ascii_digit()) {
        return Some(Opt {
            used: 1,
            names: vec![],
            value: None,
        });
    }
    let mut names = Vec::new();
    for (at, c) in cluster.char_indices() {
        names.push(format!("-{c}"));
        if spec.valued.contains(c) {
            let rest = &cluster[at + c.len_utf8()..];
            return Some(if rest.is_empty() {
                Opt {
                    used: 2,
                    names,
                    value: next(),
                }
            } else {
                Opt {
                    used: 1,
                    names,
                    value: Some(rest.to_string()),
                }
            });
        }
        if !spec.flags.contains(c) {
            return None;
        }
    }
    Some(Opt {
        used: 1,
        names,
        value: None,
    })
}

/// Take every wrapper and `VAR=value` off `words` (see the module's notes).
pub(super) fn strip(words: &[String]) -> Strip {
    let mut out = Strip::default();
    let mut words: Vec<String> = words.to_vec();
    let mut i = 0;
    // `env -S` puts words back: never round for ever.
    for _ in 0..32 {
        let Some(w) = words.get(i) else { break };
        if is_assignment(w) {
            i += 1;
            continue;
        }
        let name = program_name(w);
        let Some(spec) = spec_of(&name) else { break };
        out.admin |= spec.admin;
        i += 1;
        let mut opts: Vec<(String, Option<String>)> = Vec::new();
        while let Some(o) = words.get(i) {
            if o == "--" {
                i += 1;
                break;
            }
            // `env -` is `env -i`.
            if name == "env" && o == "-" {
                i += 1;
                continue;
            }
            if !o.starts_with('-') || o.len() < 2 {
                break;
            }
            match option(spec, &words, i) {
                Some(opt) => {
                    i += opt.used;
                    let last = opt.names.len().saturating_sub(1);
                    for (k, n) in opt.names.into_iter().enumerate() {
                        opts.push((n, if k == last { opt.value.clone() } else { None }));
                    }
                }
                None => {
                    out.uncertain = true;
                    i += 1;
                }
            }
        }
        let value = |names: &[&str]| {
            opts.iter()
                .find(|(n, _)| names.contains(&n.as_str()))
                .map(|(_, v)| v.clone().unwrap_or_default())
        };
        match name.as_str() {
            "env" => {
                if let Some(s) = value(&["-S", "--split-string"]) {
                    let mut spliced: Vec<String> = super::split::split(&s)
                        .segments
                        .into_iter()
                        .flat_map(|seg| seg.words)
                        .collect();
                    spliced.extend(words.drain(i..));
                    words = spliced;
                    i = 0;
                    continue;
                }
            }
            // The words after the host are one line the other computer runs.
            "ssh" => {
                let at = i + 1;
                if at < words.len() {
                    out.line = Some((
                        words[at..].join(" "),
                        Some("run a command on another computer"),
                    ));
                } else {
                    out.alone = Some("connect to another computer");
                }
                return out;
            }
            // Without `-x`, its words are one line run by `sh -c`.
            "watch" if value(&["-x", "--exec"]).is_none() => {
                if i < words.len() {
                    out.line = Some((words[i..].join(" "), None));
                }
                return out;
            }
            "script" | "flock" => {
                if let Some(line) = value(&["-c", "--command"]) {
                    out.line = Some((line, None));
                    return out;
                }
                if name == "script" {
                    out.alone = Some("record what the terminal shows");
                    return out;
                }
            }
            _ => {}
        }
        i = (i + spec.operands).min(words.len());
    }
    out.words = words.get(i..).map(<[String]>::to_vec).unwrap_or_default();
    out
}
