//! Blur the apps the user has hidden, before a screenshot is scaled and encoded.
//!
//! STUB (phase C2, TDD red): replaced by the file moved from cc-desktop.

use crate::geometry::LogicalRect;
use cc_core::privacy::{Area, Hidden};
use image::RgbImage;

/// A rectangle in image pixels: x, y, width, height.
pub type Pixels = (u32, u32, u32, u32);

pub fn to_pixels(_area: Area, _frame: LogicalRect, _width: u32, _height: u32) -> Option<Pixels> {
    todo!("moved from cc-desktop")
}

pub fn redact(_img: &mut RgbImage, _frame: LogicalRect, _hidden: &[Hidden]) {
    todo!("moved from cc-desktop")
}
