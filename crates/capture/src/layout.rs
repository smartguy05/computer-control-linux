//! Map screenshot fractions onto the shared monitors.
//!
//! STUB (phase C2, TDD red): replaced by the file moved from cc-desktop.

use crate::geometry::LogicalRect;
use cc_core::action::{Point, Rect};
use cc_core::traits::MonitorInfo;

/// One monitor shared through the RemoteDesktop session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedStream {
    pub node: u32,
    pub rect: LogicalRect,
}

pub fn to_global(_frame: LogicalRect, _p: Point) -> (f64, f64) {
    todo!("moved from cc-desktop")
}

pub fn locate(_streams: &[SharedStream], _gx: f64, _gy: f64) -> Option<(u32, f64, f64)> {
    todo!("moved from cc-desktop")
}

pub fn bounds(_streams: &[SharedStream]) -> Option<LogicalRect> {
    todo!("moved from cc-desktop")
}

pub fn ordered(_rects: Vec<LogicalRect>) -> Vec<LogicalRect> {
    todo!("moved from cc-desktop")
}

pub fn pick(_rects: &[LogicalRect], _index: usize) -> Option<LogicalRect> {
    todo!("moved from cc-desktop")
}

pub fn describe(_rects: &[LogicalRect], _primary: Option<LogicalRect>) -> Vec<MonitorInfo> {
    todo!("moved from cc-desktop")
}

pub fn fraction_of(_frame: LogicalRect, _all: LogicalRect) -> Rect {
    todo!("moved from cc-desktop")
}
