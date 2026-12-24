//! From the agents' events to what is watched, and following its files.

use super::group::{Group, Part, Step};
use super::place::Place;
use super::{Asked, Transfers, words};
use cc_core::action::keys::{Key, parse_chord};
use cc_core::event::WorkerId;
use cc_core::traits::FolderWatch;
use cc_core::transfer::{Ended, How, Kind, Start, State, Tracker, WAIT_FOR_TOOL, starts};
use cc_core::workers::{is_background, is_model_worded};
use cc_core::{Action, ActionKind, AgentEvent, CoreError, StepPlan};
use std::path::PathBuf;
use std::sync::Weak;
use std::sync::atomic::Ordering;
use std::time::{Instant, SystemTime};

/// A step that starts a transfer.
struct Begins {
    start: Start,
    /// A command does it.
    typed: bool,
}

/// Whether `action` runs what was typed.
fn is_enter(action: &Action) -> bool {
    action.action == ActionKind::Key
        && action
            .text
            .as_deref()
            .and_then(|t| parse_chord(t).ok())
            .is_some_and(|c| c.modifiers.is_empty() && c.key == Some(Key::Return))
}

impl Transfers {
    /// Follow the agents. `sent`: no later than when `event` was sent.
    /// `stops`: the Stops (`Voice::stops`) when it was handled.
    pub fn on_event(&self, event: &AgentEvent, sent: SystemTime, stops: u64) {
        let worker = event.worker();
        if worker == 0 && !matches!(event, AgentEvent::Status { .. } | AgentEvent::Screen { .. }) {
            let waits = matches!(event, AgentEvent::Planned { action, plan, .. }
                if action.name.as_deref() == Some(WAIT_FOR_TOOL) && *plan != StepPlan::Refused);
            self.tool_waits.store(waits, Ordering::SeqCst);
        }
        match event {
            AgentEvent::Started { prompt, .. } => {
                self.turn_over(worker);
                let his =
                    !is_model_worded(worker) || self.hub().is_some_and(|hub| hub.is_chosen(worker));
                let asked = Asked {
                    request: prompt.clone(),
                    thing: his.then(|| words::thing(prompt)).flatten(),
                };
                let mut now = self.now();
                now.typed.remove(&worker);
                now.turns.insert(worker, asked);
            }
            AgentEvent::Planned { action, plan, .. } => {
                self.step(worker, Step::Ran(Instant::now()));
                if self.tells
                    && *plan != StepPlan::Refused
                    && let Some(begins) = self.begins(worker, action)
                {
                    self.arm(worker, begins, sent, stops);
                }
            }
            AgentEvent::Executed { .. } | AgentEvent::ToolOutput { .. } => {
                self.step(worker, Step::Ran(Instant::now()));
            }
            AgentEvent::Skipped { .. } => self.step(worker, Step::DidNotRun(Instant::now())),
            // He stopped it: nothing more is said of what it began.
            AgentEvent::Error { message, .. } if *message == CoreError::Cancelled.to_string() => {
                self.drop_groups(|g| g.worker == worker && !g.turn_over);
            }
            AgentEvent::Finished { .. } => {
                self.step(worker, Step::Ran(Instant::now()));
                self.now().turns.remove(&worker);
                self.now().typed.remove(&worker);
                self.turn_over(worker);
            }
            _ => {}
        }
    }

    /// Whether the primary assistant waits for a file with its tool.
    pub fn tool_waits(&self) -> bool {
        self.tool_waits.load(Ordering::SeqCst)
    }

    /// What `action` starts. A typed command starts it once Enter runs it.
    fn begins(&self, worker: WorkerId, action: &Action) -> Option<Begins> {
        let start = starts(action);
        if action.action == ActionKind::Type {
            let runs = action.text.as_deref().is_some_and(|t| t.ends_with('\n'));
            let mut now = self.now();
            now.typed.remove(&worker);
            let start = start?;
            if !runs {
                now.typed.insert(worker, start);
                return None;
            }
            return Some(Begins { start, typed: true });
        }
        if is_enter(action)
            && let Some(start) = self.now().typed.remove(&worker)
        {
            return Some(Begins { start, typed: true });
        }
        start.map(|start| Begins {
            start,
            typed: false,
        })
    }

    /// `worker`'s step that waited to run did, or did not. In live voice that
    /// is all there is: it has no turns.
    fn step(&self, worker: WorkerId, step: Step) {
        let mut now = self.now();
        let groups = now.groups.iter_mut();
        for group in groups.filter(|g| g.worker == worker) {
            for part in group.parts.iter_mut().filter(|p| p.pending) {
                part.step(step);
            }
        }
    }

    /// Watch for the files of a step about to run.
    fn arm(&self, worker: WorkerId, begins: Begins, sent: SystemTime, stops: u64) {
        let kind = begins.start.kind;
        let Some(place) = Place::of(&begins.start, begins.typed, &self.host) else {
            return;
        };
        let voice = &self.ways.voice;
        let mut now = self.now();
        // Read with the lock: a Stop that came since drops the group after
        // this, or is seen here.
        if !is_background(worker) && voice.stops() != stops {
            return;
        }
        let running = |g: &&mut Group| g.worker == worker && !g.turn_over && !g.silent;
        if let Some(group) = now.groups.iter_mut().find(running) {
            // Another one of the same task: one end for both.
            group.ended = None;
            let same = |p: &&mut Part| p.ended.is_none() && p.kind == kind && p.place == place;
            match group.parts.iter_mut().find(same) {
                Some(part) => part.step(Step::Another(Instant::now())),
                None => self.watch(group, Part::new(kind, place), sent),
            }
            return;
        }
        let asked = now.turns.get(&worker).cloned().unwrap_or_default();
        let id = now.next;
        now.next += 1;
        let mut group = Group::new(id, worker, asked.request, asked.thing);
        // Live voice has no turns.
        group.turn_over = !now.turns.contains_key(&worker);
        self.watch(&mut group, Part::new(kind, place), sent);
        now.groups.push(group);
    }

    /// Keep the back desk's browser open until the files written in
    /// `folders` since `since` are done: `worker`'s steps did not say what
    /// they are, so nothing is said of them.
    pub fn keep_open(&self, worker: WorkerId, folders: Vec<PathBuf>, since: SystemTime) {
        let mut now = self.now();
        let id = now.next;
        now.next += 1;
        let mut group = Group::new(id, worker, String::new(), None);
        (group.turn_over, group.silent) = (true, true);
        let place = Place::all_of(folders);
        let mut part = Part::new(Kind::Download, place);
        part.step(Step::DidNotRun(Instant::now()));
        self.watch(&mut group, part, since);
        now.groups.push(group);
    }

    fn watch(&self, group: &mut Group, mut part: Part, sent: SystemTime) {
        let at = (group.id, group.parts.len());
        let task = follow(self.me.clone(), at, sent, Instant::now());
        part.task = Some(tokio::spawn(task).abort_handle());
        group.parts.push(part);
    }

    /// Do `f` with one part of a group, if it is still there.
    fn with_part<T>(&self, (id, at): (u64, usize), f: impl FnOnce(&mut Part) -> T) -> Option<T> {
        let mut now = self.now();
        let group = now.groups.iter_mut().find(|g| g.id == id)?;
        group.parts.get_mut(at).map(f)
    }

    /// The files of `watch` as the tracker of `at` begins with them.
    fn begin(&self, at: (u64, usize), watch: &mut FolderWatch, sent: SystemTime, began: Instant) {
        let mut there = std::mem::take(&mut watch.there);
        let mut now = self.now();
        // One of another task is not this one's.
        let trackers = now.groups.iter().filter(|g| g.id != at.0);
        let others: Vec<&Tracker> = trackers
            .flat_map(|g| g.parts.iter().filter_map(|p| p.tracker.as_ref()))
            .collect();
        for seen in there.iter_mut() {
            if others.iter().any(|t| t.owns(&seen.path)) {
                seen.made = SystemTime::UNIX_EPOCH;
            }
        }
        let group = now.groups.iter_mut().find(|g| g.id == at.0);
        if let Some(part) = group.and_then(|g| g.parts.get_mut(at.1)) {
            there.retain(|s| part.place.admits(&s.path));
            part.begin(Tracker::new(part.kind, self.rules, &there, sent, began));
        }
    }

    /// One part is over; with the last one its group is.
    fn part_over(&self, at: (u64, usize), ended: Ended) {
        tracing::info!(
            "a {:?} is over: {:?}, {} files",
            ended.kind,
            ended.how,
            ended.files.len()
        );
        let all = {
            let mut now = self.now();
            let Some(group) = now.groups.iter_mut().find(|g| g.id == at.0) else {
                return;
            };
            if let Some(part) = group.parts.get_mut(at.1) {
                part.ended = Some(ended);
            }
            group.merged()
        };
        if let Some(all) = all {
            self.group_over(at.0, all);
        }
    }
}

/// Watch one part's folders until it is over. It holds nothing alive, and ends
/// with its part.
async fn follow(transfers: Weak<Transfers>, at: (u64, usize), sent: SystemTime, began: Instant) {
    let nothing = |kind| Ended {
        how: How::Nothing,
        kind,
        files: vec![],
        lost: 0,
    };
    let Some((host, place, kind, poke)) = transfers.upgrade().and_then(|t| {
        t.with_part(at, |p| (p.place.clone(), p.kind, p.poke.clone()))
            .map(|(place, kind, poke)| (t.host.clone(), place, kind, poke))
    }) else {
        return;
    };
    let folders = place.folders.clone();
    let watcher = host.watcher.clone();
    // Listing a folder may take a moment (a slow drive).
    let watch = tokio::task::spawn_blocking(move || watcher.watch(&folders)).await;
    let mut watch = match watch {
        Ok(Ok(watch)) => watch,
        failed => {
            tracing::warn!("a download is not followed: {:?}", failed.map(|w| w.err()));
            if let Some(t) = transfers.upgrade() {
                t.part_over(at, nothing(kind));
            }
            return;
        }
    };
    match transfers.upgrade() {
        Some(t) => t.begin(at, &mut watch, sent, began),
        None => return,
    }
    let mut hears = true;
    loop {
        let free = place
            .folders
            .first()
            .and_then(|f| host.watcher.free_space(f));
        let Some(t) = transfers.upgrade() else {
            return;
        };
        let looked = t.with_part(at, |part| {
            let tracker = part.tracker.as_mut()?;
            let state = tracker.check(Instant::now(), free);
            Some((state, tracker.next_check()))
        });
        let Some(Some((state, next))) = looked else {
            return;
        };
        if let State::Over(ended) = state {
            drop(watch);
            t.part_over(at, ended);
            return;
        }
        drop(t);
        let due = async {
            match next {
                Some(at) => tokio::time::sleep_until(at.into()).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            event = watch.events.recv(), if hears => {
                let Some(event) = event else {
                    // The folder went away: what is known decides.
                    hears = false;
                    continue;
                };
                let mut events = place.admitted(event);
                while let Ok(more) = watch.events.try_recv() {
                    events.extend(place.admitted(more));
                }
                let now = Instant::now();
                let Some(t) = transfers.upgrade() else { return };
                t.with_part(at, |part| {
                    if let Some(tracker) = &mut part.tracker {
                        events.iter().for_each(|e| tracker.on(e, now));
                    }
                });
            }
            () = poke.notified() => {}
            () = due => {}
        }
    }
}
