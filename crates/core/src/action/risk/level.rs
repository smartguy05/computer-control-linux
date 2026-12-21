//! How risky a step is: `High` for payments, purchases, money transfers,
//! permanent or bulk deletion, installing or running downloaded software and
//! granting remote access (SPEC §4.2, §5.4). Everything else is `Normal`.
//!
//! Works only from what is known locally (the action kind, its `message` and
//! `say`, the key chord, the step before it), like [`super::review_reason`].
//! The model's `"review": true` on its own is `Normal`; only the wording or the
//! chord makes a step `High`. Only clicks and keys are classified: typing text
//! sends nothing on its own (the Enter after it is what is judged), and scrolling
//! changes nothing.

use super::context;
use super::words::{self, any, any_act};
use crate::action::{Action, ActionKind};

/// How careful the user's answer must be before a step runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Risk {
    /// Any clear yes runs it.
    #[default]
    Normal,
    /// Needs an explicit yes plus the action word ("yes, buy it"). Reviewed
    /// under every confirm policy except `never`.
    High,
}

/// Why a step is [`Risk::High`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Danger {
    /// Buying or ordering something.
    Purchase,
    /// Paying for something.
    Payment,
    /// Sending or transferring money.
    Money,
    /// Deleting for good, or many things at once.
    Deletion,
    /// Installing or running a program.
    Software,
    /// Letting someone else control the computer.
    RemoteAccess,
}

impl Danger {
    /// The action word the user says to approve it ("yes, buy it").
    pub fn verb(self) -> &'static str {
        match self {
            Self::Purchase => "buy",
            Self::Payment => "pay",
            Self::Money => "send",
            Self::Deletion => "delete",
            Self::Software => "install",
            Self::RemoteAccess => "allow",
        }
    }

    /// One short sentence on why it matters, said before the question.
    pub fn warning(self) -> &'static str {
        match self {
            Self::Purchase | Self::Payment | Self::Money => "This spends money.",
            Self::Deletion => "This can't be undone.",
            Self::Software => "This installs or runs a program.",
            Self::RemoteAccess => "This lets someone else use the computer.",
        }
    }
}

/// The lowercase wording of a step: its `message` and `say`.
fn wording(action: &Action) -> String {
    let mut w = action.message.clone().unwrap_or_default();
    if let Some(say) = &action.say {
        w.push('\n');
        w.push_str(say);
    }
    w.to_lowercase()
}

/// Whether some clause of `w` holds one of `phrases` as an act. In a clause
/// that only goes somewhere or looks ("open payment", "view your purchase"),
/// the bare nouns "payment" and "purchase" do not count; commit phrases
/// ("go to checkout") still do.
fn act_in_clauses(w: &str, phrases: &[&str]) -> bool {
    context::clauses(w).iter().any(|c| {
        if context::is_looking(c) {
            phrases
                .iter()
                .filter(|p| !matches!(**p, "payment" | "purchase"))
                .any(|p| words::has_act(c, p))
        } else {
            any_act(c, phrases)
        }
    })
}

fn danger_in_words(w: &str) -> Option<Danger> {
    if act_in_clauses(w, words::PURCHASE) {
        return Some(Danger::Purchase);
    }
    if act_in_clauses(w, words::PAYMENT) {
        return Some(Danger::Payment);
    }
    if any(w, words::MONEY_VERBS) && (any(w, words::MONEY) || words::has_amount(w))
        || any(w, words::TRANSFER) && !any(w, words::NOT_MONEY)
    {
        return Some(Danger::Money);
    }
    if words::has_amount(w) {
        // A price on a button or key is paying, whatever the verb.
        return Some(Danger::Payment);
    }
    if any(w, words::EMPTY_BIN)
        || any(w, words::DELETE_VERBS) && any(w, words::BULK)
        || words::deletes_many(w)
        || words::has(w, "format") && any(w, words::FORMAT_TARGETS)
    {
        return Some(Danger::Deletion);
    }
    if any(w, words::SOFTWARE) || words::names_program(w) || context::is_bare_run(w) {
        return Some(Danger::Software);
    }
    if any(w, words::REMOTE) {
        return Some(Danger::RemoteAccess);
    }
    None
}

/// What a typed command does when Enter runs it. Ordinary typed prose ("how do
/// I install Python") is not a command and stays Normal.
fn danger_in_command(typed: &str) -> Option<Danger> {
    let t = typed.to_lowercase();
    if any(&t, words::REMOTE) {
        return Some(Danger::RemoteAccess);
    }
    if words::COMMANDS.iter().any(|c| t.contains(c)) || words::names_program(&t) {
        let deletes = [
            "rm ",
            "del ",
            "rd ",
            "rmdir ",
            "remove-item",
            "format ",
            "mkfs",
        ]
        .iter()
        .any(|c| t.contains(c));
        return Some(if deletes && !t.contains("install") {
            Danger::Deletion
        } else {
            Danger::Software
        });
    }
    None
}

fn chord(action: &Action) -> Vec<String> {
    action
        .text
        .as_deref()
        .unwrap_or("")
        .to_lowercase()
        .split('+')
        .map(|s| s.trim().to_string())
        .collect()
}

/// Why `action` is High risk, or `None` when it is Normal. `previous` is the
/// step before it.
pub fn danger(action: &Action, previous: Option<&Action>) -> Option<Danger> {
    if !matches!(action.action, ActionKind::Click | ActionKind::Key) {
        return None;
    }
    let typed = previous
        .filter(|p| p.action == ActionKind::Type)
        .map(|p| p.text.as_deref().unwrap_or(""));
    let mut enter = false;
    if action.action == ActionKind::Key {
        let parts = chord(action);
        let has_key = |k: &str| parts.iter().any(|p| p == k);
        if has_key("shift") && (has_key("delete") || has_key("del")) {
            return Some(Danger::Deletion);
        }
        enter = has_key("return") || has_key("enter") || has_key("kp_enter");
        if enter && let Some(d) = typed.and_then(danger_in_command) {
            return Some(d);
        }
    }
    let w = wording(action);
    // An amount was just typed: going on sends it ("500", then "Click Send").
    let moves_on = enter || any(&w, words::MOVE_ON);
    // A card form was just filled in ("Type the CVV"): going on pays.
    let card_form = previous
        .filter(|p| p.action == ActionKind::Type)
        .is_some_and(|p| context::is_card_form(&wording(p)));
    if card_form && moves_on {
        return Some(Danger::Payment);
    }
    if typed.is_some_and(words::is_amount) && moves_on {
        return Some(Danger::Money);
    }
    danger_in_words(&w)
}

/// How risky `action` is. `previous` is the step before it (Enter after typing a
/// command, for example). Steps that send no input are always `Normal`.
pub fn risk_level(action: &Action, previous: Option<&Action>) -> Risk {
    match danger(action, previous) {
        Some(_) => Risk::High,
        None => Risk::Normal,
    }
}

/// Why this step must be reviewed under `confirm = "risky"`: what
/// [`super::review_reason`] says, or, for a `High` step it would let through,
/// a reason of its own. `None` runs the step without asking.
pub fn risky_review(action: &Action, previous: Option<&Action>) -> Option<String> {
    super::review_reason(action, previous).or_else(|| {
        let d = danger(action, previous)?;
        let said = [&action.message, &action.say]
            .into_iter()
            .flatten()
            .map(|s| s.trim())
            .find(|s| !s.is_empty());
        Some(match said {
            Some(s) => format!("{s} {}", d.warning()),
            None => d.warning().to_string(),
        })
    })
}
