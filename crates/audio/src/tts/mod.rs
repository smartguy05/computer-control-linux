//! Text-to-speech engines. [`Fallback`] tries piper first, then the system voice
//! ([`system_voice`]: espeak-ng, or OneCore on Windows).

mod espeak;
pub mod onecore;
mod piper;
pub mod rate;
mod sentences;

pub use espeak::Espeak;
pub use onecore::OneCore;
pub use piper::Piper;
pub use sentences::Sentences;

use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AudioClip, TextToSpeech};

/// Strip markdown-ish symbols that sound bad when read aloud.
pub fn speakable(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '*' | '#' | '`' | '_' | '~' | '>' | '|'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The platform's last-resort voice, so callers build a [`Fallback`] without `cfg`:
/// espeak-ng (`Espeak::default()`) everywhere but Windows, OneCore there.
pub fn system_voice() -> Box<dyn TextToSpeech> {
    #[cfg(windows)]
    {
        Box::new(OneCore::default())
    }
    #[cfg(not(windows))]
    {
        Box::new(Espeak::default())
    }
}

/// [`system_voice`] speaking at the shared `rate` (`voice.speech_rate`, changed
/// by "talk slower"): espeak-ng's `-s`, or OneCore's rate on Windows.
pub fn system_voice_at(rate: &cc_core::traits::SpeechRate) -> Box<dyn TextToSpeech> {
    #[cfg(windows)]
    {
        Box::new(onecore::AtRate::new(OneCore::default(), rate.clone()))
    }
    #[cfg(not(windows))]
    {
        Box::new(Espeak {
            rate: rate.clone(),
            ..Espeak::default()
        })
    }
}

/// What [`system_voice`] is, for `doctor` and logs.
pub fn system_voice_name() -> &'static str {
    if cfg!(windows) {
        "Windows OneCore"
    } else {
        "espeak-ng"
    }
}

/// Try engines in order until one works.
pub struct Fallback(pub Vec<Box<dyn TextToSpeech>>);

#[async_trait]
impl TextToSpeech for Fallback {
    /// Warms the first engine only: the one that will speak when all is well.
    async fn warm(&self) -> Result<()> {
        match self.0.first() {
            Some(engine) => engine.warm().await,
            None => Ok(()),
        }
    }

    async fn synthesize(&self, text: &str) -> Result<AudioClip> {
        let mut last = None;
        for engine in &self.0 {
            match engine.synthesize(text).await {
                Ok(clip) => return Ok(clip),
                Err(e) => {
                    tracing::debug!("tts engine failed: {e}");
                    last = Some(e);
                }
            }
        }
        Err(last.unwrap_or_else(|| cc_core::CoreError::Audio("no TTS engine configured".into())))
    }

    /// Stream from the first engine that works. An engine that fails before sending
    /// any audio falls through to the next; one that fails midway stops there.
    async fn stream(
        &self,
        text: &str,
        out: tokio::sync::mpsc::UnboundedSender<AudioClip>,
    ) -> Result<()> {
        let mut last = None;
        for engine in &self.0 {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let sent = std::sync::atomic::AtomicBool::new(false);
            let forward = async {
                while let Some(clip) = rx.recv().await {
                    sent.store(true, std::sync::atomic::Ordering::SeqCst);
                    let _ = out.send(clip);
                }
            };
            let (result, ()) = tokio::join!(engine.stream(text, tx), forward);
            match result {
                Ok(()) => return Ok(()),
                Err(e) if !sent.load(std::sync::atomic::Ordering::SeqCst) => {
                    tracing::debug!("tts engine failed: {e}");
                    last = Some(e);
                }
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| cc_core::CoreError::Audio("no TTS engine configured".into())))
    }
}

/// Run a command, feed `stdin`, return stdout (shared by the engines).
pub(crate) async fn run(cmd: &mut tokio::process::Command, stdin: &str) -> Result<Vec<u8>> {
    use tokio::io::AsyncWriteExt;
    // A stopped reply drops this future: the engine ends with it.
    let mut child = cmd
        .kill_on_drop(true)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| cc_core::CoreError::Audio(format!("could not start TTS: {e}")))?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(stdin.as_bytes()).await?;
    }
    let out = child.wait_with_output().await?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(cc_core::CoreError::Audio(format!(
            "TTS failed: {}",
            err.lines().last().unwrap_or("")
        )));
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Failing;
    #[async_trait]
    impl TextToSpeech for Failing {
        async fn synthesize(&self, _: &str) -> Result<AudioClip> {
            Err(cc_core::CoreError::Audio("offline".into()))
        }
    }

    struct Tone;
    #[async_trait]
    impl TextToSpeech for Tone {
        async fn synthesize(&self, _: &str) -> Result<AudioClip> {
            Ok(AudioClip {
                samples: vec![7; 4],
                sample_rate: 16_000,
            })
        }
    }

    /// Counts how often it was warmed.
    #[derive(Default)]
    struct Warmable(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    #[async_trait]
    impl TextToSpeech for Warmable {
        async fn synthesize(&self, _: &str) -> Result<AudioClip> {
            Ok(AudioClip::default())
        }
        async fn warm(&self) -> Result<()> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }

    #[tokio::test]
    async fn warming_the_chain_warms_its_first_engine_only() {
        let (first, second) = (Warmable::default(), Warmable::default());
        let (a, b) = (first.0.clone(), second.0.clone());
        let tts = Fallback(vec![Box::new(first), Box::new(second)]);
        tts.warm().await.unwrap();
        assert_eq!(a.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(b.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stream_falls_back_to_next_engine() {
        let tts = Fallback(vec![Box::new(Failing), Box::new(Tone)]);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tts.stream("hi", tx).await.unwrap();
        assert_eq!(rx.recv().await.unwrap().samples, vec![7; 4]);
    }

    #[tokio::test]
    async fn stream_errors_when_all_fail() {
        let tts = Fallback(vec![Box::new(Failing)]);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        assert!(tts.stream("hi", tx).await.is_err());
    }

    #[test]
    #[cfg(not(windows))]
    fn the_system_voice_is_espeak_off_windows() {
        assert_eq!(system_voice_name(), "espeak-ng");
        let _voice: Box<dyn TextToSpeech> = system_voice();
    }

    #[test]
    #[cfg(windows)]
    fn the_system_voice_is_onecore_on_windows() {
        assert_eq!(system_voice_name(), "Windows OneCore");
        let _voice: Box<dyn TextToSpeech> = system_voice();
    }

    /// A failing engine comes first, so only the system voice can answer. Windows
    /// only: on Linux, `wav::read` of espeak-ng's streamed WAV (data length
    /// 0x7FFFF000) is far too slow for a test.
    #[tokio::test]
    #[cfg(windows)]
    #[ignore = "needs OneCore voices"]
    async fn the_system_voice_can_end_a_fallback() {
        let tts = Fallback(vec![Box::new(Failing), system_voice()]);
        let clip = tts.synthesize("hello").await.unwrap();
        assert!(!clip.samples.is_empty());
        assert!(clip.sample_rate > 0);
    }

    #[test]
    fn speakable_text() {
        assert_eq!(
            super::speakable("**Done!**  Saved `chart.png`"),
            "Done! Saved chart.png"
        );
    }
}
