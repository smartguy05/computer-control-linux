//! Recording one spoken answer once the window is open ([`answer`]). Only an
//! utterance whose speech starts inside the window, after a short quiet
//! ([`Onset`]), counts. Speech already going on when the window opens (the
//! assistant's echo, a TV), or anything heard while the assistant is speaking
//! again (narration), is thrown away.

use super::window::Onset;
use cc_audio::{Vad, VadConfig, VadEvent};
use cc_core::traits::AudioClip;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Duration, Instant};

/// Audio kept from just before an answer's speech started (its first sound).
const PRE_ROLL_MS: usize = 300;

/// Read `chunks` (the window has just opened) until one answer has been said:
/// `Ok(Some(clip))`. `Ok(None)` when no answer started within `window`;
/// `Err` when the microphone stopped. While `speaking()` is true (the assistant
/// talks), everything is dropped and an answer must start afresh after it.
pub async fn answer(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    window: Duration,
    speaking: impl Fn() -> bool,
) -> Result<Option<AudioClip>, String> {
    let frame = (cfg.sample_rate as usize / 50).max(1);
    let pre_roll = cfg.sample_rate as usize * PRE_ROLL_MS / 1000;
    let deadline = Instant::now() + window;
    let mut heard = Heard::new(cfg);
    let mut pending: Vec<i16> = Vec::new();
    loop {
        let chunk = if heard.answering() {
            chunks.recv().await
        } else {
            match tokio::time::timeout_at(deadline, chunks.recv()).await {
                Ok(c) => c,
                Err(_) => return Ok(None),
            }
        };
        let Some(chunk) = chunk else {
            return Err("the microphone stopped".into());
        };
        if speaking() {
            heard = Heard::new(cfg);
            pending.clear();
            continue;
        }
        pending.extend(chunk);
        while pending.len() >= frame {
            let f: Vec<i16> = pending.drain(..frame).collect();
            if heard.push(&f, pre_roll) {
                return Ok(Some(AudioClip {
                    samples: std::mem::take(&mut heard.samples),
                    sample_rate: cfg.sample_rate,
                }));
            }
        }
    }
}

/// The state of one listening window, frame by frame.
struct Heard {
    vad: Vad,
    onset: Onset,
    /// An answer may start: [`Onset`] has seen a quiet since the window opened
    /// (or since speech that was already going on ended). A latch, so a short
    /// first sound and a gap ("o-kay", "uh, yes") do not undo it.
    armed: bool,
    /// The VAD heard speech start: `Some(true)` for an answer, `Some(false)`
    /// for speech that was already going on (waited out, then dropped).
    utterance: Option<bool>,
    samples: Vec<i16>,
    min_rms: f32,
}

impl Heard {
    fn new(cfg: VadConfig) -> Self {
        Self {
            vad: Vad::new(cfg),
            onset: Onset::new(),
            armed: false,
            utterance: None,
            samples: Vec::new(),
            min_rms: cfg.min_rms,
        }
    }

    /// Recording an answer now (the window's deadline no longer applies).
    fn answering(&self) -> bool {
        self.utterance == Some(true)
    }

    /// Feed one frame; true when an answer has been said to its end.
    fn push(&mut self, f: &[i16], pre_roll: usize) -> bool {
        let voiced = Vad::rms(f) > self.min_rms;
        self.armed |= self.onset.push(voiced);
        self.samples.extend_from_slice(f);
        match self.vad.push(f) {
            VadEvent::SpeechStart => self.utterance = Some(self.armed),
            VadEvent::SpeechEnd if self.answering() => return true,
            VadEvent::SpeechEnd => {
                tracing::info!(
                    "spoken approval: ignored speech that began before the question ended"
                );
                self.utterance = None;
                // An answer must again follow a quiet.
                self.armed = false;
                self.samples.clear();
            }
            VadEvent::None => {}
        }
        if self.utterance.is_none() && self.samples.len() > pre_roll * 2 {
            let excess = self.samples.len() - pre_roll;
            self.samples.drain(..excess);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::sync::mpsc;

    fn quiet() -> Vec<i16> {
        vec![0; 320]
    }

    fn loud() -> Vec<i16> {
        (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect()
    }

    fn cfg() -> VadConfig {
        VadConfig {
            silence_ms: 300,
            ..VadConfig::default()
        }
    }

    fn send(tx: &mpsc::UnboundedSender<Vec<i16>>, chunk: fn() -> Vec<i16>, n: usize) {
        for _ in 0..n {
            tx.send(chunk()).unwrap();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_after_a_quiet_is_recorded() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        send(&tx, quiet, 10);
        send(&tx, loud, 25);
        send(&tx, quiet, 30);
        let clip = answer(&mut rx, cfg(), Duration::from_secs(5), || false)
            .await
            .unwrap()
            .expect("an answer");
        assert!(clip.samples.contains(&9000));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_with_a_short_first_sound_and_a_gap_is_recorded() {
        // "O-kay": 100 ms, a 60 ms closure, then 300 ms.
        // "Uh, yes": 100 ms, an 80 ms gap, then 400 ms.
        for (first, gap, rest) in [(5, 3, 15), (5, 4, 20)] {
            let (tx, mut rx) = mpsc::unbounded_channel();
            send(&tx, quiet, 10);
            send(&tx, loud, first);
            send(&tx, quiet, gap);
            send(&tx, loud, rest);
            send(&tx, quiet, 30);
            let heard = answer(&mut rx, cfg(), Duration::from_secs(5), || false).await;
            assert!(
                matches!(heard, Ok(Some(_))),
                "{first}/{gap}/{rest}: {heard:?}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn speech_going_on_with_short_gaps_is_still_not_an_answer() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        // The tail of a sentence running into the window, with short gaps.
        send(&tx, loud, 5);
        send(&tx, quiet, 3);
        send(&tx, loud, 15);
        send(&tx, quiet, 30);
        let heard = answer(&mut rx, cfg(), Duration::from_secs(2), || false).await;
        assert!(matches!(heard, Ok(None)), "{heard:?}");
        drop(tx);
    }

    #[tokio::test(start_paused = true)]
    async fn speech_going_on_when_the_window_opens_is_not_an_answer() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        // The tail of the assistant's sentence (or a TV) runs into the window.
        send(&tx, loud, 25);
        send(&tx, quiet, 30);
        let heard = answer(&mut rx, cfg(), Duration::from_secs(2), || false).await;
        assert!(matches!(heard, Ok(None)), "it times out with no answer");
        drop(tx);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_after_speech_that_was_going_on_still_counts() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        send(&tx, loud, 25);
        send(&tx, quiet, 30);
        send(&tx, loud, 25);
        send(&tx, quiet, 30);
        let heard = answer(&mut rx, cfg(), Duration::from_secs(5), || false).await;
        assert!(matches!(heard, Ok(Some(_))), "{heard:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_heard_while_the_assistant_speaks_counts() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        send(&tx, quiet, 10);
        send(&tx, loud, 25);
        send(&tx, quiet, 30);
        let talking = AtomicBool::new(true);
        let heard = answer(&mut rx, cfg(), Duration::from_secs(2), || {
            talking.load(Ordering::SeqCst)
        })
        .await;
        assert!(matches!(heard, Ok(None)));
        talking.store(false, Ordering::SeqCst);
        drop(tx);
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_microphone_is_an_error_and_silence_times_out() {
        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<i16>>();
        drop(tx);
        assert!(
            answer(&mut rx, cfg(), Duration::from_secs(2), || false)
                .await
                .is_err()
        );
        let (tx, mut rx) = mpsc::unbounded_channel();
        send(&tx, quiet, 50);
        let started = Instant::now();
        let heard = answer(&mut rx, cfg(), Duration::from_secs(2), || false).await;
        assert!(matches!(heard, Ok(None)));
        assert_eq!(started.elapsed(), Duration::from_secs(2));
    }
}
