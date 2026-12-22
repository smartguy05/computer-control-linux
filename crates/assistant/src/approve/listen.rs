//! Listening for one spoken answer on a microphone subscription ([`listen_on`]),
//! the order that keeps the timing rule (SPEC §4.4 rule 3):
//!
//! 1. The caller subscribes **before** the waiting tone plays, so the tone's
//!    echo and anything said while the assistant spoke are in the queue.
//! 2. Wait for the tone to finish playing.
//! 3. The window opens at that moment + [`GUARD`](super::window::GUARD):
//!    everything queued or captured before then is drained and thrown away
//!    ([`discard_until`]).
//! 4. Only then record one answer ([`record::answer`](super::record::answer):
//!    its speech must start after a short quiet in the window) and transcribe
//!    it.
//!
//! `Voice::approval_answer` runs this over the `MicHub`, the speaker and
//! whisper; the tests run it over a channel with a paused clock.

use super::hearing::Heard;
use super::record;
use super::window::{discard_until, opens_at};
use cc_audio::VadConfig;
use cc_core::traits::AudioClip;
use std::future::Future;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Duration, Instant};

/// Listen on `rx` (subscribed before the tone started) for one answer, as the
/// module docs say. `tone` resolves when the waiting tone has finished
/// playing; `speaking()` is true while the assistant talks again; `transcribe`
/// turns the recorded answer into its raw transcript.
pub async fn listen_on<T>(
    rx: &mut UnboundedReceiver<Vec<i16>>,
    tone: impl Future<Output = ()>,
    vad: VadConfig,
    window: Duration,
    speaking: impl Fn() -> bool,
    transcribe: impl FnOnce(AudioClip) -> T,
) -> Heard
where
    T: Future<Output = Result<String, String>>,
{
    tone.await;
    let opens = opens_at(Instant::now());
    let thrown = discard_until(rx, opens).await;
    tracing::debug!("spoken approval: dropped {thrown} chunks from before the window");
    let clip = match record::answer(rx, vad, window, speaking).await {
        Ok(Some(clip)) => clip,
        Ok(None) => return Heard::Nothing,
        Err(e) => return Heard::Failed(e),
    };
    match transcribe(clip).await {
        Ok(text) => Heard::Said(text),
        Err(e) => Heard::Failed(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio::sync::mpsc;

    /// The tone plays for 800 ms from the start; the window opens at 1100 ms.
    const TONE_MS: u64 = 800;

    fn loud() -> Vec<i16> {
        (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect()
    }

    fn vad() -> VadConfig {
        VadConfig {
            silence_ms: 300,
            ..VadConfig::default()
        }
    }

    /// A microphone giving a 20 ms chunk every 20 ms from the start (already
    /// subscribed), loud inside `loud_ms`, for 6 s.
    fn microphone(start: Instant, loud_ms: &[(u64, u64)]) -> mpsc::UnboundedReceiver<Vec<i16>> {
        let (tx, rx) = mpsc::unbounded_channel();
        let loud_ms = loud_ms.to_vec();
        tokio::spawn(async move {
            for ms in (0..6000).step_by(20) {
                tokio::time::sleep_until(start + Duration::from_millis(ms)).await;
                let speech = loud_ms.iter().any(|&(a, b)| (a..b).contains(&ms));
                let chunk = if speech { loud() } else { vec![0; 320] };
                if tx.send(chunk).is_err() {
                    return;
                }
            }
            // Keep the microphone open until the test is done.
            std::future::pending::<()>().await;
        });
        rx
    }

    /// Listen as `Voice::approval_answer` does, with a tone of `TONE_MS` and a
    /// 3 s window; the transcript says when the clip's speech began.
    async fn heard(loud_ms: &[(u64, u64)]) -> (Heard, Option<usize>) {
        let start = Instant::now();
        let mut rx = microphone(start, loud_ms);
        let clip_len = Mutex::new(None);
        let tone = tokio::time::sleep_until(start + Duration::from_millis(TONE_MS));
        let h = listen_on(
            &mut rx,
            tone,
            vad(),
            Duration::from_secs(3),
            || false,
            |clip| {
                *clip_len.lock().unwrap() = Some(clip.samples.len());
                async { Ok::<_, String>("yes".to_string()) }
            },
        )
        .await;
        (h, clip_len.into_inner().unwrap())
    }

    #[tokio::test(start_paused = true)]
    async fn speech_during_the_tone_is_never_an_answer() {
        // Quiet, then a 300 ms burst while the tone still plays (its echo, or
        // the TV): a full utterance, but before the window.
        let (h, clip) = heard(&[(450, 750)]).await;
        assert_eq!(h, Heard::Nothing, "{clip:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn speech_in_the_guard_after_the_tone_is_never_an_answer() {
        let (h, _) = heard(&[(900, 1100)]).await;
        assert_eq!(h, Heard::Nothing);
    }

    #[tokio::test(start_paused = true)]
    async fn the_end_of_the_question_still_sounding_is_never_an_answer() {
        // The speaker still plays the question's last words ("…yes, buy
        // it") after its queue drained: `speaking()` is the speaker's own
        // signal, so they are dropped, and what runs on into the window
        // began before it: never a yes.
        let start = Instant::now();
        let mut rx = microphone(start, &[(700, 1300)]);
        let tone = tokio::time::sleep_until(start + Duration::from_millis(TONE_MS));
        let still = start + Duration::from_millis(1200);
        let h = listen_on(
            &mut rx,
            tone,
            vad(),
            Duration::from_secs(3),
            || Instant::now() < still,
            |_| async { Ok::<_, String>("yes, buy it".to_string()) },
        )
        .await;
        assert_eq!(h, Heard::Nothing);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_in_the_open_window_is_heard() {
        let (h, clip) = heard(&[(1400, 1800)]).await;
        assert_eq!(h, Heard::Said("yes".into()));
        assert!(clip.is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn the_window_closes_after_its_time() {
        let started = Instant::now();
        let (h, _) = heard(&[(4500, 5000)]).await;
        assert_eq!(h, Heard::Nothing, "began after the 3 s window");
        assert_eq!(
            started.elapsed(),
            Duration::from_millis(TONE_MS) + super::super::window::GUARD + Duration::from_secs(3)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_transcription_is_a_failure() {
        let start = Instant::now();
        let mut rx = microphone(start, &[(1400, 1800)]);
        let h = listen_on(
            &mut rx,
            async {},
            vad(),
            Duration::from_secs(3),
            || false,
            |_| async { Err::<String, _>("whisper failed".to_string()) },
        )
        .await;
        assert_eq!(h, Heard::Failed("whisper failed".into()));
    }
}
