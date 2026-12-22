//! The views a window renders, worked out from the form's state, and the
//! user's input turned into a value.

use super::{
    ChoiceView, EntryView, Form, Input, KeyChange, KeyPending, KeyView, ProfileView, SectionView,
    shown,
};
use crate::settings::edit::Edit;
use crate::settings::{Entry, Kind, Level, Section, Source, Value, entries};

/// Said for a blank device: the system's own choice.
pub const SYSTEM_DEFAULT: &str = "System default";

pub(super) fn sections(f: &Form) -> Vec<SectionView> {
    let words: Vec<&str> = f.search.split_whitespace().collect();
    Section::ALL
        .into_iter()
        .filter_map(|s| {
            let shown: Vec<EntryView> = entries()
                .iter()
                .filter(|e| e.section() == s)
                .filter(|e| {
                    if words.is_empty() {
                        f.advanced || e.level == Level::Basic
                    } else {
                        matches(e, &words)
                    }
                })
                .map(|e| entry(f, e))
                .collect();
            (!shown.is_empty()).then_some(SectionView {
                section: s,
                title: s.title(),
                entries: shown,
            })
        })
        .collect()
}

/// Every word is in the label, the help or the section's title.
fn matches(e: &Entry, words: &[&str]) -> bool {
    let text = format!("{} {} {}", e.label, e.help, e.section().title()).to_lowercase();
    words.iter().all(|w| text.contains(w))
}

pub(super) fn entry(f: &Form, e: &'static Entry) -> EntryView {
    let current = f.now.get(e.key);
    let value = current
        .map(|c| c.value.clone())
        .unwrap_or(Value::Text(String::new()));
    let source = current.map(|c| c.source).unwrap_or(Source::Default);
    let (text, problem) = match f.typed.get(e.key) {
        Some((typed, why)) => (typed.clone(), Some(why.clone())),
        None => (shown(e, &value), current.and_then(|c| c.problem.clone())),
    };
    let mut description = e.help.to_string();
    if let Some(note) = e.safety {
        description.push(' ');
        description.push_str(note);
    }
    EntryView {
        entry: e,
        choices: choices(f, e, &value),
        dirty: dirty(f, e),
        value,
        text,
        source,
        problem,
        accessible_name: e.label.to_string(),
        description,
    }
}

/// The options of a choice or device list, the current one selected.
fn choices(f: &Form, e: &Entry, current: &Value) -> Vec<ChoiceView> {
    let option = |label: String, value: Value| ChoiceView {
        selected: value.same(current),
        label,
        value,
    };
    match e.kind {
        Kind::Choice(options) => options
            .iter()
            .map(|c| option(c.label.to_string(), c.value.value()))
            .collect(),
        Kind::Device(kind) => {
            let mut out = vec![option(SYSTEM_DEFAULT.into(), Value::Text(String::new()))];
            let names = f.devices.get(&kind).cloned().unwrap_or_default();
            for name in &names {
                out.push(option(name.clone(), Value::Text(name.clone())));
            }
            // The configured device, even when it is not connected now.
            if let Value::Text(set) = current
                && !set.is_empty()
                && !names.contains(set)
            {
                out.push(option(
                    format!("{set} (as written now)"),
                    Value::Text(set.clone()),
                ));
            }
            out
        }
        _ => Vec::new(),
    }
}

/// Changed and not saved: typed text that does not fit, a value other than
/// the file's, or "back to default" for a line the file has.
pub(super) fn dirty(f: &Form, e: &Entry) -> bool {
    if f.typed.contains_key(e.key) {
        return true;
    }
    let (Some(before), Some(after)) = (f.base.get(e.key), f.now.get(e.key)) else {
        return false;
    };
    if !before.value.same(&after.value) {
        return true;
    }
    let removed = f
        .pending
        .iter()
        .any(|(k, edit)| *k == e.key && matches!(edit, Edit::Remove { .. }));
    removed && before.source != after.source
}

/// The input as a value for `e` (`Err`: why it does not fit), with the text
/// a box keeps; `None` when the input is not for this kind of entry.
pub(super) fn value_of(
    f: &Form,
    e: &'static Entry,
    input: Input,
) -> Option<(Result<Value, String>, String)> {
    let bad = |text: &str| e.check(&Value::Text(text.into())).err().unwrap_or_default();
    Some(match (e.kind, input) {
        (Kind::Switch, Input::Switch(on)) => (Ok(Value::Bool(on)), String::new()),
        (Kind::Choice(_) | Kind::Device(_), Input::Choice(i)) => {
            let current = f.now.get(e.key)?.value.clone();
            let picked = choices(f, e, &current).into_iter().nth(i)?;
            let text = picked.value.text();
            (Ok(picked.value), text)
        }
        (Kind::List, Input::List(items)) => {
            let items = list(items.iter().map(String::as_str));
            let text = items.join("\n");
            (Ok(Value::List(items)), text)
        }
        (Kind::List, Input::Text(text)) => (Ok(Value::List(list(text.lines()))), text),
        (Kind::Whole { .. }, Input::Text(text)) => match text.trim().parse::<i64>() {
            Ok(n) => (Ok(Value::Whole(n)), text),
            Err(_) => (Err(bad(&text)), text),
        },
        (Kind::Decimal { .. }, Input::Text(text)) => {
            match text.trim().replace(',', ".").parse::<f64>() {
                Ok(n) if n.is_finite() => (Ok(Value::Decimal(n)), text),
                _ => (Err(bad(&text)), text),
            }
        }
        (Kind::Text | Kind::Chord | Kind::Path | Kind::Device(_), Input::Text(text)) => {
            (Ok(Value::Text(text.trim().to_string())), text)
        }
        // A typed choice: the option's word, or its label.
        (Kind::Choice(options), Input::Text(text)) => {
            let t = text.trim();
            let found = options.iter().find(|c| {
                c.label.eq_ignore_ascii_case(t) || c.value.value() == Value::Text(t.into())
            });
            match found {
                Some(c) => (Ok(c.value.value()), text),
                None => (Err(bad(t)), text),
            }
        }
        _ => return None,
    })
}

/// Items trimmed, blanks dropped.
fn list<'a>(items: impl Iterator<Item = &'a str>) -> Vec<String> {
    items
        .map(str::trim)
        .filter(|i| !i.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn profile(f: &Form) -> ProfileView {
    let supplies = entries()
        .iter()
        .filter_map(|e| {
            let c = f.now.get(e.key)?;
            (c.source == Source::Profile).then(|| (e, c.value.clone()))
        })
        .collect();
    ProfileView {
        profile: f.profile.unwrap_or(f.base.profile),
        dirty: f.profile_dirty(),
        help: PROFILE_HELP,
        supplies,
    }
}

/// What the eyes-free profile is, in plain words.
pub const PROFILE_HELP: &str = "For someone who listens instead of looks: the wake word, \
     questions asked out loud, each step said before it is done, the screen described, and \
     bigger, high-contrast cards. Anything you set here yourself still wins.";

pub(super) fn keys(f: &Form) -> Vec<KeyView> {
    crate::settings::KEYS
        .iter()
        .map(|k| {
            let stored = f.stored.iter().any(|(n, s)| *n == k.name && *s);
            let pending = f
                .keys
                .iter()
                .find(|(n, _)| *n == k.name)
                .map(|(_, c)| match c {
                    KeyChange::Replace(_) => KeyPending::Replace,
                    KeyChange::Remove => KeyPending::Remove,
                });
            KeyView {
                name: k.name,
                label: k.label,
                state: if stored { "Stored" } else { "Not stored" },
                stored,
                pending,
            }
        })
        .collect()
}
