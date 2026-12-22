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
    /// Vocabulary hint (e.g. the wake word), so names are spelled right.
    pub prompt: Option<String>,
}

impl WhisperCli {
    pub fn new(bin: impl Into<String>, model: PathBuf) -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8))
            .unwrap_or(4);
        // English-only models (`*.en.bin`) must not be asked to detect the language.
        let english_only = model
            .file_name()
            .is_some_and(|n| n.to_string_lossy().contains(".en."));
        Self {
            bin: bin.into(),
            model,
            language: if english_only { "en" } else { "auto" }.into(),
            threads,
            prompt: None,
        }
    }

    pub fn with_prompt(mut self, prompt: Option<String>) -> Self {
        self.prompt = prompt.filter(|p| !p.trim().is_empty());
        self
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
        // Its own file, removed however this ends; a dropped future (a wake
        // word check given up on) also ends whisper (`kill_on_drop`), so it
        // never runs on at full CPU beside the command's own transcription.
        let temp = crate::temp::TempFile::new("stt", "wav");
        let path = temp.path();
        wav::write(path, clip)?;
        let mut cmd = tokio::process::Command::new(crate::exe::program(&self.bin));
        cmd.kill_on_drop(true);
        if let Some(p) = &self.prompt {
            cmd.arg("--prompt").arg(p);
        }
        let output = cmd
            .args(["-m"])
            .arg(&self.model)
            .args(["-f"])
            .arg(path)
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
        drop(temp);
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
#[path = "whisper_tests.rs"]
mod process_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_models_skip_language_detection() {
        let en = WhisperCli::new("w", PathBuf::from("/m/ggml-base.en.bin"));
        assert_eq!(en.language, "en");
        let multi = WhisperCli::new("w", PathBuf::from("/m/ggml-base.bin"));
        assert_eq!(multi.language, "auto");
        assert_eq!(en.with_prompt(Some(" ".into())).prompt, None);
    }

    #[test]
    fn cleans_output() {
        assert_eq!(
            clean("\n [BLANK_AUDIO]\n Open the files app.\n  And then wait. \n"),
            "Open the files app. And then wait."
        );
        assert_eq!(clean("(music) hi"), "(music) hi");
    }
}
