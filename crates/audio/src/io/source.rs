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
pub(crate) type Chunks = mpsc::UnboundedSender<Vec<i16>>;

/// How a backend tells [`Microphone`](super::Microphone) that the device opened
/// (or why it did not). Sent exactly once, before any audio.
pub(crate) type Ready = std::sync::mpsc::Sender<Result<MicStatus>>;

/// What an opened microphone reports about itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MicStatus {
    /// The operating system cancels the **default speaker's** playback from this
    /// microphone's audio (Windows: `IAcousticEchoCancellationControl` took the
    /// default console render endpoint as its reference). It says nothing about a
    /// `Speaker` opened on another device: use [`MicStatus::os_echo_cancel_for`].
    /// Always false with cpal. When false, talking over the assistant needs the
    /// keyword-only fallback (spec §4.4 rule 2).
    pub os_echo_cancel: bool,
}

impl MicStatus {
    /// True if the OS cancels the playback of a `Speaker` opened on
    /// `output_device` (the `voice.output_device` setting; empty = the default).
    /// The canceller's reference is the default speaker, so a configured device
    /// counts as not cancelled even if it happens to be the default: the safe
    /// answer, which keeps the keyword-only fallback.
    pub fn os_echo_cancel_for(&self, output_device: &str) -> bool {
        self.os_echo_cancel && output_device.trim().is_empty()
    }
}

/// A microphone backend. [`run`](MicSource::run) is called on the microphone's own
/// thread (cpal streams and COM objects must stay on the thread that made them).
pub(crate) trait MicSource: Send + 'static {
    /// Open the input device whose name contains `device` (empty = the default),
    /// send the outcome on `ready`, then deliver chunks to `chunks` until `stop` is
    /// set, and close the device before returning. On an open failure, send the
    /// error on `ready` and return.
    fn run(self, device: &str, rate: u32, chunks: Chunks, stop: &AtomicBool, ready: Ready);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: MicStatus = MicStatus {
        os_echo_cancel: true,
    };

    #[test]
    fn os_echo_cancel_holds_for_the_default_speaker() {
        assert!(ON.os_echo_cancel_for(""));
        assert!(ON.os_echo_cancel_for("  "));
    }

    #[test]
    fn a_configured_speaker_is_not_known_to_be_cancelled() {
        // The canceller's reference is the default speaker; a configured
        // `voice.output_device` may be another one.
        assert!(!ON.os_echo_cancel_for("USB Speaker"));
    }

    #[test]
    fn no_canceller_means_none_for_any_speaker() {
        let off = MicStatus::default();
        assert!(!off.os_echo_cancel_for(""));
        assert!(!off.os_echo_cancel_for("USB Speaker"));
    }
}
