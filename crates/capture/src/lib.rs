//! cc-capture: platform-neutral screen and input helpers, shared by the desktop
//! crates (GNOME/Wayland today, Windows later).
//!
//! * [`geometry`]: logical rectangles, fitting, crop/resize/JPEG encoding.
//! * [`layout`]: monitors, fractions of the frame and which monitor a point is on.
//! * [`frame`]: raw 32-bit frames and composing several monitors into one image.
//! * [`redact`]: blurring and labelling hidden apps before a picture is encoded.
//! * [`entry`]: whether text is typed, pasted or typed line by line.
//!
//! Pure code: pixels and numbers in, pixels and numbers out. No platform I/O.

pub mod entry;
pub mod frame;
pub mod geometry;
pub mod layout;
pub mod redact;
