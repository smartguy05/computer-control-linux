//! Silent screen capture from the ScreenCast streams (no flash, no shutter sound).

pub mod frame;
pub mod redact;
mod stream;

pub use frame::{Frame, PixelFormat, compose};
pub use stream::ScreenCapture;
