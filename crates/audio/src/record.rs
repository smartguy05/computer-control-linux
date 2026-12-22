//! Record one spoken utterance using the VAD.

use crate::vad::{Vad, VadConfig, VadEvent};
use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

/// About when the end of the frame just taken was captured: now, less what
/// still waits behind it (`pending` samples of the chunk being read, and the
/// chunks queued, each taken to be `chunk_len` long like the last). A
/// backlog read after a transcription is seconds old: whatever is decided
/// about a frame (was our own sound playing then?) is decided for that
/// instant, not for now.
fn captured(
    chunks: &UnboundedReceiver<Vec<i16>>,
    chunk_len: usize,
    pending: usize,
    rate: u32,
) -> Instant {
    let behind = chunks.len() * chunk_len + pending;
    let behind = Duration::from_secs_f64(behind as f64 / f64::from(rate.max(1)));
    let now = Instant::now();
    now.checked_sub(behind).unwrap_or(now)
}

/// Read microphone chunks until the user stops talking.
///
/// Keeps ~300 ms of audio from before speech started so first syllables are not cut.
/// Gives up with an error if nobody speaks within `wait_for_speech`.
pub async fn record_utterance(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    wait_for_speech: Duration,
) -> Result<AudioClip> {
    record_utterance_with(chunks, cfg, wait_for_speech, |_, _| {}).await
}

/// [`record_utterance`], calling `on_frame` with every 20 ms frame and what the VAD
/// made of it (used to decide whether the user paused after the wake word).
pub async fn record_utterance_with(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    wait_for_speech: Duration,
    mut on_frame: impl FnMut(&[i16], VadEvent),
) -> Result<AudioClip> {
    record_utterance_noting(
        chunks,
        cfg,
        wait_for_speech,
        |f, e, _| on_frame(f, e),
        |_, _| {},
    )
    .await
}

/// [`record_utterance_with`], also calling `on_pause` with each pause inside
/// the utterance that the speaker went on after ([`Vad::take_pause`], in ms)
/// and about when he went on (the frame's capture, [`captured`]): numbers
/// for learning his pace. `on_frame` is told each frame's capture instant
/// too.
pub async fn record_utterance_noting(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    wait_for_speech: Duration,
    mut on_frame: impl FnMut(&[i16], VadEvent, Instant),
    mut on_pause: impl FnMut(u32, Instant),
) -> Result<AudioClip> {
    let mut vad = Vad::new(cfg);
    let pre_roll = (cfg.sample_rate as usize * 300) / 1000;
    let mut samples: Vec<i16> = Vec::new();
    let deadline = tokio::time::Instant::now() + wait_for_speech;
    let frame = (cfg.sample_rate as usize * 20) / 1000;
    let mut pending: Vec<i16> = Vec::new();
    loop {
        let chunk = if vad.is_speaking() {
            chunks.recv().await
        } else {
            match tokio::time::timeout_at(deadline, chunks.recv()).await {
                Ok(c) => c,
                Err(_) => return Err(CoreError::Audio("no speech heard".into())),
            }
        };
        let Some(chunk) = chunk else {
            return Err(CoreError::Audio("microphone closed".into()));
        };
        let chunk_len = chunk.len();
        pending.extend(chunk);
        while pending.len() >= frame {
            let f: Vec<i16> = pending.drain(..frame).collect();
            samples.extend_from_slice(&f);
            let event = vad.push(&f);
            let at = captured(chunks, chunk_len, pending.len(), cfg.sample_rate);
            on_frame(&f, event, at);
            if let Some(ms) = vad.take_pause() {
                on_pause(ms, at);
            }
            match event {
                VadEvent::SpeechEnd => {
                    let (level, noise) = vad.levels();
                    tracing::debug!(
                        "utterance ended: {:.1} s (max {} s), level {level:.3}, noise {noise:.3}",
                        samples.len() as f32 / cfg.sample_rate.max(1) as f32,
                        cfg.max_ms / 1000
                    );
                    return Ok(AudioClip {
                        samples,
                        sample_rate: cfg.sample_rate,
                    });
                }
                VadEvent::SpeechStart | VadEvent::None => {}
            }
            if !vad.is_speaking() && samples.len() > pre_roll * 2 {
                let excess = samples.len() - pre_roll;
                samples.drain(..excess);
            }
        }
    }
}

/// Did the user go on talking? Looks at the audio that queued up since the last
/// recording ended (while it was being transcribed). If speech started in it, calls
/// `on_resume` and records until they stop; returns everything from the queue on.
/// `None` when the queue holds no speech: nothing more is waited for.
pub async fn record_more(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    on_resume: impl FnOnce(),
) -> Option<Vec<i16>> {
    record_more_noting(chunks, cfg, |_| on_resume(), |_, _| {}).await
}

/// [`record_more`], telling `on_resume` about when the frame that started
/// the speech was captured ([`captured`]: a backlog is older than now), and
/// calling `on_pause` with each pause inside what was said that the speaker
/// went on after (as [`record_utterance_noting`]).
pub async fn record_more_noting(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    on_resume: impl FnOnce(Instant),
    mut on_pause: impl FnMut(u32, Instant),
) -> Option<Vec<i16>> {
    let mut vad = Vad::new(cfg);
    let frame = (cfg.sample_rate as usize * 20) / 1000;
    let mut samples: Vec<i16> = Vec::new();
    let mut pending: Vec<i16> = Vec::new();
    let mut on_resume = Some(on_resume);
    loop {
        let chunk = if vad.is_speaking() {
            chunks.recv().await?
        } else {
            match chunks.try_recv() {
                Ok(c) => c,
                Err(_) => return None,
            }
        };
        let chunk_len = chunk.len();
        pending.extend(chunk);
        while pending.len() >= frame {
            let f: Vec<i16> = pending.drain(..frame).collect();
            samples.extend_from_slice(&f);
            let event = vad.push(&f);
            let at = captured(chunks, chunk_len, pending.len(), cfg.sample_rate);
            if let Some(ms) = vad.take_pause() {
                on_pause(ms, at);
            }
            match event {
                VadEvent::SpeechStart => {
                    if let Some(f) = on_resume.take() {
                        f(at);
                    }
                }
                VadEvent::SpeechEnd => return Some(samples),
                VadEvent::None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud() -> Vec<i16> {
        (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect()
    }

    #[tokio::test]
    async fn speech_that_resumed_meanwhile_is_recorded_too() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        for chunk in vec![vec![0; 320]; 20] {
            tx.send(chunk).unwrap();
        }
        for _ in 0..25 {
            tx.send(loud()).unwrap();
        }
        for chunk in vec![vec![0; 320]; 60] {
            tx.send(chunk).unwrap();
        }
        let mut resumed = false;
        let more = record_more(&mut rx, VadConfig::default(), || resumed = true)
            .await
            .unwrap();
        assert!(resumed);
        // The pause before it is kept, so the words stay apart.
        assert!(more.len() > 45 * 320 && more.contains(&9000));
    }

    #[tokio::test]
    async fn quiet_or_nothing_queued_returns_at_once() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        assert!(
            record_more(&mut rx, VadConfig::default(), || {})
                .await
                .is_none()
        );
        for chunk in vec![vec![0; 320]; 30] {
            tx.send(chunk).unwrap();
        }
        // Would hang here if it waited for more audio.
        assert!(
            record_more(&mut rx, VadConfig::default(), || {})
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn records_until_silence() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        for _ in 0..50 {
            tx.send(vec![0; 320]).unwrap();
        }
        for _ in 0..25 {
            tx.send(loud.clone()).unwrap();
        }
        for _ in 0..60 {
            tx.send(vec![0; 320]).unwrap();
        }
        let clip = record_utterance(&mut rx, VadConfig::default(), Duration::from_secs(1))
            .await
            .unwrap();
        assert!(
            clip.seconds() > 0.5 && clip.seconds() < 2.5,
            "{}",
            clip.seconds()
        );
        assert!(clip.samples.contains(&9000));
    }

    #[tokio::test]
    async fn the_hook_sees_every_frame_and_the_speech_start() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        for _ in 0..10 {
            tx.send(vec![0; 320]).unwrap();
        }
        for _ in 0..25 {
            tx.send(loud.clone()).unwrap();
        }
        for _ in 0..60 {
            tx.send(vec![0; 320]).unwrap();
        }
        let (mut frames, mut starts) = (0, 0);
        record_utterance_with(
            &mut rx,
            VadConfig::default(),
            Duration::from_secs(1),
            |f, e| {
                assert_eq!(f.len(), 320);
                frames += 1;
                starts += usize::from(e == VadEvent::SpeechStart);
            },
        )
        .await
        .unwrap();
        assert_eq!(starts, 1);
        assert!(frames > 35, "{frames}");
    }

    #[tokio::test]
    async fn times_out_without_speech() {
        let (_tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<i16>>();
        assert!(
            record_utterance(&mut rx, VadConfig::default(), Duration::from_millis(50))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn a_pause_he_went_on_after_is_told() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        for _ in 0..30 {
            tx.send(loud()).unwrap();
        }
        // 500 ms of quiet, then more words, then the end.
        for chunk in vec![vec![0; 320]; 25] {
            tx.send(chunk).unwrap();
        }
        for _ in 0..20 {
            tx.send(loud()).unwrap();
        }
        for chunk in vec![vec![0; 320]; 60] {
            tx.send(chunk).unwrap();
        }
        let mut pauses = Vec::new();
        record_utterance_noting(
            &mut rx,
            VadConfig::default(),
            Duration::from_secs(1),
            |_, _, _| {},
            |ms, _| pauses.push(ms),
        )
        .await
        .unwrap();
        assert_eq!(pauses, [500]);
    }

    #[tokio::test]
    async fn a_pause_in_a_backlog_is_told_when_it_was_captured() {
        // Read after a transcription: what queued is seconds old, and so is
        // the moment he went on.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        for _ in 0..30 {
            tx.send(loud()).unwrap();
        }
        for chunk in vec![vec![0; 320]; 25] {
            tx.send(chunk).unwrap();
        }
        for _ in 0..20 {
            tx.send(loud()).unwrap();
        }
        // The end, and 2 s more queued behind it.
        for chunk in vec![vec![0; 320]; 160] {
            tx.send(chunk).unwrap();
        }
        let now = Instant::now();
        let mut went_on = Vec::new();
        record_utterance_noting(
            &mut rx,
            VadConfig::default(),
            Duration::from_secs(1),
            |_, _, _| {},
            |_, at| went_on.push(at),
        )
        .await
        .unwrap();
        // Behind the first word after the pause: 19 loud chunks and 160
        // quiet ones, 3.58 s.
        let ago = now.saturating_duration_since(went_on[0]);
        assert!(
            (3500..=3650).contains(&ago.as_millis()),
            "{ago:?} before now"
        );
        let mut resumed = None;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        for chunk in vec![vec![0; 320]; 20] {
            tx.send(chunk).unwrap();
        }
        for _ in 0..25 {
            tx.send(loud()).unwrap();
        }
        for chunk in vec![vec![0; 320]; 100] {
            tx.send(chunk).unwrap();
        }
        let now = Instant::now();
        record_more_noting(
            &mut rx,
            VadConfig::default(),
            |at| resumed = Some(at),
            |_, _| {},
        )
        .await
        .unwrap();
        let ago = now.saturating_duration_since(resumed.expect("resumed"));
        assert!(ago >= Duration::from_secs(2), "{ago:?} before now");
    }
}
