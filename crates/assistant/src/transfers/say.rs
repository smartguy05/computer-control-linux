//! When the end of a download or copy is said: once nothing of his runs or
//! waits for his answer.

use super::Transfers;
use super::group::Group;
use super::tell::Line;
use crate::voice::order;
use cc_core::transfer::{Ended, How};
use cc_core::workers::is_background;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// How soon a line that must wait looks again whether it may be said, and how
/// long it leaves it when nothing changes: he may be asleep.
const LOOK: Duration = Duration::from_millis(200);
const LONGEST: Duration = Duration::from_secs(10);

/// Said once when the turn he waits for waits long for a file.
pub const STILL_WAITING: &str = "I'm still waiting for the file.";

impl Transfers {
    /// The turn of group `id` ended with words that promise nothing more. When
    /// no file of it shows up soon it may well have started nothing: they are
    /// said, and a background task's card comes. A late file is still told of.
    pub(super) fn answer_if_nothing_comes(&self, id: u64) {
        let (me, soon) = (self.me.clone(), self.rules.soon);
        tokio::spawn(async move {
            tokio::time::sleep(soon).await;
            let Some(me) = me.upgrade() else { return };
            let (worker, line) = {
                let mut now = me.now();
                let next = now.next;
                let Some(group) = now.groups.iter_mut().find(|g| g.id == id) else {
                    return;
                };
                if group.ended.is_some() || group.has_seen() {
                    return;
                }
                group.answered = true;
                let (worker, held) = (group.worker, group.reply.take());
                let (request, thing) = (group.request.clone(), group.thing.clone());
                let line = held.map(|held| {
                    let mut line = Group::new(next, worker, request, thing);
                    (line.turn_over, line.answered) = (true, true);
                    line.ended = Some(Ended {
                        how: How::Nothing,
                        kind: group.parts[0].kind,
                        files: vec![],
                        lost: 0,
                    });
                    line.line = Some(Line {
                        text: held.text,
                        own: true,
                    });
                    line
                });
                let line = line.map(|line| {
                    now.next += 1;
                    now.groups.push(line);
                    next
                });
                (worker, line)
            };
            if is_background(worker)
                && let Some(hub) = me.hub()
            {
                hub.download_over(worker, None, "");
            }
            if let Some(line) = line {
                me.say_when_quiet(line);
            }
        });
    }

    /// Say `id`'s line once he is not in the middle of something, unless its
    /// wait was stopped until then. One that is only shown waits for nothing.
    pub(super) fn say_when_quiet(&self, id: u64) {
        if !self.is_said(id) {
            self.now().groups.retain(|g| g.id != id);
            return self.rest();
        }
        let Some(me) = self.me.upgrade() else { return };
        tokio::spawn(async move {
            let mut pause = LOOK;
            loop {
                let changed = me.changed.notified();
                tokio::pin!(changed);
                changed.as_mut().enable();
                if !me.waits(id) {
                    return;
                }
                if (me.ways.quiet)() {
                    // What the turn before it still had to say comes first.
                    me.ways.told.so_far(0).await;
                    if me.waits(id) && (me.ways.quiet)() {
                        break;
                    }
                }
                tokio::select! {
                    () = changed => pause = LOOK,
                    () = tokio::time::sleep(pause) => pause = (pause * 2).min(LONGEST),
                }
            }
            me.say(id);
            me.rest();
        });
    }

    /// The chip counts one less.
    fn rest(&self) {
        if let Some(hub) = self.hub() {
            hub.refresh_count(Duration::ZERO);
        }
    }

    fn waits(&self, id: u64) -> bool {
        self.now().groups.iter().any(|g| g.id == id)
    }

    /// Whether the line of `id` is one he hears.
    fn is_said(&self, id: u64) -> bool {
        let now = self.now();
        let group = now.groups.iter().find(|g| g.id == id);
        group.is_some_and(|g| self.may_say(g))
    }

    fn may_say(&self, group: &Group) -> bool {
        let answers = !is_background(group.worker) && group.line.as_ref().is_some_and(|l| l.own);
        answers || self.aloud && self.ways.voice.says_lines()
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

    /// The turn he waits for began to wait with the `wait_for` tool, after
    /// `stops` Stops: it does not leave him in silence for long.
    pub(super) fn tell_of_a_long_wait(&self, wait: u64, stops: u64) {
        let (me, long) = (self.me.clone(), self.rules.appear);
        tokio::spawn(async move {
            tokio::time::sleep(long).await;
            let Some(me) = me.upgrade() else { return };
            let voice = &me.ways.voice;
            let _deciding = voice.deciding();
            if me.tool_waits.load(Ordering::SeqCst) == wait
                && let Some(now) = voice.unless_stopped_since(stops)
            {
                order::begin(async move { now.announce(STILL_WAITING, None).await });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::{TransferHost, Ways};
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    /// He sleeps while a card waits for him: how often a line that waits looks
    /// in `time`, and whether it still waits.
    async fn looks(aloud: bool, time: Duration) -> (usize, bool) {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let ways = Ways {
            voice: crate::voice::testing::aloud().0,
            ui: async_channel::unbounded().0,
            launcher: Arc::new(cc_core::testing::MockLauncher::default()),
            notifier: None,
            told: crate::approve::telling().0,
            quiet: Arc::new(move || {
                seen.fetch_add(1, Ordering::SeqCst);
                false
            }),
        };
        let host = TransferHost {
            watcher: Arc::new(cc_core::testing::MockFolders::default()),
            folders: vec![],
            home: None,
            rules: None,
        };
        let cfg = cc_core::config::BackgroundConfig {
            announce: aloud,
            ..Default::default()
        };
        let all = Transfers::new(host, &cfg, ways, Default::default());
        let mut group = Group::new(1, 0, String::new(), None);
        group.turn_over = true;
        group.line = Some(Line {
            text: "Your download is ready.".into(),
            own: false,
        });
        all.now().groups.push(group);
        all.say_when_quiet(1);
        tokio::time::sleep(time).await;
        (count.load(Ordering::SeqCst), all.waits(1))
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_that_waits_for_long_looks_seldom() {
        let (count, waits) = looks(true, Duration::from_secs(60 * 60)).await;
        assert!(waits);
        assert!((300..=400).contains(&count), "{count} times in an hour");
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_that_is_only_shown_waits_for_nothing() {
        let hour = Duration::from_secs(60 * 60);
        assert_eq!(looks(false, hour).await, (0, false));
    }
}
