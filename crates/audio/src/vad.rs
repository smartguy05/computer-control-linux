//! Energy-based voice-activity detection with an adaptive noise floor.
//! Good enough for push-to-talk / hands-free turns; live APIs use server VAD instead.

/// Tuning knobs.
#[derive(Debug, Clone, Copy)]
pub struct VadConfig {
    pub sample_rate: u32,
    /// Trailing silence that ends an utterance.
    pub silence_ms: u32,
    /// Once the user has talked for `long_after_ms`, a pause must last this long to
    /// end the utterance: people stop to think in the middle of a long request.
    /// Never shorter than `silence_ms`; `0` = the same.
    pub long_silence_ms: u32,
    pub long_after_ms: u32,
    /// Speech needed before we consider the user to be talking.
    pub min_speech_ms: u32,
    /// Safety cap on an utterance (pauses count). Normally trailing silence ends it.
    pub max_ms: u32,
    /// Speech must be this many times louder than the noise floor.
    pub ratio: f32,
    /// Absolute RMS floor (0..1) below which audio is never speech.
    pub min_rms: f32,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            sample_rate: 16_000,
            silence_ms: 900,
            long_silence_ms: 0,
            long_after_ms: 2000,
            min_speech_ms: 200,
            max_ms: 120_000,
            ratio: 3.0,
            min_rms: 0.012,
        }
    }
}

/// Once someone is talking, sound below this share of their level is a pause, not
/// speech: a TV or people across the room must not keep the recording open.
const BACKGROUND: f32 = 0.3;

/// The noise floor a detector starts from (half the default `min_rms`).
const INITIAL_NOISE: f32 = 0.006;

/// While talking, a frame moves the level by at most this many times the level.
const PEAK: f32 = 2.0;

/// How fast audible speech under the bar pulls the level down, per frame.
const SETTLE: f32 = 0.008;

/// Shorter silences inside speech are gaps between words, not pauses.
pub const MIN_PAUSE_MS: u32 = 250;

/// What a frame changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadEvent {
    None,
    SpeechStart,
    /// Utterance finished (trailing silence or max length).
    SpeechEnd,
}

/// Streaming detector. Feed 10–30 ms frames.
#[derive(Debug, Clone)]
pub struct Vad {
    cfg: VadConfig,
    noise: f32,
    speaking: bool,
    /// How loud this speaker is: the mean of the first frames, then a slow average
    /// of their speech in this utterance (peaks capped, quieter speech settles it).
    level: f32,
    speech_ms: u32,
    silence_ms: u32,
    total_ms: u32,
    /// The last pause inside this utterance that speech came back after,
    /// until [`take_pause`](Self::take_pause).
    pause_ms: Option<u32>,
}

impl Vad {
    pub fn new(cfg: VadConfig) -> Self {
        Self {
            cfg,
            // Not from a raised `min_rms` (a continuation must be as loud as the
            // user): speech must also be `ratio` times the noise, and a floor
            // from it would ask for far more than `min_rms`.
            noise: (cfg.min_rms / 2.0).min(INITIAL_NOISE),
            speaking: false,
            level: 0.0,
            speech_ms: 0,
            silence_ms: 0,
            total_ms: 0,
            pause_ms: None,
        }
    }

    /// The speaker's level and the noise floor (RMS, 0..1), for logs.
    pub fn levels(&self) -> (f32, f32) {
        (self.level, self.noise)
    }

    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    /// The pause he just went on talking after, once: how long the silence
    /// inside this utterance lasted (ms) when speech came back after at least
    /// [`MIN_PAUSE_MS`], and only one the short `silence_ms` governs (begun
    /// before `long_after_ms` of talking, unless `long_silence_ms` is no
    /// longer). A pause that ended the utterance is never one (he did not go
    /// on in it), nor a gap between words. For learning his pace
    /// (`voice.adapt_pauses`): numbers only.
    pub fn take_pause(&mut self) -> Option<u32> {
        self.pause_ms.take()
    }

    /// How loud the speech in `samples` is: the average of its loudest quarter of
    /// 20 ms frames (RMS, 0..1).
    pub fn speech_level(samples: &[i16], sample_rate: u32) -> f32 {
        let frame = (sample_rate as usize / 50).max(1);
        let mut rms: Vec<f32> = samples.chunks(frame).map(Self::rms).collect();
        rms.sort_by(|a, b| b.total_cmp(a));
        let top = &rms[..rms.len().div_ceil(4)];
        if top.is_empty() {
            return 0.0;
        }
        top.iter().sum::<f32>() / top.len() as f32
    }

    /// RMS of a PCM16 frame in 0..1.
    /// The median level of the audible frames of `samples`: how loud the speaker
    /// usually is, which a few loud syllables do not move much.
    pub fn typical_level(samples: &[i16], sample_rate: u32, floor: f32) -> f32 {
        let frame = (sample_rate as usize / 50).max(1);
        let mut rms: Vec<f32> = samples
            .chunks(frame)
            .map(Self::rms)
            .filter(|r| *r > floor)
            .collect();
        if rms.is_empty() {
            return 0.0;
        }
        rms.sort_by(f32::total_cmp);
        rms[rms.len() / 2]
    }

    pub fn rms(frame: &[i16]) -> f32 {
        if frame.is_empty() {
            return 0.0;
        }
        let sum: f64 = frame
            .iter()
            .map(|s| (f64::from(*s) / 32768.0).powi(2))
            .sum();
        (sum / frame.len() as f64).sqrt() as f32
    }

    pub fn push(&mut self, frame: &[i16]) -> VadEvent {
        let ms = (frame.len() as u64 * 1000 / u64::from(self.cfg.sample_rate.max(1))) as u32;
        let rms = Self::rms(frame);
        let audible = rms > self.cfg.min_rms && rms > self.noise * self.cfg.ratio;
        let loud = audible && (!self.speaking || rms > self.level * BACKGROUND);
        if loud {
            self.level = if self.speaking {
                // A cough or a hard consonant must not lift the bar for the rest.
                self.level * 0.95 + rms.min(self.level * PEAK) * 0.05
            } else {
                // Before the start: the mean of the first frames, not their peak.
                let n = (self.speech_ms / ms.max(1)) as f32;
                (self.level * n + rms) / (n + 1.0)
            };
        } else if audible && self.speaking {
            // Speech quieter than the bar: the user may have dropped their voice.
            // Ease the level down slowly, slow enough that a TV at a sixth of it
            // still ends the recording.
            self.level += (rms - self.level) * SETTLE;
        }
        if !audible {
            // Track the noise floor only on quiet frames.
            self.noise = self.noise * 0.95 + rms * 0.05;
        }
        if self.speaking {
            self.total_ms += ms;
        }
        match (self.speaking, loud) {
            (false, true) => {
                self.speech_ms += ms;
                if self.speech_ms >= self.cfg.min_speech_ms {
                    self.speaking = true;
                    self.silence_ms = 0;
                    self.total_ms = self.speech_ms;
                    return VadEvent::SpeechStart;
                }
            }
            (false, false) => {
                self.speech_ms = 0;
                self.level = 0.0;
            }
            (true, true) => {
                // Only a pause the short silence governs: after
                // `long_after_ms` of talking a longer one ends the utterance,
                // so such pauses never cut him off.
                let talked = self.total_ms.saturating_sub(ms + self.silence_ms);
                let short_rule = talked < self.cfg.long_after_ms
                    || self.cfg.long_silence_ms <= self.cfg.silence_ms;
                if self.silence_ms >= MIN_PAUSE_MS && short_rule {
                    self.pause_ms = Some(self.silence_ms);
                }
                self.silence_ms = 0;
            }
            (true, false) => self.silence_ms += ms,
        }
        // How long they had talked when this pause began.
        let talked = self.total_ms.saturating_sub(self.silence_ms);
        let pause = if talked >= self.cfg.long_after_ms {
            self.cfg.silence_ms.max(self.cfg.long_silence_ms)
        } else {
            self.cfg.silence_ms
        };
        if self.speaking && (self.silence_ms >= pause || self.total_ms >= self.cfg.max_ms) {
            self.speaking = false;
            self.speech_ms = 0;
            return VadEvent::SpeechEnd;
        }
        VadEvent::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: u32, amp: f32) -> Vec<i16> {
        (0..16 * ms)
            .map(|i| ((i as f32 * 0.3).sin() * amp * 32767.0) as i16)
            .collect()
    }

    #[test]
    fn detects_start_and_end() {
        let mut vad = Vad::new(VadConfig {
            silence_ms: 300,
            ..Default::default()
        });
        let mut events = Vec::new();
        for _ in 0..10 {
            events.push(vad.push(&tone(20, 0.001)));
        }
        for _ in 0..20 {
            events.push(vad.push(&tone(20, 0.3)));
        }
        for _ in 0..20 {
            events.push(vad.push(&tone(20, 0.001)));
        }
        assert_eq!(
            events
                .iter()
                .filter(|e| **e == VadEvent::SpeechStart)
                .count(),
            1
        );
        assert_eq!(
            events.iter().filter(|e| **e == VadEvent::SpeechEnd).count(),
            1
        );
        let start = events
            .iter()
            .position(|e| *e == VadEvent::SpeechStart)
            .unwrap();
        let end = events
            .iter()
            .position(|e| *e == VadEvent::SpeechEnd)
            .unwrap();
        assert!(start < end && end >= 30 + 14);
    }

    /// Whether an utterance of `speech_ms` survives a pause of `pause_ms`.
    fn survives(speech_ms: u32, pause_ms: u32) -> bool {
        let mut vad = Vad::new(VadConfig {
            long_silence_ms: 1600,
            ..Default::default()
        });
        for _ in 0..speech_ms / 20 {
            vad.push(&tone(20, 0.3));
        }
        (0..pause_ms / 20).all(|_| vad.push(&tone(20, 0.001)) != VadEvent::SpeechEnd)
    }

    #[test]
    fn a_long_request_allows_a_longer_pause() {
        // A short command still ends after the usual 900 ms.
        assert!(!survives(1500, 1000));
        // After a few seconds of talking, a thinking pause is fine...
        assert!(survives(4000, 1400));
        // ...but not an endless one.
        assert!(!survives(4000, 1700));
    }

    /// Frames of the default config until `SpeechEnd`, for `speech_ms` of talking in
    /// 4 s stretches with 500 ms breaths between them.
    fn frames_until_end(cfg: VadConfig, speech_ms: u32) -> Option<u32> {
        let mut vad = Vad::new(cfg);
        let mut frame = 0;
        let mut talked = 0;
        while talked < speech_ms {
            for _ in 0..200 {
                frame += 1;
                talked += 20;
                if vad.push(&tone(20, 0.3)) == VadEvent::SpeechEnd {
                    return Some(frame);
                }
            }
            for _ in 0..25 {
                frame += 1;
                if vad.push(&tone(20, 0.001)) == VadEvent::SpeechEnd {
                    return Some(frame);
                }
            }
        }
        None
    }

    #[test]
    fn a_long_request_is_not_capped_at_30s() {
        // A minute of talking with short breaths: still listening.
        assert_eq!(frames_until_end(VadConfig::default(), 60_000), None);
        // An explicit cap still ends it (5 s = 250 frames, minus the start-up).
        let capped = VadConfig {
            max_ms: 5_000,
            ..Default::default()
        };
        let end = frames_until_end(capped, 60_000).expect("capped");
        assert!((240..=280).contains(&end), "{end}");
    }

    #[test]
    fn quieter_voices_in_the_room_do_not_keep_it_open() {
        let mut vad = Vad::new(VadConfig::default());
        for _ in 0..50 {
            vad.push(&tone(20, 0.3));
        }
        // A TV at a sixth of the speaker's level: well above the absolute floor.
        let ended = (0..60).any(|_| vad.push(&tone(20, 0.05)) == VadEvent::SpeechEnd);
        assert!(ended);
        // The same sound alone still counts as speech (someone quiet, far from the mic).
        let mut vad = Vad::new(VadConfig::default());
        let started = (0..20).any(|_| vad.push(&tone(20, 0.05)) == VadEvent::SpeechStart);
        assert!(started);
    }

    /// Whether `ms` of speech at `amp` after `lead_ms` at `peak` is one utterance.
    fn kept_after(peak: f32, lead_ms: u32, amp: f32, ms: u32, long_silence_ms: u32) -> bool {
        let mut vad = Vad::new(VadConfig {
            long_silence_ms,
            ..Default::default()
        });
        for _ in 0..lead_ms / 20 {
            vad.push(&tone(20, peak));
        }
        (0..ms / 20).all(|_| vad.push(&tone(20, amp)) != VadEvent::SpeechEnd)
    }

    #[test]
    fn a_loud_start_does_not_cut_off_normal_speech() {
        // Regression (2026-12-21): the level was the peak of the first frames and
        // only ratcheted up, so after a loud word, speech at a third of it was
        // taken for a pause and the user was cut off within about a second.
        assert!(kept_after(0.9, 300, 0.25, 4000, 0));
        assert!(kept_after(0.9, 300, 0.25, 4000, 1600));
        assert!(kept_after(0.9, 3000, 0.25, 4000, 1600));
    }

    #[test]
    fn one_loud_frame_at_the_start_does_not_set_the_level() {
        let mut vad = Vad::new(VadConfig::default());
        vad.push(&tone(20, 0.9));
        vad.push(&tone(20, 0.9));
        for _ in 0..8 {
            vad.push(&tone(20, 0.3));
        }
        assert!(vad.is_speaking());
        assert!((0..200).all(|_| vad.push(&tone(20, 0.15)) != VadEvent::SpeechEnd));
    }

    #[test]
    fn a_tv_still_ends_a_long_request() {
        // Two seconds and more of talking allows a longer pause, but a TV at a
        // sixth of the speaker's level must still end the recording.
        let mut vad = Vad::new(VadConfig {
            long_silence_ms: 1600,
            ..Default::default()
        });
        for _ in 0..150 {
            vad.push(&tone(20, 0.3));
        }
        let ended = (0..150).any(|_| vad.push(&tone(20, 0.05)) == VadEvent::SpeechEnd);
        assert!(ended);
    }

    #[test]
    fn speech_level_is_that_of_the_loud_part() {
        let mut clip = tone(1000, 0.3);
        clip.extend(tone(3000, 0.01));
        let level = Vad::speech_level(&clip, 16_000);
        assert!((0.18..0.24).contains(&level), "{level}");
        assert_eq!(Vad::speech_level(&[], 16_000), 0.0);
    }

    #[test]
    fn typical_level_is_the_median_of_the_speech() {
        let mut clip = tone(200, 0.9);
        clip.extend(tone(2000, 0.2));
        clip.extend(tone(2000, 0.0));
        let level = Vad::typical_level(&clip, 16_000, 0.012);
        assert!((0.12..0.16).contains(&level), "{level}");
        assert_eq!(Vad::typical_level(&[], 16_000, 0.012), 0.0);
    }

    #[test]
    fn a_raised_floor_does_not_raise_the_noise_bar() {
        // A continuation must be at least `min_rms`; it must not also have to be
        // three times half of it.
        let mut vad = Vad::new(VadConfig {
            min_rms: 0.1,
            ..Default::default()
        });
        let started = (0..20).any(|_| vad.push(&tone(20, 0.16)) == VadEvent::SpeechStart);
        assert!(started);
    }

    #[test]
    fn ignores_short_clicks() {
        let mut vad = Vad::new(VadConfig::default());
        vad.push(&tone(20, 0.5));
        for _ in 0..20 {
            assert_eq!(vad.push(&tone(20, 0.0)), VadEvent::None);
        }
    }
}

#[cfg(test)]
#[path = "vad_pause_tests.rs"]
mod pause_tests;
