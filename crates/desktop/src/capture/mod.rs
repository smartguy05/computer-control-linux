//! Silent screen capture from the ScreenCast streams (no flash, no shutter sound).

mod stream;

// Moved to cc-capture; kept here at the old paths.
pub use cc_capture::{frame, redact};

pub use frame::{Frame, PixelFormat, compose};
pub use stream::ScreenCapture;
