//! The Windows microphone: WASAPI capture behind the [`MicSource`] seam. Safe code
//! only; the COM calls are in `sys.rs`.
//!
//! On its own thread it initialises COM, opens the endpoint (same name rule as
//! `io/device.rs`; empty = the default communications capture endpoint) in the
//! Communications category, asks for the OS echo canceller, starts, and then waits
//! on the engine's event, turning each packet into one PCM16 chunk.

use super::format::{capture_format, packet_pcm16};
use super::sys::{self, Capture, Com, Endpoint};
use crate::io::device::choose;
use crate::io::source::{Chunks, MicSource, MicStatus, Ready};
use cc_core::Result;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long one wait for the engine's event may take before `stop` is checked.
const WAIT_MS: u32 = 100;

/// The WASAPI backend (stateless; everything lives on the microphone thread).
pub(crate) struct Wasapi;

impl MicSource for Wasapi {
    fn run(self, device: &str, rate: u32, chunks: Chunks, stop: &AtomicBool, ready: Ready) {
        let opened = Com::init().and_then(|com| open(device, rate).map(|c| (com, c)));
        let (_com, capture, status) = match opened {
            Ok((com, (capture, status))) => (com, capture, status),
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let _ = ready.send(Ok(status));
        while !stop.load(Ordering::SeqCst) {
            if !capture.wait(WAIT_MS) {
                continue;
            }
            let drained = capture.drain(|bytes, frames, flags| {
                let chunk = packet_pcm16(bytes, frames, flags);
                if !chunk.is_empty() {
                    let _ = chunks.send(chunk);
                }
            });
            if let Err(e) = drained {
                tracing::warn!("microphone stopped: {e}");
                return;
            }
        }
        // `capture` stops and closes before `_com` uninitialises (reverse order).
    }
}

/// Open, ask for echo cancellation, and start. Returns what to report as status.
fn open(device: &str, rate: u32) -> Result<(Capture, MicStatus)> {
    let format = capture_format(rate)?;
    let endpoint = endpoint(device)?;
    tracing::info!("microphone: {}", endpoint.name);
    let capture = Capture::open(&endpoint, &format)?;
    let reference = sys::default_render_id()
        .inspect_err(|e| {
            tracing::info!("microphone: no default speaker for echo cancellation: {e}")
        })
        .ok();
    let echo = capture.echo_cancel(reference.as_deref());
    tracing::info!("{}", echo.describe());
    capture.start()?;
    Ok((
        capture,
        MicStatus {
            os_echo_cancel: echo.is_active(),
        },
    ))
}

/// The endpoint whose name contains `wanted`, or the default one.
fn endpoint(wanted: &str) -> Result<Endpoint> {
    if wanted.trim().is_empty() {
        return sys::default_capture();
    }
    let mut all = sys::capture_endpoints()?;
    let names: Vec<String> = all.iter().map(|e| e.name.clone()).collect();
    match choose(&names, wanted)? {
        Some(i) => Ok(all.swap_remove(i)),
        None => sys::default_capture(),
    }
}
