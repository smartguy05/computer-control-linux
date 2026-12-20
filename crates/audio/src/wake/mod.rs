//! Local wake-word spotting with rustpotter. Each user records their own phrase a
//! few times ([`enroll`]); detection then runs on-device, so nothing is sent
//! anywhere until the phrase is heard.

pub mod enroll;

use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};
use rustpotter::{
    AudioFmt, DetectorConfig, Endianness, Rustpotter, RustpotterConfig, SampleFormat, WakewordLoad,
    WakewordRef,
};
use std::path::Path;

/// Sample rate the detector is fed (mono PCM16).
pub const RATE: u32 = 16_000;

/// Default detection threshold (0–1). Higher = fewer false triggers. Kept a little
/// lenient because the app double-checks detections with whisper.
pub const DEFAULT_THRESHOLD: f32 = 0.45;

/// Spots one enrolled phrase in a stream of microphone chunks.
pub struct WakeDetector {
    inner: Rustpotter,
    phrase: String,
    frame: usize,
    pending: Vec<i16>,
}

impl WakeDetector {
    /// Load a reference saved by [`enroll::save`].
    pub fn load(path: &Path, threshold: f32) -> Result<Self> {
        let wakeword = WakewordRef::load_from_file(&path.to_string_lossy()).map_err(|e| {
            CoreError::Audio(format!(
                "could not load wake word {}: {e} (run `{}`)",
                path.display(),
                cc_core::app::current().command("wakeword setup")
            ))
        })?;
        Self::new(wakeword, threshold)
    }

    pub fn new(wakeword: WakewordRef, threshold: f32) -> Result<Self> {
        let phrase = wakeword.name.clone();
        let config = RustpotterConfig {
            fmt: AudioFmt {
                sample_rate: RATE as usize,
                sample_format: SampleFormat::I16,
                channels: 1,
                endianness: Endianness::Little,
            },
            detector: DetectorConfig {
                threshold,
                // Fewer frames needed for a short phrase; avg check filters noise.
                min_scores: 3,
                ..DetectorConfig::default()
            },
            filters: Default::default(),
        };
        let mut inner = Rustpotter::new(&config).map_err(CoreError::Audio)?;
        inner
            .add_wakeword_ref("wake", wakeword)
            .map_err(CoreError::Audio)?;
        let frame = inner.get_samples_per_frame();
        Ok(Self {
            inner,
            phrase,
            frame,
            pending: Vec::new(),
        })
    }

    /// The phrase that was enrolled, e.g. "juniper".
    pub fn phrase(&self) -> &str {
        &self.phrase
    }

    /// Feed microphone audio; returns the score when the phrase is detected.
    pub fn push(&mut self, chunk: &[i16]) -> Option<f32> {
        self.pending.extend_from_slice(chunk);
        let mut hit = None;
        while self.pending.len() >= self.frame {
            let frame: Vec<i16> = self.pending.drain(..self.frame).collect();
            if let Some(d) = self.inner.process_samples(frame) {
                hit = Some(d.score);
            }
        }
        hit
    }

    /// Forget partial matches (e.g. after the assistant finished speaking).
    pub fn reset(&mut self) {
        self.pending.clear();
        self.inner.reset();
    }

    /// Run a whole clip through, padded with silence. Used to verify enrollment.
    pub fn detects(&mut self, clip: &AudioClip) -> Option<f32> {
        self.reset();
        let silence = vec![0i16; RATE as usize / 2];
        let mut best = None;
        for part in [&silence[..], &clip.samples[..], &silence[..], &silence[..]] {
            if let Some(s) = self.push(part) {
                best = Some(s);
            }
        }
        best
    }
}
