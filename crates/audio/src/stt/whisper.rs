//! whisper.cpp's `whisper-cli`, run once per utterance. 16 kHz mono input.

use crate::wav;
use async_trait::async_trait;
use cc_core::traits::{AudioClip, SpeechToText};
use cc_core::{CoreError, Result};
use std::path::PathBuf;

/// Sample rate whisper expects.
pub const RATE: u32 = 16_000;

/// Runs `whisper-cli -m MODEL -f clip.wav -nt -np`.
pub struct WhisperCli {
    pub bin: String,
    pub model: PathBuf,
    /// Language code, or `auto`.
    pub language: String,
    pub threads: usize,
}

impl WhisperCli {
    pub fn new(bin: impl Into<String>, model: PathBuf) -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8))
            .unwrap_or(4);
        Self {
            bin: bin.into(),
            model,
            language: "auto".into(),
            threads,
        }
    }
}

/// Clean whisper output: join lines, drop bracketed non-speech tags like `[BLANK_AUDIO]`.
pub fn clean(stdout: &str) -> String {
    let mut out = String::new();
    for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut text = line.to_string();
        while let (Some(a), Some(b)) = (text.find('['), text.find(']')) {
            if b < a {
                break;
            }
            text.replace_range(a..=b, "");
        }
        let text = text.trim();
        if !text.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(text);
        }
    }
    out
}

#[async_trait]
impl SpeechToText for WhisperCli {
    async fn transcribe(&self, clip: &AudioClip) -> Result<String> {
        if clip.sample_rate != RATE {
            return Err(CoreError::Audio(format!("whisper needs {RATE} Hz audio")));
        }
        if !self.model.exists() {
            return Err(CoreError::Audio(format!(
                "whisper model not found at {} (run scripts/download-models.sh)",
                self.model.display()
            )));
        }
        let path = std::env::temp_dir().join(format!("cclinux-stt-{}.wav", std::process::id()));
        wav::write(&path, clip)?;
        let output = tokio::process::Command::new(&self.bin)
            .args(["-m"])
            .arg(&self.model)
            .args(["-f"])
            .arg(&path)
            .args([
                "-nt",
                "-np",
                "-l",
                &self.language,
                "-t",
                &self.threads.to_string(),
            ])
            .output()
            .await;
        let _ = std::fs::remove_file(&path);
        let output =
            output.map_err(|e| CoreError::Audio(format!("could not run {}: {e}", self.bin)))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(CoreError::Audio(format!(
                "whisper failed: {}",
                err.lines().last().unwrap_or("")
            )));
        }
        Ok(clean(&String::from_utf8_lossy(&output.stdout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_output() {
        assert_eq!(
            clean("\n [BLANK_AUDIO]\n Open the files app.\n  And then wait. \n"),
            "Open the files app. And then wait."
        );
        assert_eq!(clean("(music) hi"), "(music) hi");
    }
}
