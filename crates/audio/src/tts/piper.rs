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
    /// `voice.speech_rate`, shared (see [`super::rate`]).
    pub rate: cc_core::traits::SpeechRate,
}

impl Piper {
    /// The command line after the program name, writing to `out`: `-m <voice>
    /// -f <out>`, plus `--length_scale` when the rate is not 1.0.
    pub fn args(&self, out: &std::path::Path) -> Vec<String> {
        let mut args = vec![
            "-m".to_string(),
            self.voice.display().to_string(),
            "-f".to_string(),
            out.display().to_string(),
        ];
        let rate = self.rate.get();
        if rate != 1.0 {
            args.push("--length_scale".into());
            args.push(super::rate::arg(super::rate::piper_length_scale(rate)));
        }
        args
    }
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
        // Its own file, removed however this ends (a stopped reply drops it).
        let temp = crate::temp::TempFile::new("tts", "wav");
        let out = temp.path();
        let mut cmd = tokio::process::Command::new(crate::exe::program(&self.bin));
        cmd.args(self.args(out));
        let result = run(&mut cmd, &speakable(text)).await;
        let bytes = std::fs::read(out);
        drop(temp);
        result?;
        wav::read(&bytes?)
    }
}
