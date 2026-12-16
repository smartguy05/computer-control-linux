//! Record one spoken utterance using the VAD.

use crate::vad::{Vad, VadConfig, VadEvent};
use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

/// Read microphone chunks until the user stops talking.
///
/// Keeps ~300 ms of audio from before speech started so first syllables are not cut.
/// Gives up with an error if nobody speaks within `wait_for_speech`.
pub async fn record_utterance(
    chunks: &mut UnboundedReceiver<Vec<i16>>,
    cfg: VadConfig,
    wait_for_speech: Duration,
) -> Result<AudioClip> {
    let mut vad = Vad::new(cfg);
    let pre_roll = (cfg.sample_rate as usize * 300) / 1000;
    let mut samples: Vec<i16> = Vec::new();
    let deadline = tokio::time::Instant::now() + wait_for_speech;
    let frame = (cfg.sample_rate as usize * 20) / 1000;
    let mut pending: Vec<i16> = Vec::new();
    loop {
        let chunk = if vad.is_speaking() {
            chunks.recv().await
        } else {
            match tokio::time::timeout_at(deadline, chunks.recv()).await {
                Ok(c) => c,
                Err(_) => return Err(CoreError::Audio("no speech heard".into())),
            }
        };
        let Some(chunk) = chunk else {
            return Err(CoreError::Audio("microphone closed".into()));
        };
        pending.extend(chunk);
        while pending.len() >= frame {
            let f: Vec<i16> = pending.drain(..frame).collect();
            samples.extend_from_slice(&f);
            match vad.push(&f) {
                VadEvent::SpeechEnd => {
                    return Ok(AudioClip {
                        samples,
                        sample_rate: cfg.sample_rate,
                    });
                }
                VadEvent::SpeechStart | VadEvent::None => {}
            }
            if !vad.is_speaking() && samples.len() > pre_roll * 2 {
                let excess = samples.len() - pre_roll;
                samples.drain(..excess);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn records_until_silence() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let loud: Vec<i16> = (0..320)
            .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
            .collect();
        for _ in 0..50 {
            tx.send(vec![0; 320]).unwrap();
        }
        for _ in 0..25 {
            tx.send(loud.clone()).unwrap();
        }
        for _ in 0..60 {
            tx.send(vec![0; 320]).unwrap();
        }
        let clip = record_utterance(&mut rx, VadConfig::default(), Duration::from_secs(1))
            .await
            .unwrap();
        assert!(
            clip.seconds() > 0.5 && clip.seconds() < 2.5,
            "{}",
            clip.seconds()
        );
        assert!(clip.samples.contains(&9000));
    }

    #[tokio::test]
    async fn times_out_without_speech() {
        let (_tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<i16>>();
        assert!(
            record_utterance(&mut rx, VadConfig::default(), Duration::from_millis(50))
                .await
                .is_err()
        );
    }
}
