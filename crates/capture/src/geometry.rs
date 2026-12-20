//! Image preparation and coordinate mapping.
//!
//! STUB (phase C2, TDD red): replaced by the file moved from cc-desktop.

use cc_core::Result;
use cc_core::action::Point;
use cc_core::traits::Screenshot;

/// A rectangle in compositor logical coordinates (what the RemoteDesktop portal uses).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    pub fn to_stream(&self, _p: Point) -> (f64, f64) {
        todo!("moved from cc-desktop")
    }

    pub fn contains(&self, _x: f64, _y: f64) -> bool {
        todo!("moved from cc-desktop")
    }

    pub fn union(_rects: impl IntoIterator<Item = LogicalRect>) -> Option<LogicalRect> {
        todo!("moved from cc-desktop")
    }
}

pub fn fit(_width: u32, _height: u32, _max_side: u32) -> (u32, u32) {
    todo!("moved from cc-desktop")
}

pub fn prepare(
    _bytes: &[u8],
    _crop: Option<(u32, u32, u32, u32)>,
    _max_side: u32,
    _quality: u8,
) -> Result<Screenshot> {
    todo!("moved from cc-desktop")
}

pub fn prepare_image(
    _img: image::DynamicImage,
    _crop: Option<(u32, u32, u32, u32)>,
    _max_side: u32,
    _quality: u8,
) -> Result<Screenshot> {
    todo!("moved from cc-desktop")
}
