//! Audio devices: cpal (ALSA → PipeWire on Ubuntu; WASAPI for the Windows speaker)
//! and, for the Windows microphone, raw WASAPI behind the `source` seam.

mod capture;
#[cfg(not(windows))]
mod cpal_mic;
pub mod device;
mod hub;
mod playback;
pub mod resample;
pub mod sounding;
mod source;
pub mod start;
mod wasapi;

pub use capture::Microphone;
pub use hub::MicHub;
pub use playback::Speaker;
pub use source::MicStatus;
