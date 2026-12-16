//! Build a personal wake word from a few recordings of the user saying it.

use super::RATE;
use crate::vad::Vad;
use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};
use rustpotter::{WakewordRef, WakewordRefBuildFromBuffers, WakewordSave};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How many recordings setup asks for.
pub const SAMPLES: usize = 6;
/// Fewest recordings that make a usable reference.
pub const MIN_SAMPLES: usize = 3;
const MFCC_SIZE: u16 = 16;

/// Where the user's wake word lives.
pub fn default_path() -> Option<PathBuf> {
    cc_core::config::data_dir()
        .ok()
        .map(|d| d.join("wakeword.rpw"))
}

/// Cut leading/trailing silence (keeping 100 ms of margin) so every sample lines
/// up on the spoken phrase.
pub fn trim(clip: &AudioClip) -> AudioClip {
    let frame = (clip.sample_rate as usize / 50).max(1); // 20 ms
    let frames: Vec<&[i16]> = clip.samples.chunks(frame).collect();
    let loudest = frames.iter().map(|f| Vad::rms(f)).fold(0.0f32, f32::max);
    let floor = (loudest * 0.08).max(0.005);
    let first = frames.iter().position(|f| Vad::rms(f) > floor);
    let last = frames.iter().rposition(|f| Vad::rms(f) > floor);
    let (Some(first), Some(last)) = (first, last) else {
        return clip.clone();
    };
    let margin = 5; // frames
    let start = first.saturating_sub(margin) * frame;
    let end = ((last + 1 + margin) * frame).min(clip.samples.len());
    AudioClip {
        samples: clip.samples[start..end].to_vec(),
        sample_rate: clip.sample_rate,
    }
}

/// Check one recording before accepting it. Returns a reason to retake it.
pub fn problem(clip: &AudioClip) -> Option<&'static str> {
    let secs = clip.seconds();
    if clip.sample_rate != RATE {
        return Some("recorded at the wrong sample rate");
    }
    if secs < 0.3 {
        return Some("that was too short, say the whole phrase");
    }
    if secs > 2.5 {
        return Some("that was too long, keep the phrase short (2–4 syllables work best)");
    }
    let peak = clip
        .samples
        .iter()
        .map(|s| s.unsigned_abs())
        .max()
        .unwrap_or(0);
    if peak < 1500 {
        return Some("that was very quiet, move closer to the mic");
    }
    None
}

/// Build a reference from trimmed recordings of the phrase.
pub fn build(name: &str, clips: &[AudioClip]) -> Result<WakewordRef> {
    if clips.len() < MIN_SAMPLES {
        return Err(CoreError::Audio(format!(
            "need at least {MIN_SAMPLES} recordings, got {}",
            clips.len()
        )));
    }
    let mut buffers = HashMap::new();
    for (i, clip) in clips.iter().enumerate() {
        buffers.insert(format!("sample-{i}.wav"), crate::wav::to_bytes(clip)?);
    }
    WakewordRef::new_from_sample_buffers(name.to_string(), None, None, buffers, MFCC_SIZE)
        .map_err(CoreError::Audio)
}

/// The phrase stored in a saved wake word, if there is one.
pub fn phrase(path: &Path) -> Option<String> {
    use rustpotter::WakewordLoad;
    WakewordRef::load_from_file(&path.to_string_lossy())
        .ok()
        .map(|w| w.name)
}

pub fn save(wakeword: &WakewordRef, path: &Path) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    wakeword
        .save_to_file(&path.to_string_lossy())
        .map_err(CoreError::Audio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wake::{DEFAULT_THRESHOLD, WakeDetector};

    fn fixture(name: &str) -> AudioClip {
        let path = format!(
            "{}/tests/fixtures/wake/{name}.wav",
            env!("CARGO_MANIFEST_DIR")
        );
        crate::wav::read(&std::fs::read(path).unwrap()).unwrap()
    }

    fn reference() -> WakewordRef {
        let clips: Vec<AudioClip> = ["p1", "p2", "p3"].map(|n| trim(&fixture(n))).to_vec();
        build("hey computer", &clips).unwrap()
    }

    #[test]
    fn trim_removes_silence() {
        let mut samples = vec![0i16; 16_000];
        samples.extend((0..8_000).map(|i| if i % 2 == 0 { 8000 } else { -8000 }));
        samples.extend(vec![0i16; 16_000]);
        let clip = AudioClip {
            samples,
            sample_rate: RATE,
        };
        let t = trim(&clip);
        assert!(t.seconds() > 0.5 && t.seconds() < 0.8, "{}", t.seconds());
    }

    #[test]
    fn rejects_bad_recordings() {
        let quiet = AudioClip {
            samples: vec![10; 16_000],
            sample_rate: RATE,
        };
        assert!(problem(&quiet).is_some());
        let short = AudioClip {
            samples: vec![9000; 1000],
            sample_rate: RATE,
        };
        assert!(problem(&short).is_some());
        assert_eq!(problem(&trim(&fixture("p1"))), None);
    }

    #[test]
    fn needs_enough_samples() {
        assert!(build("x", &[trim(&fixture("p1"))]).is_err());
    }

    #[test]
    fn detects_the_phrase_but_not_other_speech() {
        let mut d = WakeDetector::new(reference(), DEFAULT_THRESHOLD).unwrap();
        assert_eq!(d.phrase(), "hey computer");
        assert!(d.detects(&fixture("p4")).is_some(), "held-out sample");
        assert!(d.detects(&fixture("n1")).is_none(), "good morning everyone");
        assert!(d.detects(&fixture("n2")).is_none(), "the weather is nice");
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("cclinux-wake-{}", std::process::id()));
        let path = dir.join("wakeword.rpw");
        save(&reference(), &path).unwrap();
        let mut d = WakeDetector::load(&path, DEFAULT_THRESHOLD).unwrap();
        assert!(d.detects(&fixture("p4")).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}
