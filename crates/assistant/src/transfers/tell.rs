//! The end of a download or copy: what becomes of the turn's own words, and
//! what is shown. Nothing is told while the turn that started it still works.

use super::group::Held;
use super::reply::{says_unfinished, split};
use super::{Transfers, words};
use crate::UiEvent;
use crate::background::ending::END_WORDS;
use cc_core::event::WorkerId;
use cc_core::spoken;
use cc_core::transfer::{Ended, How};
use cc_core::workers::is_background;
use std::path::Path;
use std::time::Duration;

/// A notification's button works this long.
const BUTTON_FOR: Duration = Duration::from_secs(60 * 60);

/// What becomes of a turn's end line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AtReply {
    /// Said as always.
    Say,
    /// Not said: the end of what it started comes later, or was shown.
    Hold,
    /// This is said in its place.
    Instead(String),
}

impl AtReply {
    fn instead(parts: [String; 2]) -> Self {
        match parts.join(" ").trim() {
            "" => Self::Hold,
            text => Self::Instead(text.to_string()),
        }
    }
}

/// A line that waits to be said.
pub(super) struct Line {
    pub text: String,
    /// The turn's own: an answer, whatever `background.announce` says.
    pub own: bool,
}

/// Whether the turn's own words tell the truth once all is there.
fn holds_true(reply: &str) -> bool {
    !reply.trim().is_empty() && !says_unfinished(reply)
}

/// Whether the turn's own words are right for an end as `how`.
fn fits(how: How, reply: &str) -> bool {
    match how {
        How::Finished => holds_true(reply),
        How::Nothing => !says_unfinished(reply),
        _ => false,
    }
}

/// The part of a reply that is no word about the download: his answer. A
/// background task's is one short line.
fn answer(worker: WorkerId, rest: String) -> String {
    match is_background(worker) {
        true => spoken::brief(&rest, END_WORDS),
        false => rest,
    }
}

impl Transfers {
    /// `worker`'s turn ends with `text`.
    pub fn at_reply(&self, worker: WorkerId, text: &str) -> AtReply {
        let asks = spoken::question(text).is_some();
        let (about, rest) = split(text);
        let (group, ended) = {
            let mut now = self.now();
            let of = |g: &super::Group| g.worker == worker && !g.turn_over && !g.silent;
            let Some(at) = now.groups.iter().position(of) else {
                return AtReply::Say;
            };
            let group = &mut now.groups[at];
            group.turn_over = true;
            let Some(ended) = group.ended.clone() else {
                let id = group.id;
                // Nothing in it is about what goes on, or it asks him.
                let says = asks || about.is_empty() && !rest.is_empty();
                let whole = group.is_whole() && holds_true(text) && !asks;
                if whole {
                    let text = text.to_string();
                    group.reply = Some(Held { text, whole });
                    return AtReply::Hold;
                }
                let promises = says_unfinished(&about);
                if !says {
                    group.reply = Some(Held { text: about, whole });
                }
                drop(now);
                if !promises {
                    self.answer_if_nothing_comes(id);
                }
                return match says {
                    true => AtReply::Say,
                    false => AtReply::instead([answer(worker, rest), String::new()]),
                };
            };
            (now.groups.remove(at), ended)
        };
        let line = words::spoken(&ended, group.thing.as_deref());
        if ended.how != How::Nothing || says_unfinished(&about) {
            // A background task's card says it already.
            self.show_end(&ended, &line, !is_background(worker));
        }
        if asks || fits(ended.how, if about.is_empty() { text } else { &about }) {
            return AtReply::Say;
        }
        let line = if self.aloud { line } else { String::new() };
        AtReply::instead([answer(worker, rest), line])
    }

    /// Whether the answer `worker` writes may be held: it is not said as it is
    /// written. What a turn started is kept to the turn's end, so this does not
    /// change in the middle of an answer.
    pub fn may_hold(&self, worker: WorkerId) -> bool {
        let now = self.now();
        let mut groups = now.groups.iter();
        groups.any(|g| g.worker == worker && !g.turn_over && !g.silent)
    }

    /// How what `worker` started stands: `None` when there is nothing,
    /// `Some(None)` while it goes on.
    pub fn standing(&self, worker: WorkerId) -> Option<Option<Ended>> {
        let now = self.now();
        let mut groups = now.groups.iter();
        let group = groups.find(|g| g.worker == worker && !g.silent)?;
        Some(group.ended.clone())
    }

    /// `worker`'s turn is over, with or without an answer.
    pub(super) fn turn_over(&self, worker: WorkerId) {
        let mut failed = Vec::new();
        self.now().groups.retain_mut(|group| {
            if group.worker != worker || group.turn_over {
                return true;
            }
            group.turn_over = true;
            let Some(ended) = group.ended.clone() else {
                return true;
            };
            if ended.how == How::Nothing {
                return false;
            }
            // It failed after its download was done.
            let text = words::spoken(&ended, group.thing.as_deref());
            failed.push((group.id, ended, text.clone()));
            group.line = Some(Line { text, own: false });
            true
        });
        for (id, ended, text) in failed {
            self.show_end(&ended, &text, true);
            self.say_when_quiet(id);
        }
    }

    /// All of a group ended as `all`.
    pub(super) fn group_over(&self, id: u64, all: Ended) {
        let (worker, over, silent, tells, text) = {
            let mut now = self.now();
            let Some(at) = now.groups.iter().position(|g| g.id == id) else {
                return;
            };
            let group = &mut now.groups[at];
            // He was told that it goes on, or would have been.
            let promised = group.reply.as_ref().is_some_and(Held::is_unfinished);
            let tells = all.how != How::Nothing || promised;
            let text = words::spoken(&all, group.thing.as_deref());
            let found = (
                group.worker,
                group.turn_over,
                group.silent,
                tells,
                text.clone(),
            );
            group.ended = Some(all.clone());
            if group.silent || group.turn_over && !tells && group.reply.is_none() {
                now.groups.remove(at);
            } else if group.turn_over {
                let own = group.reply.take().filter(|held| {
                    fits(all.how, &held.text) && (held.whole || all.how == How::Nothing)
                });
                group.line = Some(match own {
                    Some(held) => Line {
                        text: held.text,
                        own: true,
                    },
                    None => Line { text, own: false },
                });
            }
            found
        };
        let background = is_background(worker);
        let card = background
            && self
                .hub()
                .is_some_and(|hub| hub.download_over(worker, tells.then_some(&all), &text));
        // While its turn goes on more may follow: he is told at the turn's end.
        if silent || !over {
            return;
        }
        if tells {
            // A background task's card says it.
            self.show_end(&all, &text, !card);
        }
        self.say_when_quiet(id);
    }

    /// Show how it ended: the notification, and with `panel` the panel's line.
    fn show_end(&self, ended: &Ended, text: &str, panel: bool) {
        if panel {
            let _ = self.ways.ui.try_send(UiEvent::Notice(text.to_string()));
        }
        self.notify(ended);
    }

    /// The desktop notification, with its button.
    fn notify(&self, ended: &Ended) {
        let Some(notifier) = self.ways.notifier.clone() else {
            return;
        };
        let notice = words::notice(ended, self.host.home.as_deref());
        let file = ended.files.first().cloned();
        let launcher = self.ways.launcher.clone();
        let shown = tokio::spawn(async move {
            let words::Notice {
                title,
                body,
                buttons,
            } = notice;
            let chosen = notifier.notify(&title, &body, &buttons);
            let chosen = tokio::time::timeout(BUTTON_FOR, chosen)
                .await
                .ok()
                .flatten();
            let key = words::OPEN_FOLDER.split('=').next();
            if chosen.is_some()
                && chosen.as_deref() == key
                && let Some(file) = file
            {
                show(launcher.as_ref(), &file).await;
            }
        });
        let mut notices = self.notices.lock().unwrap_or_else(|e| e.into_inner());
        notices.retain(|n| !n.is_finished());
        notices.push(shown.abort_handle());
    }
}

/// Show `file` in its folder, or the folder when it is gone. Never opens it.
async fn show(launcher: &dyn cc_core::traits::AppLauncher, file: &Path) {
    let Some(folder) = file.parent().and_then(|p| p.canonicalize().ok()) else {
        return;
    };
    let file = folder.join(file.file_name().unwrap_or_default());
    launcher.focus_next().await;
    let shown = if file.is_file() {
        launcher.show_in_folder(&file).await
    } else {
        launcher.open(&folder).await
    };
    if let Err(e) = shown {
        tracing::debug!("{e}");
    }
}
