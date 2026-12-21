//! espeak-ng fallback (robotic but always available: `apt install espeak-ng`).

use super::{run, speakable};
use crate::wav;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AudioClip, TextToSpeech};

pub struct Espeak {
    pub voice: String,
    /// `voice.speech_rate`, shared (see [`super::rate`]).
    pub rate: cc_core::traits::SpeechRate,
}

impl Default for Espeak {
    fn default() -> Self {
        Self {
            voice: "en-us".into(),
            rate: cc_core::traits::SpeechRate::default(),
        }
    }
}

impl Espeak {
    /// The command line after the program name: `--stdout -v <voice> --stdin`,
    /// plus `-s <words per minute>` when the rate is not 1.0.
    pub fn args(&self) -> Vec<String> {
        todo!("Espeak::args")
    }
}

#[async_trait]
impl TextToSpeech for Espeak {
    async fn synthesize(&self, text: &str) -> Result<AudioClip> {
        let mut cmd = tokio::process::Command::new(crate::exe::program("espeak-ng"));
        cmd.args(["--stdout", "-v", &self.voice, "--stdin"]);
        wav::read(&run(&mut cmd, &speakable(text)).await?)
    }
}
