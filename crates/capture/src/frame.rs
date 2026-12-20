//! Raw video frames and composing the monitors into one image.
//!
//! STUB (phase C2, TDD red): replaced by the file moved from cc-desktop.

use crate::geometry::LogicalRect;
use image::RgbImage;

/// Byte order of a 32-bit pixel (`BGRx` = bytes B, G, R, x).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Bgrx,
    Rgbx,
    Xrgb,
    Xbgr,
}

/// One captured frame.
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub format: PixelFormat,
    pub data: Vec<u8>,
}

impl Frame {
    pub fn to_rgb(&self) -> Option<RgbImage> {
        todo!("moved from cc-desktop")
    }
}

pub fn compose(_parts: &[(LogicalRect, &Frame)]) -> Option<RgbImage> {
    todo!("moved from cc-desktop")
}
