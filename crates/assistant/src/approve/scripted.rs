//! [`ScriptedHearing`]: a [`Hearing`] for tests, with no audio device. Each
//! `listen` takes the next scripted [`Heard`]; when the script runs out it hears
//! nothing, or (made with [`ScriptedHearing::held`]) waits until the test calls
//! [`ScriptedHearing::release`]. It records every line said, how often it
//! listened, whether it is listening now (a dropped `listen` counts as stopped)
//! and, given a [`Floor`], whether the floor was open while it listened.

use super::floor::Floor;
use super::hearing::{Heard, Hearing};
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
    said: Mutex<Vec<String>>,
    listens: AtomicUsize,
    listening: AtomicUsize,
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
            said: Mutex::new(Vec::new()),
            listens: AtomicUsize::new(0),
            listening: AtomicUsize::new(0),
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
    async fn say(&self, line: &str) -> bool {
        if self.speaker {
            self.said.lock().unwrap().push(line.to_string());
        }
        self.speaker
    }

    async fn listen(&self, _window: Duration) -> Heard {
        self.listens.fetch_add(1, Ordering::SeqCst);
        self.listening.fetch_add(1, Ordering::SeqCst);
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
