//! Synthesize a sentence with the system voice to memory and print its length.
//! Nothing is played.
//!
//!     cargo run -p cc-audio --example system_voice [-- RATE]
//!
//! On Windows the system voice is OneCore; elsewhere it is espeak-ng (which must be
//! installed). RATE only applies to OneCore (default 1.0; the spec wants 0.9).

use cc_audio::tts;
use cc_core::traits::TextToSpeech;
use std::time::Instant;

#[tokio::main]
async fn main() -> cc_core::Result<()> {
    let rate: f64 = std::env::args()
        .nth(1)
        .and_then(|r| r.parse().ok())
        .unwrap_or(1.0);
    #[cfg(windows)]
    let voice: Box<dyn TextToSpeech> = Box::new(tts::OneCore::new(rate));
    #[cfg(not(windows))]
    let voice: Box<dyn TextToSpeech> = tts::system_voice();
    let text = "Do you want me to delete this file?";
    let started = Instant::now();
    let clip = voice.synthesize(text).await?;
    println!(
        "{}: {} samples at {} Hz = {:.2} s of audio, made in {} ms (rate {rate})",
        tts::system_voice_name(),
        clip.samples.len(),
        clip.sample_rate,
        clip.seconds(),
        started.elapsed().as_millis()
    );
    Ok(())
}
