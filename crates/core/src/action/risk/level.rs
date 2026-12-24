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

use super::words::{self, any, any_act};
use super::{commit, context, download, fetching, money};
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
    /// A typed command that changes the computer beyond his own files:
    /// administrator rights, files outside his folders, who may use files, a
    /// restart, closing programs ([`crate::action::command::Warning::danger`]).
    Command,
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
            Self::Command => "run",
        }
    }

    /// How severe it is, to choose between two: a deletion, then letting
    /// someone in, money, software, and other changes a command makes.
    pub fn severity(self) -> u8 {
        match self {
            Self::Deletion => 6,
            Self::RemoteAccess => 5,
            Self::Purchase | Self::Payment | Self::Money => 4,
            Self::Software => 2,
            Self::Command => 1,
        }
    }

    /// One short sentence on why it matters, said before the question.
    pub fn warning(self) -> &'static str {
        match self {
            Self::Purchase | Self::Payment | Self::Money => "This spends money.",
            Self::Deletion => "This can't be undone.",
            Self::Software => "This installs or runs a program.",
            Self::RemoteAccess => "This lets someone else use the computer.",
            Self::Command => "This command changes the computer.",
        }
    }
}

/// The lowercase wording of a step: its `message` and `say`.
pub(super) fn wording(action: &Action) -> String {
    let mut w = action.message.clone().unwrap_or_default();
    if let Some(say) = &action.say {
        w.push('\n');
        w.push_str(say);
    }
    w.to_lowercase()
}

/// Whether some clause of `w` holds one of `phrases` as an act. In a clause
/// that only goes somewhere or looks ("open payment", "view your purchases"),
/// the nouns ([`money::PAGE_NOUNS`]) and the word "order" do not count; commit
/// phrases ("go to checkout") still do.
fn act_in_clauses(w: &str, phrases: &[&str]) -> bool {
    context::clauses(w).iter().any(|c| {
        if context::is_looking(c) {
            phrases
                .iter()
                .filter(|p| !money::PAGE_NOUNS.contains(p))
                .any(|p| words::has_act(c, p))
        } else {
            any_act(c, phrases)
        }
    })
}

/// Whether some clause that does not only look orders something or checks out.
fn buys_in_clauses(w: &str) -> bool {
    context::clauses(w)
        .iter()
        .any(|c| commit::checks_out(c) || !context::is_looking(c) && commit::orders(c))
}

/// The danger in a step's lowercase wording.
fn danger_in_words(w: &str) -> Option<Danger> {
    let names_software =
        any(w, words::SOFTWARE_FILES) || words::names_program(w) || fetching::opens_a_download(w);
    danger_in_acts(w, names_software)
}

/// [`danger_in_words`] of a step that cannot open what is selected: a noun for
/// a program's file ("the installer") means nothing where no clause acts on the
/// file ([`fetching::harmless`]): it is looked for or fetched, or only says what
/// a page or a list is about. A
/// file's own name ("setup.exe") always counts: it is often the label of the
/// file itself, and a click on that runs it (SPEC §5.4).
fn danger_in_fetching_words(w: &str) -> Option<Danger> {
    if !fetching::names_program_anywhere(w) && fetching::harmless(w) {
        return danger_in_acts_only(w);
    }
    danger_in_words(w)
}

/// [`danger_in_words`] where naming a program's file means nothing: only words
/// for doing something count.
fn danger_in_acts_only(w: &str) -> Option<Danger> {
    danger_in_acts(w, false)
}

/// Whether `action`'s wording does nothing but fetch, whatever program's file
/// it names ("Download setup.exe"); his own request may then cover it
/// (`download.rs`).
pub(super) fn only_fetches_a_program(action: &Action) -> bool {
    let w = wording(action);
    danger_in_acts_only(&w).is_none()
        && fetching::only_fetches(&fetching::with_programs_unnamed(&w))
}

fn danger_in_acts(w: &str, names_software: bool) -> Option<Danger> {
    if act_in_clauses(w, money::PURCHASE) || buys_in_clauses(w) {
        return Some(Danger::Purchase);
    }
    if act_in_clauses(w, money::PAYMENT) {
        return Some(Danger::Payment);
    }
    if any(w, money::MONEY_VERBS) && (any(w, money::MONEY) || money::has_amount(w))
        || any(w, money::TRANSFER) && !any(w, money::NOT_MONEY)
        || any(w, money::FUNDS)
        || commit::is_bare(w, money::MONEY_BUTTONS)
    {
        return Some(Danger::Money);
    }
    if money::has_amount(w) {
        // A price on a button or key is paying, whatever the verb.
        return Some(Danger::Payment);
    }
    if any(w, words::EMPTY_BIN)
        || any(w, words::DELETE_VERBS) && (any(w, words::BULK) || any(w, words::DISKS))
        || any(w, words::CLEAR_VERBS) && any(w, words::CLEAR_TARGETS)
        || words::has(w, "reset") && any(w, words::RESET_TARGETS)
        || words::deletes_many(w)
        || words::has(w, "format") && any(w, words::FORMAT_TARGETS)
        || commit::is_bare(w, words::WIPE_BUTTONS)
    {
        return Some(Danger::Deletion);
    }
    if names_software || any(w, words::SOFTWARE) || context::is_bare_run(w) {
        return Some(Danger::Software);
    }
    if any(w, words::REMOTE) || context::clauses(w).iter().any(|c| commit::lets_control(c)) {
        return Some(Danger::RemoteAccess);
    }
    None
}

/// What a typed command does when Enter runs it. Text that is a command line
/// ([`crate::action::command::is_command_line`], from the text itself) is
/// judged by its whole command ([`crate::action::command::danger_of`]: an
/// unknown command is High too), plus a remote-access program it names;
/// other typed text only by the commands and programs it names. A command
/// that only looks ([`crate::action::command::only_looks`]) has none, whatever
/// file it names (the checksum of `setup.exe`), unless it opens the page of a
/// remote-access program. Ordinary prose ("how do I install Python") stays
/// Normal.
fn danger_in_command(typed: &str) -> Option<Danger> {
    let listed = listed_command_danger(typed);
    let lets_in = listed == Some(Danger::RemoteAccess) && typed.contains("://");
    if !lets_in && crate::action::command::only_looks(typed) {
        return None;
    }
    if !crate::action::command::is_command_line(typed) {
        return listed;
    }
    let whole = crate::action::command::danger_of(typed);
    match listed {
        Some(Danger::RemoteAccess) => most_severe(whole, listed),
        _ => whole.or(listed),
    }
}

/// The more severe of two ([`Danger::severity`]).
fn most_severe(a: Option<Danger>, b: Option<Danger>) -> Option<Danger> {
    match (a, b) {
        (Some(x), Some(y)) if y.severity() > x.severity() => Some(y),
        (Some(x), _) => Some(x),
        (None, y) => y,
    }
}

fn listed_command_danger(typed: &str) -> Option<Danger> {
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
    let after_typing = previous.is_some_and(|p| p.action == ActionKind::Type);
    // A double click opens what is under it, and a key may open the selection
    // or run what was typed, whatever the wording says.
    let quiet = match action.action {
        ActionKind::Click => action.double != Some(true),
        _ => !after_typing && fetching::is_quiet(&chord(action)),
    };
    let by_words = if quiet {
        danger_in_fetching_words
    } else {
        danger_in_words
    };
    let found = danger_by(action, previous, danger_in_command, by_words);
    if download::gets_remote_access(action, previous) {
        return most_severe(found, Some(Danger::RemoteAccess));
    }
    // The `open` tool on a program's own link, as a click that names one.
    found.or_else(|| download::opens_a_program_s_link(action).then_some(Danger::Software))
}

/// [`danger`] of Enter where the typed line is proven to only look, in a
/// terminal proven to hold nothing else: "the checksum of the downloaded file"
/// only names what it looks at. Words for installing or running still count.
pub(super) fn danger_of_a_look(action: &Action, previous: Option<&Action>) -> Option<Danger> {
    danger_by(action, previous, danger_in_command, danger_in_acts_only)
}

/// [`danger`] of Enter where what was typed is known to be a path or an
/// address in a box for one, not a command: a program or remote-access tool it
/// names counts, being "run" by a shell does not (`/home/ann/Downloads` there
/// is a folder, not a program's path).
pub(super) fn danger_in_a_box(action: &Action, previous: Option<&Action>) -> Option<Danger> {
    danger_by(action, previous, listed_command_danger, danger_in_words)
}

/// [`danger`], with what Enter makes of the typed text judged by `typed_danger`
/// and the step's wording by `word_danger`.
fn danger_by(
    action: &Action,
    previous: Option<&Action>,
    typed_danger: fn(&str) -> Option<Danger>,
    word_danger: fn(&str) -> Option<Danger>,
) -> Option<Danger> {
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
    }
    // The typed command's own danger: no wording changes it ("Press Enter to
    // install the update" after `find ~ -delete` is a deletion). Wording can
    // only make a command with none High.
    if let Some(d) = typed.filter(|_| enter).and_then(typed_danger) {
        return Some(d);
    }
    let w = wording(action);
    let moves_on = enter || any(&w, money::MOVE_ON);
    // A card form was just filled in ("Type the CVV"): going on pays.
    let card_form = previous
        .filter(|p| p.action == ActionKind::Type)
        .is_some_and(|p| context::is_card_form(&wording(p)));
    if card_form && moves_on {
        return Some(Danger::Payment);
    }
    // An amount was just typed: going on sends it ("500" as "the amount", then
    // "Click Continue"; "500", then "Click Send").
    let typing_wording = previous.map(wording).unwrap_or_default();
    if typed.is_some_and(|t| commit::sends_amount(t, &typing_wording, &w, enter)) {
        return Some(Danger::Money);
    }
    word_danger(&w)
}

/// How risky `action` is. `previous` is the step before it (Enter after typing a
/// command, for example). Steps that send no input are `Normal`, but for the
/// `open` tool on the link of a program's file.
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
    super::review_reason(action, previous)
        .or_else(|| Some(high_reason(action, danger(action, previous)?)))
}

/// The reason a `High` step is held with.
pub(super) fn high_reason(action: &Action, d: Danger) -> String {
    let said = [&action.message, &action.say]
        .into_iter()
        .flatten()
        .map(|s| s.trim())
        .find(|s| !s.is_empty());
    match said {
        Some(s) => format!("{s} {}", d.warning()),
        None => d.warning().to_string(),
    }
}
