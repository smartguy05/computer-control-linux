//! The Windows system voice: OneCore (`Windows.Media.SpeechSynthesis`), always
//! installed, synthesized to memory (no audio device) as a WAV of 16 kHz mono PCM16
//! (spike C4). It is the last fallback on Windows, as espeak-ng is on Linux. The API
//! does not stream, so like espeak the whole clip is sent once (the default
//! `TextToSpeech::stream`); a sentence takes tens of milliseconds.
//!
//! The settings and the decoding of the synthesized stream are pure and compiled
//! everywhere; only the engine itself is `cfg(windows)`.

use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};

/// Normal speed. The spec's eyes-free profile wants 0.9 later.
pub const DEFAULT_RATE: f64 = 1.0;

/// The range `SpeechSynthesizerOptions.SpeakingRate` accepts.
pub const RATE_RANGE: (f64, f64) = (0.5, 6.0);

/// `rate` within [`RATE_RANGE`]; a rate that is not a number is [`DEFAULT_RATE`].
pub fn clamp_rate(rate: f64) -> f64 {
    if rate.is_finite() {
        rate.clamp(RATE_RANGE.0, RATE_RANGE.1)
    } else {
        DEFAULT_RATE
    }
}

/// The synthesized stream as a clip. `content_type` must be `audio/wav` (any case,
/// parameters allowed); the WAV is read with its own rate and channels (mono PCM16
/// at 16 kHz in practice). An empty or unreadable stream, or one with no samples,
/// is a `CoreError::Audio`.
pub fn decode(content_type: &str, bytes: &[u8]) -> Result<AudioClip> {
    let kind = content_type.split(';').next().unwrap_or("").trim();
    if !kind.eq_ignore_ascii_case("audio/wav") {
        return Err(CoreError::Audio(format!(
            "OneCore gave {content_type}, not audio/wav"
        )));
    }
    if bytes.is_empty() {
        return Err(CoreError::Audio("OneCore gave no audio".into()));
    }
    let clip = crate::wav::read(bytes)
        .map_err(|e| CoreError::Audio(format!("OneCore audio is not a readable WAV: {e}")))?;
    if clip.samples.is_empty() {
        return Err(CoreError::Audio("OneCore gave no audio".into()));
    }
    Ok(clip)
}

/// The OneCore voice. Settings only; it speaks on Windows.
#[derive(Debug, Clone, PartialEq)]
pub struct OneCore {
    /// Speaking rate, already clamped (1.0 = normal).
    pub rate: f64,
    /// Part of a voice's display name ("Zira"); `None` = the system default voice.
    pub voice: Option<String>,
}

impl Default for OneCore {
    fn default() -> Self {
        Self::new(DEFAULT_RATE)
    }
}

impl OneCore {
    /// The default voice at `rate` (clamped).
    pub fn new(rate: f64) -> Self {
        Self {
            rate: clamp_rate(rate),
            voice: None,
        }
    }

    /// Prefer the installed voice whose name contains `voice` (empty = default).
    pub fn with_voice(self, voice: &str) -> Self {
        let voice = voice.trim();
        Self {
            voice: (!voice.is_empty()).then(|| voice.to_string()),
            ..self
        }
    }
}

/// A [`OneCore`] voice that reads the shared `voice.speech_rate` each time it
/// speaks, so "talk slower" applies to the next line.
#[derive(Debug, Clone)]
pub struct AtRate {
    voice: OneCore,
    rate: cc_core::traits::SpeechRate,
}

impl AtRate {
    pub fn new(voice: OneCore, rate: cc_core::traits::SpeechRate) -> Self {
        Self { voice, rate }
    }

    /// The voice as it would speak now.
    pub fn current(&self) -> OneCore {
        OneCore {
            rate: clamp_rate(f64::from(self.rate.get())),
            ..self.voice.clone()
        }
    }
}

#[cfg(windows)]
#[async_trait::async_trait]
impl cc_core::traits::TextToSpeech for AtRate {
    async fn synthesize(&self, text: &str) -> Result<AudioClip> {
        cc_core::traits::TextToSpeech::synthesize(&self.current(), text).await
    }
}

#[cfg(windows)]
mod winrt;

#[cfg(windows)]
#[async_trait::async_trait]
impl cc_core::traits::TextToSpeech for OneCore {
    async fn synthesize(&self, text: &str) -> Result<AudioClip> {
        let text = super::speakable(text);
        let (rate, voice) = (self.rate, self.voice.clone());
        let (content_type, bytes) =
            tokio::task::spawn_blocking(move || winrt::speak(&text, rate, voice.as_deref()))
                .await
                .map_err(|e| CoreError::Audio(format!("OneCore thread failed: {e}")))??;
        decode(&content_type, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_rate_is_read_when_it_speaks() {
        let rate = cc_core::traits::SpeechRate::new(1.0);
        let voice = AtRate::new(OneCore::default().with_voice("Zira"), rate.clone());
        assert_eq!(voice.current().rate, 1.0);
        rate.set(0.9);
        let now = voice.current();
        assert!((now.rate - 0.9).abs() < 1e-6, "{}", now.rate);
        assert_eq!(now.voice.as_deref(), Some("Zira"), "the voice is kept");
    }

    fn wav(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut w = hound::WavWriter::new(&mut buf, spec).unwrap();
        for s in samples {
            w.write_sample(*s).unwrap();
        }
        w.finalize().unwrap();
        buf.into_inner()
    }

    #[test]
    fn rate_is_clamped_to_what_the_api_takes() {
        assert_eq!(clamp_rate(0.9), 0.9);
        assert_eq!(clamp_rate(1.0), 1.0);
        assert_eq!(clamp_rate(0.1), 0.5);
        assert_eq!(clamp_rate(10.0), 6.0);
        assert_eq!(clamp_rate(f64::NAN), DEFAULT_RATE);
        assert_eq!(clamp_rate(f64::INFINITY), DEFAULT_RATE);
    }

    #[test]
    fn settings() {
        assert_eq!(OneCore::default().rate, 1.0);
        assert_eq!(OneCore::default().voice, None);
        assert_eq!(OneCore::new(0.9).rate, 0.9);
        assert_eq!(OneCore::new(0.0).rate, 0.5);
        assert_eq!(
            OneCore::new(1.0).with_voice(" Zira ").voice.as_deref(),
            Some("Zira")
        );
        assert_eq!(OneCore::new(1.0).with_voice("  ").voice, None);
    }

    #[test]
    fn decodes_the_16k_mono_wav_onecore_makes() {
        let clip = decode("audio/wav", &wav(16_000, 1, &[0, 1000, -1000, 32767])).unwrap();
        assert_eq!(clip.sample_rate, 16_000);
        assert_eq!(clip.samples.len(), 4);
        assert!((clip.samples[1] - 1000).abs() <= 1);
        assert!((clip.samples[2] + 1000).abs() <= 1);
    }

    #[test]
    fn content_type_is_matched_loosely() {
        let bytes = wav(16_000, 1, &[5; 8]);
        assert!(decode("Audio/WAV", &bytes).is_ok());
        assert!(decode("audio/wav; codecs=1", &bytes).is_ok());
    }

    #[test]
    fn keeps_another_rate_and_mixes_channels_down() {
        let clip = decode("audio/wav", &wav(22_050, 2, &[1000, 3000, -1000, -3000])).unwrap();
        assert_eq!(clip.sample_rate, 22_050);
        assert_eq!(clip.samples.len(), 2);
        assert!((clip.samples[0] - 2000).abs() <= 1);
    }

    #[test]
    fn refuses_what_is_not_audio() {
        let bytes = wav(16_000, 1, &[5; 8]);
        let err = decode("audio/mpeg", &bytes).unwrap_err().to_string();
        assert!(err.contains("audio/mpeg"), "{err}");
        assert!(decode("audio/wav", &[]).is_err());
        assert!(decode("audio/wav", b"RIFF....not a wav").is_err());
        let err = decode("audio/wav", &wav(16_000, 1, &[]))
            .unwrap_err()
            .to_string();
        assert!(err.contains("no audio"), "{err}");
    }
}

/// These speak through the real OneCore engine (to memory, nothing is played).
/// They need its voices, so they are ignored by default:
/// `cargo test -p cc-audio onecore -- --ignored` on Windows.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use cc_core::traits::TextToSpeech;

    #[tokio::test]
    #[ignore = "needs OneCore voices"]
    async fn synthesizes_a_sentence_to_16k_mono() {
        let clip = OneCore::default()
            .synthesize("Do you want me to delete this file?")
            .await
            .unwrap();
        assert_eq!(clip.sample_rate, 16_000);
        assert!(
            clip.seconds() > 1.0 && clip.seconds() < 6.0,
            "{}",
            clip.seconds()
        );
    }

    #[tokio::test]
    #[ignore = "needs OneCore voices"]
    async fn a_slower_rate_makes_longer_audio() {
        let text = "I found three new emails. The first is about Sunday dinner.";
        let normal = OneCore::new(1.0).synthesize(text).await.unwrap();
        let slow = OneCore::new(0.5).synthesize(text).await.unwrap();
        assert!(slow.samples.len() > normal.samples.len() * 3 / 2);
    }

    #[tokio::test]
    #[ignore = "needs OneCore voices"]
    async fn streams_the_whole_clip_once() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        OneCore::default().stream("Done.", tx).await.unwrap();
        assert!(!rx.recv().await.unwrap().samples.is_empty());
        assert!(rx.recv().await.is_none());
    }
}
