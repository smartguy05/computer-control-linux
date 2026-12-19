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
    /// How loud this speaker is (average of their loud frames in this utterance).
    level: f32,
    speech_ms: u32,
    silence_ms: u32,
    total_ms: u32,
}

impl Vad {
    pub fn new(cfg: VadConfig) -> Self {
        Self {
            cfg,
            noise: cfg.min_rms / 2.0,
            speaking: false,
            level: 0.0,
            speech_ms: 0,
            silence_ms: 0,
            total_ms: 0,
        }
    }

    pub fn is_speaking(&self) -> bool {
        self.speaking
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
                self.level * 0.95 + rms * 0.05
            } else {
                // Before the start: the loudest of the first frames.
                self.level.max(rms)
            };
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
            (true, true) => self.silence_ms = 0,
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

    #[test]
    fn speech_level_is_that_of_the_loud_part() {
        let mut clip = tone(1000, 0.3);
        clip.extend(tone(3000, 0.01));
        let level = Vad::speech_level(&clip, 16_000);
        assert!((0.18..0.24).contains(&level), "{level}");
        assert_eq!(Vad::speech_level(&[], 16_000), 0.0);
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
