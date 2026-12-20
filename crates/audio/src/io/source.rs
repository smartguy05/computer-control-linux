//! The seam between [`Microphone`](super::Microphone) and the code that talks to an
//! audio API. Every backend delivers the same thing: chunks of mono PCM16 at the
//! requested rate on one channel, so `MicHub`, the VAD and the wake word never know
//! which backend is underneath. cpal is the backend on Linux (and anywhere but
//! Windows); Windows uses raw WASAPI (`io/wasapi`), because cpal cannot open a
//! Communications-category stream, which is what the OS echo canceller needs.
//!
//! Software echo cancellation (not built yet): when the OS canceller is missing,
//! the plan is sonora (pure-Rust WebRTC AEC3) between the backend and the channel.
//! Its reference signal would be the samples `Speaker` writes (`io/playback.rs`),
//! timestamped like the capture packets. A backend would then send the cancelled
//! chunk instead of the raw one and report it in [`MicStatus`].

use cc_core::Result;
use std::sync::atomic::AtomicBool;
use tokio::sync::mpsc;

/// Where a backend sends audio: mono PCM16 chunks at the requested rate.
#[allow(
    dead_code,
    reason = "red phase: Microphone::start_on does not run through the seam yet"
)]
pub(crate) type Chunks = mpsc::UnboundedSender<Vec<i16>>;

/// How a backend tells [`Microphone`](super::Microphone) that the device opened
/// (or why it did not). Sent exactly once, before any audio.
#[allow(
    dead_code,
    reason = "red phase: Microphone::start_on does not run through the seam yet"
)]
pub(crate) type Ready = std::sync::mpsc::Sender<Result<MicStatus>>;

/// What an opened microphone reports about itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MicStatus {
    /// The operating system cancels our own playback from this microphone's audio
    /// (Windows: `IAcousticEchoCancellationControl` took the default speaker as its
    /// reference). Always false with cpal. When false, talking over the assistant
    /// needs the keyword-only fallback (spec §4.4 rule 2).
    pub os_echo_cancel: bool,
}

/// A microphone backend. [`run`](MicSource::run) is called on the microphone's own
/// thread (cpal streams and COM objects must stay on the thread that made them).
#[allow(
    dead_code,
    reason = "red phase: Microphone::start_on does not run through the seam yet"
)]
pub(crate) trait MicSource: Send + 'static {
    /// Open the input device whose name contains `device` (empty = the default),
    /// send the outcome on `ready`, then deliver chunks to `chunks` until `stop` is
    /// set, and close the device before returning. On an open failure, send the
    /// error on `ready` and return.
    fn run(self, device: &str, rate: u32, chunks: Chunks, stop: &AtomicBool, ready: Ready);
}
