//! [`ScriptedHearing`]: a [`Hearing`] for tests, with no audio device. Each
//! `listen` takes the next scripted [`Heard`]; when the script runs out it hears
//! nothing, or (made with [`ScriptedHearing::held`]) waits until the test calls
//! [`ScriptedHearing::release`]. It records every line said, how often it
//! listened and for how long a window, whether it is listening now (a dropped
//! `listen` counts as stopped) and the most listens at once, and, given a
//! [`Floor`], whether the floor was open while it listened.

use super::floor::Floor;
use super::hearing::{Heard, Hearing, Played};
use async_trait::async_trait;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

/// A scripted voice answerer.
pub struct ScriptedHearing {
    script: Mutex<VecDeque<Heard>>,
    held: Option<tokio::sync::Mutex<mpsc::UnboundedReceiver<Heard>>>,
    release: mpsc::UnboundedSender<Heard>,
    speaker: bool,
    /// How long each line takes to say.
    line: Duration,
    /// How many `say`s from now on are cut off.
    cuts: AtomicUsize,
    says: AtomicUsize,
    said: Mutex<Vec<String>>,
    listens: AtomicUsize,
    listening: AtomicUsize,
    most_listening: AtomicUsize,
    windows: Mutex<Vec<Duration>>,
    stops: AtomicUsize,
    floor: Option<Floor>,
    floor_seen: Mutex<Vec<bool>>,
}

/// Counts a `listen` as running until it returns or is dropped.
struct Listening<'a>(&'a AtomicUsize);

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ScriptedHearing {
    /// Hears `heard`, one per `listen`, then nothing.
    pub fn heard(heard: impl IntoIterator<Item = Heard>) -> Self {
        let (release, _) = mpsc::unbounded_channel();
        Self {
            script: Mutex::new(heard.into_iter().collect()),
            held: None,
            release,
            speaker: true,
            line: Duration::ZERO,
            cuts: AtomicUsize::new(0),
            says: AtomicUsize::new(0),
            said: Mutex::new(Vec::new()),
            listens: AtomicUsize::new(0),
            listening: AtomicUsize::new(0),
            most_listening: AtomicUsize::new(0),
            windows: Mutex::new(Vec::new()),
            stops: AtomicUsize::new(0),
            floor: None,
            floor_seen: Mutex::new(Vec::new()),
        }
    }

    /// Hears each of `answers` said, one per `listen`, then nothing.
    pub fn answers<'a>(answers: impl IntoIterator<Item = &'a str>) -> Self {
        Self::heard(answers.into_iter().map(|a| Heard::Said(a.to_string())))
    }

    /// Hears `answers`, then each further `listen` waits for [`release`].
    ///
    /// [`release`]: ScriptedHearing::release
    pub fn held<'a>(answers: impl IntoIterator<Item = &'a str>) -> Self {
        let (release, rx) = mpsc::unbounded_channel();
        Self {
            held: Some(tokio::sync::Mutex::new(rx)),
            release,
            ..Self::answers(answers)
        }
    }

    /// No speaker: every `say` fails.
    pub fn no_speaker(mut self) -> Self {
        self.speaker = false;
        self
    }

    /// Each line takes `line` to say (real time).
    pub fn speaking_for(mut self, line: Duration) -> Self {
        self.line = line;
        self
    }

    /// The first `n` lines said are cut off (the wake word) before they end.
    pub fn cut_off(self, n: usize) -> Self {
        self.cuts.store(n, Ordering::SeqCst);
        self
    }

    /// Record whether `floor` is open each time it listens.
    pub fn watching(mut self, floor: Floor) -> Self {
        self.floor = Some(floor);
        self
    }

    /// Answer a held `listen` with `heard`.
    pub fn release(&self, heard: Heard) {
        let _ = self.release.send(heard);
    }

    /// Every line said, in order.
    pub fn said(&self) -> Vec<String> {
        self.said.lock().unwrap().clone()
    }

    /// How many times it was asked to say something (played or not).
    pub fn says(&self) -> usize {
        self.says.load(Ordering::SeqCst)
    }

    /// The window of each `listen`, in order.
    pub fn windows(&self) -> Vec<Duration> {
        self.windows.lock().unwrap().clone()
    }

    /// The most `listen` calls that ran at the same time.
    pub fn most_listening(&self) -> usize {
        self.most_listening.load(Ordering::SeqCst)
    }

    /// How many times it listened.
    pub fn listens(&self) -> usize {
        self.listens.load(Ordering::SeqCst)
    }

    /// How many `listen` calls are running now.
    pub fn listening(&self) -> usize {
        self.listening.load(Ordering::SeqCst)
    }

    /// How many times the stopped cue played.
    pub fn stops(&self) -> usize {
        self.stops.load(Ordering::SeqCst)
    }

    /// Whether the floor was open, at each `listen` (with [`watching`]).
    ///
    /// [`watching`]: ScriptedHearing::watching
    pub fn floor_seen(&self) -> Vec<bool> {
        self.floor_seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl Hearing for ScriptedHearing {
    async fn say(&self, line: &str) -> Played {
        self.says.fetch_add(1, Ordering::SeqCst);
        if !self.speaker {
            return Played::Unplayed;
        }
        self.said.lock().unwrap().push(line.to_string());
        if !self.line.is_zero() {
            tokio::time::sleep(self.line).await;
        }
        let cut = self
            .cuts
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok();
        if cut { Played::Cut } else { Played::Whole }
    }

    async fn listen(&self, window: Duration) -> Heard {
        self.listens.fetch_add(1, Ordering::SeqCst);
        self.windows.lock().unwrap().push(window);
        let now = self.listening.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_listening.fetch_max(now, Ordering::SeqCst);
        let _running = Listening(&self.listening);
        if let Some(floor) = &self.floor {
            self.floor_seen.lock().unwrap().push(floor.is_open());
        }
        let next = self.script.lock().unwrap().pop_front();
        if let Some(heard) = next {
            return heard;
        }
        match &self.held {
            Some(rx) => rx.lock().await.recv().await.unwrap_or(Heard::Nothing),
            None => Heard::Nothing,
        }
    }

    fn stopped(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }
}
