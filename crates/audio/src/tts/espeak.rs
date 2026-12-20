//! espeak-ng fallback (robotic but always available: `apt install espeak-ng`).

use super::{run, speakable};
use crate::wav;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AudioClip, TextToSpeech};

pub struct Espeak {
    pub voice: String,
}

impl Default for Espeak {
    fn default() -> Self {
        Self {
            voice: "en-us".into(),
        }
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
