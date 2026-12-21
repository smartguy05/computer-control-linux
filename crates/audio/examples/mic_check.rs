//! Open the microphone for about two seconds and say what arrived. Plays nothing.
//!
//!     cargo run -p cc-audio --example mic_check [-- DEVICE]
//!
//! On Windows this is the WASAPI backend (Communications category) and the last
//! line says whether the OS echo canceller took the default speaker as reference.

use cc_audio::Microphone;
use std::time::{Duration, Instant};

const RATE: u32 = 16_000;

#[tokio::main]
async fn main() -> cc_core::Result<()> {
    // Show cc-audio's info lines (which device, the echo-cancel outcome).
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    let device = std::env::args().nth(1).unwrap_or_default();
    let opened = Instant::now();
    let (mic, mut rx) = Microphone::start_on(&device, RATE)?;
    println!("opened in {} ms", opened.elapsed().as_millis());
    let start = Instant::now();
    let (mut chunks, mut samples, mut peak) = (0usize, 0usize, 0u16);
    while start.elapsed() < Duration::from_secs(2) {
        match tokio::time::timeout(Duration::from_millis(500), rx.recv()).await {
            Ok(Some(chunk)) => {
                chunks += 1;
                samples += chunk.len();
                peak = peak.max(chunk.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0));
            }
            Ok(None) => break,
            Err(_) => println!("no audio for 500 ms"),
        }
    }
    let secs = start.elapsed().as_secs_f64();
    println!(
        "{chunks} chunks, {samples} samples in {secs:.2} s = {:.0} samples/s (asked for {RATE}), peak {peak}",
        samples as f64 / secs
    );
    println!("os echo cancellation: {}", mic.status().os_echo_cancel);
    Ok(())
}
