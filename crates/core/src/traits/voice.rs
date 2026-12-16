//! Speech in and out for the pipeline voice mode. Implemented in `cc-audio`.

use crate::error::Result;
use async_trait::async_trait;

/// Mono 16-bit PCM audio.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioClip {
    pub samples: Vec<i16>,
    pub sample_rate: u32,
}

impl AudioClip {
    /// Duration in seconds.
    pub fn seconds(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.sample_rate as f32
        }
    }
}

/// Speech-to-text.
#[async_trait]
pub trait SpeechToText: Send + Sync {
    async fn transcribe(&self, clip: &AudioClip) -> Result<String>;
}

/// Text-to-speech.
#[async_trait]
pub trait TextToSpeech: Send + Sync {
    async fn synthesize(&self, text: &str) -> Result<AudioClip>;

    /// Send audio to `out` as it is produced, so playback can start early. The
    /// default synthesizes the whole clip and sends it once.
    async fn stream(
        &self,
        text: &str,
        out: tokio::sync::mpsc::UnboundedSender<AudioClip>,
    ) -> Result<()> {
        let clip = self.synthesize(text).await?;
        let _ = out.send(clip);
        Ok(())
    }
}
