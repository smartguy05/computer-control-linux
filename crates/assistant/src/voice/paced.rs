//! The voice's side of learning his pace (`voice.adapt_pauses`, `pace.rs`
//! decides): the pauses he went on talking after are noted, kept in
//! `pace.json` in the data folder when the session gives a store, and
//! lengthen the trailing silence that ends a recording for him.

use super::Voice;
use super::pace::Pace;
use cc_audio::{Vad, VadConfig, VadEvent};
use cc_core::store_file::StoreFile;
use std::sync::Arc;
use std::time::Instant;

impl Voice {
    /// Keep his pace in `store`: read now, and each pause learnt is added to
    /// it. Nothing happens without `voice.adapt_pauses`.
    pub fn keep_pace(&self, store: StoreFile<Pace>) {
        if !self.cfg.voice.adapt_pauses {
            return;
        }
        *self.pace.lock().unwrap() = store.get();
        let _ = self.pace_store.set(Arc::new(store));
    }

    /// He went on talking after a pause of `ms` (a number only: no audio, no
    /// words), at `at` (when that frame was captured: a backlog's is seconds
    /// old). With `voice.adapt_pauses` it is learnt, unless our own sound
    /// played or still echoed then (`own.rs`): then what ended the pause was
    /// the listening tock or a line of ours, not him.
    pub(super) fn learn_pause(&self, ms: u32, at: Instant) {
        if !self.cfg.voice.adapt_pauses {
            return;
        }
        if self.heard_itself_at(at) {
            tracing::debug!("pace: not learnt, our own sound ended the pause");
            return;
        }
        self.pace.lock().unwrap().heard(ms);
        tracing::debug!("pace: he went on after a pause of {ms} ms");
        let Some(store) = self.pace_store.get().cloned() else {
            return;
        };
        // Off the listening path: a file write may wait on a virus scanner.
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn_blocking(move || {
                if let Err(e) = store.update(|p| p.heard(ms)) {
                    tracing::warn!("pace: could not keep it ({e})");
                }
            });
        }
    }

    /// The trailing silence that ends a recording: `voice.silence_ms`, or
    /// with `voice.adapt_pauses` the one his pace asks for.
    pub(super) fn silence_ms(&self) -> u32 {
        let configured = self.cfg.voice.silence_ms;
        if self.cfg.voice.adapt_pauses {
            self.pace.lock().unwrap().silence_ms(configured)
        } else {
            configured
        }
    }
}

/// How long `samples` stay quiet before speech starts in them (ms), by a
/// detector set as `cfg`; `None` when no speech starts.
pub(super) fn lead_in_ms(samples: &[i16], cfg: VadConfig) -> Option<u32> {
    let frame = (cfg.sample_rate as usize / 50).max(1);
    let mut vad = Vad::new(cfg);
    let mut ms = 0u32;
    for f in samples.chunks(frame) {
        ms += (f.len() as u64 * 1000 / u64::from(cfg.sample_rate.max(1))) as u32;
        if vad.push(f) == VadEvent::SpeechStart {
            // It starts once `min_speech_ms` of speech was heard.
            return Some(ms.saturating_sub(cfg.min_speech_ms));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud(frames: usize) -> Vec<i16> {
        (0..320 * frames)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect()
    }

    #[test]
    fn the_quiet_before_speech_is_measured() {
        let mut samples = vec![0; 320 * 20];
        samples.extend(loud(30));
        let ms = lead_in_ms(&samples, VadConfig::default()).expect("speech");
        assert!((380..=420).contains(&ms), "{ms}");
        assert_eq!(lead_in_ms(&vec![0; 320 * 50], VadConfig::default()), None);
    }

    fn voice(adapt: bool) -> Arc<Voice> {
        let mut cfg = cc_core::config::Config::default();
        cfg.voice.output_device = "no such speaker (test)".into();
        cfg.voice.adapt_pauses = adapt;
        Voice::new(
            &cfg,
            async_channel::unbounded().0,
            Arc::new(crate::NoSecrets),
        )
    }

    #[tokio::test]
    async fn learnt_pauses_are_kept_as_numbers_and_read_back() {
        use cc_core::store_file::Format;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pace.json");
        let v = voice(true);
        v.keep_pace(StoreFile::new(&path, Format::Json));
        v.learn_pause(1200, Instant::now());
        let mut text = String::new();
        for _ in 0..100 {
            text = std::fs::read_to_string(&path).unwrap_or_default();
            if text.contains("1200") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let kept: Pace = serde_json::from_str(&text).expect("written");
        assert_eq!(kept.len(), 1);
        // The next session starts from it.
        let again = voice(true);
        again.keep_pace(StoreFile::new(&path, Format::Json));
        assert_eq!(again.pace.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_pause_ended_by_our_own_sound_is_never_learnt() {
        // The listening tock (or a line) played into his pause: the voice
        // detector heard our sound, not him going on.
        let v = voice(true);
        v.own
            .lock()
            .unwrap()
            .cue(std::time::Instant::now() + std::time::Duration::from_millis(200));
        v.learn_pause(600, Instant::now());
        assert!(v.pace.lock().unwrap().is_empty(), "a cue's echo");
        v.talking.store(true, std::sync::atomic::Ordering::SeqCst);
        *v.own.lock().unwrap() = Default::default();
        v.learn_pause(700, Instant::now());
        assert!(v.pace.lock().unwrap().is_empty(), "our own line");
        v.talking.store(false, std::sync::atomic::Ordering::SeqCst);
        v.learn_pause(800, Instant::now());
        assert_eq!(v.pace.lock().unwrap().len(), 1, "his own pause counts");
    }

    fn ago(ms: u64) -> Instant {
        Instant::now() - std::time::Duration::from_millis(ms)
    }

    #[test]
    fn a_pause_is_judged_for_when_he_went_on_not_when_it_is_read() {
        // A backlog read after a transcription: a cue played into his pause
        // 2 s ago and is long over, but it ended that pause.
        let v = voice(true);
        v.own.lock().unwrap().cue_from(ago(2000), ago(1900));
        v.learn_pause(600, ago(1950));
        assert!(v.pace.lock().unwrap().is_empty(), "our cue ended it");
        // He went on 1 s ago; a line of ours began only after that.
        let v = voice(true);
        v.own.lock().unwrap().began_at(ago(300));
        v.talking.store(true, std::sync::atomic::Ordering::SeqCst);
        v.learn_pause(700, ago(1000));
        assert_eq!(v.pace.lock().unwrap().len(), 1, "his own pause counts");
    }

    #[tokio::test]
    async fn without_adapt_pauses_nothing_is_read_or_written() {
        use cc_core::store_file::Format;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pace.json");
        let v = voice(false);
        v.keep_pace(StoreFile::new(&path, Format::Json));
        v.learn_pause(1200, Instant::now());
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(!path.exists());
        assert!(v.pace.lock().unwrap().is_empty());
    }
}
