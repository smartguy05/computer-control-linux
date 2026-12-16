//! Audio devices via cpal (ALSA → PipeWire on Ubuntu).

mod capture;
mod playback;
pub mod resample;

pub use capture::Microphone;
pub use playback::Speaker;
