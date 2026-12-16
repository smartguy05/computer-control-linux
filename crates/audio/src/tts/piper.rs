//! Piper neural TTS (`piper -m voice.onnx -f out.wav`, text on stdin).

use super::{run, speakable};
use crate::wav;
use async_trait::async_trait;
use cc_core::traits::{AudioClip, TextToSpeech};
use cc_core::{CoreError, Result};
use std::path::PathBuf;

pub struct Piper {
    pub bin: String,
    pub voice: PathBuf,
}

#[async_trait]
impl TextToSpeech for Piper {
    async fn synthesize(&self, text: &str) -> Result<AudioClip> {
        if !self.voice.exists() {
            return Err(CoreError::Audio(format!(
                "piper voice not found at {}",
                self.voice.display()
            )));
        }
        let out = std::env::temp_dir().join(format!("cclinux-tts-{}.wav", std::process::id()));
        let mut cmd = tokio::process::Command::new(&self.bin);
        cmd.arg("-m").arg(&self.voice).arg("-f").arg(&out);
        let result = run(&mut cmd, &speakable(text)).await;
        let bytes = std::fs::read(&out);
        let _ = std::fs::remove_file(&out);
        result?;
        wav::read(&bytes?)
    }
}
