//! The end of a download or copy: shown at once, and said once nothing of his
//! runs or waits for his answer.

use super::group::{Group, Held};
use super::{Transfers, words};
use crate::UiEvent;
use crate::voice::order;
use cc_core::event::WorkerId;
use cc_core::spoken;
use cc_core::transfer::{Ended, How};
use cc_core::workers::is_background;
use std::path::Path;
use std::time::Duration;

/// How often a line that must wait looks whether it may be said.
const LOOK: Duration = Duration::from_millis(200);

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

/// A line that waits to be said.
pub(super) struct Line {
    text: String,
    /// The turn's own: an answer, whatever `background.announce` says.
    own: bool,
}

/// Whether the turn's own words tell the truth once all is there.
fn holds_true(reply: &str) -> bool {
    !reply.trim().is_empty() && !words::says_unfinished(reply)
}

impl Transfers {
    /// `worker`'s turn ends with `text`.
    pub fn at_reply(&self, worker: WorkerId, text: &str) -> AtReply {
        let mut now = self.now();
        let of = |g: &Group| g.worker == worker && !g.turn_over && !g.silent;
        let Some(at) = now.groups.iter().position(of) else {
            return AtReply::Say;
        };
        let asks = spoken::question(text).is_some();
        let group = &mut now.groups[at];
        group.turn_over = true;
        let Some(ended) = &group.ended else {
            if asks {
                return AtReply::Say;
            }
            let whole = group.is_whole();
            let text = text.to_string();
            group.reply = Some(Held { text, whole });
            return AtReply::Hold;
        };
        let own = asks || ended.how == How::Finished && holds_true(text);
        let line = words::spoken(ended, group.thing.as_deref());
        now.groups.remove(at);
        match own {
            true => AtReply::Say,
            false if self.aloud => AtReply::Instead(line),
            false => AtReply::Hold,
        }
    }

    /// Whether the answer `worker` writes may be held: it is not said as it is
    /// written.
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
        let mut lines = Vec::new();
        for group in self.now().groups.iter_mut() {
            if group.worker != worker || group.turn_over {
                continue;
            }
            group.turn_over = true;
            // It failed after its download was done.
            if let Some(ended) = &group.ended {
                let text = words::spoken(ended, group.thing.as_deref());
                group.line = Some(Line { text, own: false });
                lines.push(group.id);
            }
        }
        lines.into_iter().for_each(|id| self.say_when_quiet(id));
    }

    /// All of a group ended as `all`.
    pub(super) fn group_over(&self, id: u64, all: Ended) {
        let (worker, over, silent, news, text) = {
            let mut now = self.now();
            let Some(at) = now.groups.iter().position(|g| g.id == id) else {
                return;
            };
            let group = &mut now.groups[at];
            let news = group.count_ends();
            let text = words::spoken(&all, group.thing.as_deref());
            let found = (
                group.worker,
                group.turn_over,
                group.silent,
                news,
                text.clone(),
            );
            group.ended = Some(all.clone());
            if group.silent || all.how == How::Nothing && group.reply.is_none() {
                now.groups.remove(at);
            } else if group.turn_over {
                let own = group.reply.take().filter(|held| {
                    all.how == How::Nothing
                        || all.how == How::Finished && held.whole && holds_true(&held.text)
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
        let ended = (all.how != How::Nothing).then_some(&all);
        let background = is_background(worker);
        let card = background
            && self
                .hub()
                .is_some_and(|hub| hub.download_over(worker, ended, &text));
        if silent {
            return;
        }
        if let Some(ended) = ended.filter(|_| news) {
            // A background task's card says it, now or when it hands off.
            if !background || over && !card {
                let _ = self.ways.ui.try_send(UiEvent::Notice(text));
            }
            self.notify(ended);
        }
        if over {
            self.say_when_quiet(id);
        }
    }

    /// The desktop notification, with its button.
    fn notify(&self, ended: &Ended) {
        let Some(notifier) = self.ways.notifier.clone() else {
            return;
        };
        let notice = words::notice(ended, self.host.home.as_deref());
        let file = ended.files.first().cloned();
        let launcher = self.ways.launcher.clone();
        tokio::spawn(async move {
            let words::Notice {
                title,
                body,
                buttons,
            } = notice;
            let chosen = notifier.notify(&title, &body, &buttons).await;
            let key = words::OPEN_FOLDER.split('=').next();
            if chosen.is_some()
                && chosen.as_deref() == key
                && let Some(file) = file
            {
                show(launcher.as_ref(), &file).await;
            }
        });
    }

    /// Say `id`'s line once he is not in the middle of something, unless its
    /// wait was stopped until then.
    fn say_when_quiet(&self, id: u64) {
        let Some(me) = self.me.upgrade() else { return };
        tokio::spawn(async move {
            while !(me.is_quiet(id) && {
                // What the turn before it still had to say comes first.
                me.ways.told.so_far(0).await;
                me.is_quiet(id)
            }) {
                if !me.waits(id) {
                    return;
                }
                tokio::time::sleep(LOOK).await;
            }
            me.say(id);
            if let Some(hub) = me.hub() {
                hub.refresh_count(Duration::ZERO);
            }
        });
    }

    fn waits(&self, id: u64) -> bool {
        self.now().groups.iter().any(|g| g.id == id)
    }

    fn is_quiet(&self, id: u64) -> bool {
        self.waits(id) && (self.ways.quiet)()
    }

    fn say(&self, id: u64) {
        let voice = &self.ways.voice;
        let _deciding = voice.deciding();
        let group = {
            let mut now = self.now();
            let at = now.groups.iter().position(|g| g.id == id);
            at.map(|at| now.groups.remove(at))
        };
        let Some((group, line)) = group.and_then(|mut g| g.line.take().map(|l| (g, l))) else {
            return;
        };
        let background = is_background(group.worker);
        if !self.aloud && (background || !line.own) {
            return;
        }
        let voice = voice.now();
        let hub = self.hub().filter(|_| background && line.own);
        let text = hub.map_or(line.text.clone(), |hub| hub.end_line(&line.text));
        order::begin(async move {
            if background {
                voice.speak(&text).await;
            } else {
                voice.finish(&text).await;
            }
        });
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
