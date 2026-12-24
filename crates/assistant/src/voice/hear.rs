//! Turning a recording into text, and deciding when the user has finished: they may
//! go on talking while it is transcribed, or pause to think (see `turn.rs`).

use super::paced::lead_in_ms;
use super::{Voice, gate, turn};
use crate::VoiceState;
use cc_audio::{Vad, VadEvent, record_more_noting, record_utterance_noting};
use cc_core::config::TurnCheck;
use cc_core::traits::AudioClip;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// Most times a command is extended because the user went on talking.
const MAX_EXTRA: usize = 3;

/// Most transcriptions of one command (going on talking and thinking pauses).
const MAX_ROUNDS: usize = 8;

/// Going on talking must be at least this loud, compared with how loud the command
/// usually was (its median frame): the user at the microphone, not a video or
/// people elsewhere in the room, who are a third as loud or less.
const SAME_SPEAKER: f32 = 0.35;

impl Voice {
    /// Turn a recording into text. Transcribing takes a moment, and the audio keeps
    /// queueing meanwhile: if the user went on talking ("…to Japan. Oh, and in
    /// April"), that is recorded too and the whole thing is transcribed again. If
    /// they may have stopped mid-thought ("open my email and…"), it listens a
    /// while longer for the rest: graded by the turn check (`turn::wait`).
    pub(super) async fn hear(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        mut clip: AudioClip,
    ) -> cc_core::Result<String> {
        let mut vad = self.vad_config();
        let level = Vad::typical_level(&clip.samples, clip.sample_rate, vad.min_rms);
        vad.min_rms = vad.min_rms.max(level * SAME_SPEAKER);
        let longest = self.cfg.voice.max_command_secs as f32;
        let mut extra = 0;
        // About when he last stopped talking: the recording just ended.
        let mut ended = Instant::now();
        let learn = |ms: u32, at: Instant| self.learn_pause(ms, at);
        // Speech reported started at a frame captured at `at` began
        // `min_speech_ms` before it.
        let began = |at: Instant| {
            at.checked_sub(Duration::from_millis(vad.min_speech_ms.into()))
                .unwrap_or(at)
        };
        for round in 1.. {
            self.state(VoiceState::Thinking);
            let started = Instant::now();
            let (text, engine) = self.stt.transcribe_by(&clip).await?;
            // The first round after the last end of speech counts (`TurnClock`).
            self.clock.transcribed(engine, started.elapsed());
            if round == MAX_ROUNDS || clip.seconds() >= longest {
                return Ok(text);
            }
            if extra < MAX_EXTRA {
                let mut resumed_at = None;
                let resumed = |at| {
                    resumed_at = Some(began(at));
                    self.state(VoiceState::Listening);
                };
                let listening = Instant::now();
                let more = record_more_noting(rx, vad, resumed, learn).await;
                if let Some(more) = more {
                    self.clock.listened_more(listening.elapsed());
                    self.clock.speech_ended(Instant::now());
                    tracing::info!("hands-free: the user went on talking");
                    // The queue starts where the recording ended: the
                    // silence that ended it, then the quiet before he went on.
                    if let Some(lead) = lead_in_ms(&more, vad) {
                        let at = resumed_at.unwrap_or_else(Instant::now);
                        self.learn_pause(vad.silence_ms.saturating_add(lead), at);
                    }
                    extra += 1;
                    clip.samples.extend(more);
                    ended = Instant::now();
                    continue;
                }
            }
            let wait = self.more_wait(&text).await;
            if wait.is_zero() {
                return Ok(text);
            }
            tracing::info!(
                "hands-free: that may be unfinished; listening {} ms more",
                wait.as_millis()
            );
            self.state(VoiceState::Listening);
            let listening = Instant::now();
            let mut started_at = None;
            let on_frame = |_: &[i16], e, at| {
                if e == VadEvent::SpeechStart {
                    started_at = Some(began(at));
                }
            };
            let more = record_utterance_noting(rx, vad, wait, on_frame, learn).await;
            let took = listening.elapsed();
            self.clock.listened_more(took);
            self.clock.waited(took.min(wait));
            match more {
                Ok(more) => {
                    let now = Instant::now();
                    self.clock.speech_ended(now);
                    if let Some(lead) = lead_in_ms(&more.samples, vad) {
                        // When his speech began: its clip ends now.
                        let spoken = Duration::from_secs_f32(more.seconds())
                            .saturating_sub(Duration::from_millis(lead.into()));
                        let quiet = now.saturating_duration_since(ended + spoken);
                        let quiet = u32::try_from(quiet.as_millis()).unwrap_or(u32::MAX);
                        let at = started_at.unwrap_or(now);
                        self.learn_pause(vad.silence_ms.saturating_add(quiet), at);
                    }
                    clip.samples.extend(more.samples);
                    ended = now;
                }
                Err(_) => return Ok(text),
            }
        }
        unreachable!("the loop returns")
    }

    /// How much longer to listen after `text` (zero: it is finished). With
    /// `voice.turn_check` on (or `if_key`, even with no key to ask with):
    /// words that plainly trail on wait the full thinking pause, told here
    /// with no network call (`turn::trails_on`); with a check to ask, others
    /// wait as doubtful as its answer (`turn::wait`); a failed check, or none,
    /// waits nothing. Words the app acts on by itself ("stop that") are whole as
    /// they are.
    async fn more_wait(&self, text: &str) -> Duration {
        let checked = self.judge.is_some() || self.cfg.voice.turn_check != TurnCheck::Off;
        if !checked || gate::is_noise(text) {
            return Duration::ZERO;
        }
        if self.is_control(text) {
            tracing::info!("turn check: a control phrase; not asked");
            return Duration::ZERO;
        }
        let thinking = Duration::from_millis(self.cfg.voice.thinking_pause_ms.into());
        if turn::trails_on(text) {
            tracing::info!("turn check: trails on; not asked");
            return thinking;
        }
        let Some(judge) = &self.judge else {
            return Duration::ZERO;
        };
        let started = Instant::now();
        let score = turn::score(judge.as_ref(), text, turn::TIMEOUT).await;
        let took = started.elapsed();
        tracing::info!("voice timing: turn check {} ms", took.as_millis());
        self.clock.turn_checked(took);
        turn::wait(score, turn::Bars::of(&self.cfg.voice), thinking)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::config::{Config, VoiceMode};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    /// Hands-free voice without a speaker, so nothing plays and no device is needed.
    fn voice(change: impl FnOnce(&mut Config)) -> Arc<Voice> {
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Pipeline;
        cfg.voice.wake = true;
        cfg.voice.output_device = "no such speaker (test)".into();
        change(&mut cfg);
        Voice::new(
            &cfg,
            async_channel::unbounded().0,
            Arc::new(crate::NoSecrets),
        )
    }

    /// Hears one more word in every recording it is given: "one", "one two", …
    struct Counting(std::sync::atomic::AtomicUsize);

    #[async_trait::async_trait]
    impl cc_core::traits::SpeechToText for Counting {
        async fn transcribe(&self, clip: &AudioClip) -> cc_core::Result<String> {
            let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
            Ok(format!("pass {n}, {:.1} s", clip.seconds()))
        }
    }

    #[tokio::test]
    async fn talking_on_during_transcription_is_part_of_the_command() {
        let mut v = voice(|_| {});
        Arc::get_mut(&mut v).unwrap().stt = Arc::new(Counting(Default::default()));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        // Queued while the first part was transcribed: a pause, a second of speech, quiet.
        for chunk in vec![vec![0; 320]; 10] {
            tx.send(chunk).unwrap();
        }
        for _ in 0..50 {
            tx.send(loud.clone()).unwrap();
        }
        for chunk in vec![vec![0; 320]; 100] {
            tx.send(chunk).unwrap();
        }
        let first = AudioClip {
            samples: loud.repeat(50),
            sample_rate: 16_000,
        };
        let text = v.hear(&mut rx, first).await.unwrap();
        // Transcribed twice, the second time with both parts (1 s + over 2 s).
        assert!(text.starts_with("pass 2"), "{text}");
        let secs: f32 = text
            .split(", ")
            .nth(1)
            .unwrap()
            .trim_end_matches(" s")
            .parse()
            .unwrap();
        assert!(secs > 2.5, "{text}");
    }

    #[tokio::test]
    async fn quieter_talk_in_the_room_is_not_the_user_going_on() {
        let mut v = voice(|_| {});
        Arc::get_mut(&mut v).unwrap().stt = Arc::new(Counting(Default::default()));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let at = |amp: i16| -> Vec<i16> {
            (0..320)
                .map(|i| if i % 2 == 0 { amp } else { -amp })
                .collect()
        };
        // A video a third as loud as the user, talking without a break.
        for _ in 0..200 {
            tx.send(at(3000)).unwrap();
        }
        let first = AudioClip {
            samples: at(9000).repeat(50),
            sample_rate: 16_000,
        };
        let text = v.hear(&mut rx, first).await.unwrap();
        assert!(text.starts_with("pass 1"), "{text}");
    }

    fn loud() -> Vec<i16> {
        (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect()
    }

    /// A command, then (after `delay_ms`, as if after a thinking pause) a second of
    /// speech and quiet. Returns what was heard with the judge's answer `finished`.
    async fn after_a_pause(finished: Option<Option<f32>>, delay_ms: u64) -> String {
        after_a_pause_at(finished, delay_ms, 9000).await
    }

    /// [`after_a_pause`] with the rest spoken at amplitude `amp` (the command is 9000).
    async fn after_a_pause_at(finished: Option<Option<f32>>, delay_ms: u64, amp: i16) -> String {
        let mut v = voice(|c| c.voice.thinking_pause_ms = 1000);
        let me = Arc::get_mut(&mut v).unwrap();
        me.stt = Arc::new(Counting(Default::default()));
        me.judge = Some(Arc::new(turn::tests::Fixed(finished)));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            let rest: Vec<i16> = (0..320)
                .map(|i| if i % 2 == 0 { amp } else { -amp })
                .collect();
            for _ in 0..50 {
                let _ = tx.send(rest.clone());
            }
            for chunk in vec![vec![0; 320]; 100] {
                let _ = tx.send(chunk);
            }
            // Keep the microphone open until the test is over.
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let first = AudioClip {
            samples: loud().repeat(50),
            sample_rate: 16_000,
        };
        v.hear(&mut rx, first).await.unwrap()
    }

    #[tokio::test]
    async fn an_unfinished_thought_waits_for_the_rest() {
        let text = after_a_pause(Some(Some(0.1)), 300).await;
        assert!(text.starts_with("pass 2"), "{text}");
    }

    #[tokio::test]
    async fn the_rest_said_more_quietly_is_still_joined() {
        // Regression (2026-12-21): "…site on" [pause] "Discord on the right
        // monitor" was dropped because the rest had to be half as loud as the
        // loudest part of the command.
        let text = after_a_pause_at(Some(Some(0.1)), 300, 3600).await;
        assert!(text.starts_with("pass 2"), "{text}");
    }

    #[tokio::test]
    async fn a_finished_request_is_taken_at_once() {
        let text = after_a_pause(Some(Some(0.9)), 300).await;
        assert!(text.starts_with("pass 1"), "{text}");
    }

    #[tokio::test]
    async fn a_failing_check_falls_back_to_the_pause_rule() {
        let text = after_a_pause(None, 300).await;
        assert!(text.starts_with("pass 1"), "{text}");
    }

    #[tokio::test]
    async fn the_clock_hears_the_first_round_apart_from_the_listening_after_it() {
        let mut v = voice(|c| c.voice.thinking_pause_ms = 1000);
        let me = Arc::get_mut(&mut v).unwrap();
        me.stt = Arc::new(Counting(Default::default()));
        me.judge = Some(Arc::new(turn::tests::Fixed(Some(Some(0.1)))));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            for _ in 0..50 {
                let _ = tx.send(loud());
            }
            for chunk in vec![vec![0; 320]; 100] {
                let _ = tx.send(chunk);
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let first = AudioClip {
            samples: loud().repeat(50),
            sample_rate: 16_000,
        };
        let clock = v.clock().clone();
        let t0 = Instant::now();
        clock.speech_ended(t0);
        let text = v.hear(&mut rx, first).await.unwrap();
        assert!(text.starts_with("pass 2"), "{text}");
        clock.submitted(Instant::now());
        clock.started(Instant::now());
        let t = clock.finished(Instant::now()).unwrap();
        // The fake engine names none; the chain would say "openai" or "whisper".
        let (engine, first_round) = t.stt.expect("the first round is timed");
        assert_eq!(engine, "stt");
        assert!(first_round < Duration::from_millis(200), "{first_round:?}");
        assert!(t.turn_check.is_some(), "{t:?}");
        // The rest came 300 ms after the pause.
        assert!(
            t.more_listening.unwrap() >= Duration::from_millis(250),
            "{t:?}"
        );
    }

    #[tokio::test]
    async fn a_thinking_pause_still_ends() {
        // Nothing more within `thinking_pause_ms` (1 s): what was said is taken.
        let text = after_a_pause(Some(Some(0.1)), 3000).await;
        assert!(text.starts_with("pass 1"), "{text}");
    }
}

#[cfg(test)]
#[path = "hear_wait_tests.rs"]
mod wait_tests;
