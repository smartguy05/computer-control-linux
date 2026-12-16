//! Text-to-speech engines. [`Fallback`] tries piper first, then espeak-ng.

mod espeak;
mod piper;

pub use espeak::Espeak;
pub use piper::Piper;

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

/// Try engines in order until one works.
pub struct Fallback(pub Vec<Box<dyn TextToSpeech>>);

#[async_trait]
impl TextToSpeech for Fallback {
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
}

/// Run a command, feed `stdin`, return stdout (shared by the engines).
pub(crate) async fn run(cmd: &mut tokio::process::Command, stdin: &str) -> Result<Vec<u8>> {
    use tokio::io::AsyncWriteExt;
    let mut child = cmd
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
    #[test]
    fn speakable_text() {
        assert_eq!(
            super::speakable("**Done!**  Saved `chart.png`"),
            "Done! Saved chart.png"
        );
    }
}
