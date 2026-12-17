//! Audio devices via cpal (ALSA → PipeWire on Ubuntu).

mod capture;
pub mod device;
mod hub;
mod playback;
pub mod resample;

pub use capture::Microphone;
pub use hub::MicHub;
pub use playback::Speaker;
