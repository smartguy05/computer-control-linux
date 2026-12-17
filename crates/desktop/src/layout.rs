//! Map screenshot fractions onto the shared monitors.
//!
//! The model sees one image that may span several monitors (the "frame"). A fraction of
//! that frame becomes a global logical point, and input goes to the shared ScreenCast
//! stream (monitor) under it, in that stream's local coordinates.

use crate::geometry::LogicalRect;
use cc_core::action::Point;

/// One monitor shared through the RemoteDesktop session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedStream {
    /// PipeWire node id (absolute pointer motion is relative to it).
    pub node: u32,
    /// The monitor in global logical coordinates.
    pub rect: LogicalRect,
}

/// Global logical point for a fraction of `frame`, kept inside the frame.
pub fn to_global(frame: LogicalRect, p: Point) -> (f64, f64) {
    let axis =
        |v: f64, start: f64, len: f64| start + (v.clamp(0.0, 1.0) * len).min((len - 1.0).max(0.0));
    (
        axis(p.x, frame.x, frame.width),
        axis(p.y, frame.y, frame.height),
    )
}

/// The stream under a global point, with stream-local coordinates.
/// `None` when the point is not on any shared monitor.
pub fn locate(streams: &[SharedStream], gx: f64, gy: f64) -> Option<(u32, f64, f64)> {
    streams
        .iter()
        .find(|s| s.rect.contains(gx, gy))
        .map(|s| (s.node, gx - s.rect.x, gy - s.rect.y))
}

/// Bounding box of all shared monitors.
pub fn bounds(streams: &[SharedStream]) -> Option<LogicalRect> {
    LogicalRect::union(streams.iter().map(|s| s.rect))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> LogicalRect {
        LogicalRect {
            x,
            y,
            width,
            height,
        }
    }

    /// A 1440×900 laptop (scale 2) left of a 1920×1080 external monitor.
    fn two() -> Vec<SharedStream> {
        vec![
            SharedStream {
                node: 41,
                rect: rect(0.0, 0.0, 1440.0, 900.0),
            },
            SharedStream {
                node: 42,
                rect: rect(1440.0, 0.0, 1920.0, 1080.0),
            },
        ]
    }

    #[test]
    fn frame_spans_both_monitors() {
        assert_eq!(bounds(&two()), Some(rect(0.0, 0.0, 3360.0, 1080.0)));
        assert_eq!(bounds(&[]), None);
    }

    #[test]
    fn routes_each_point_to_the_monitor_under_it() {
        let s = two();
        let frame = bounds(&s).unwrap();
        // Left quarter: on the laptop.
        let (x, y) = to_global(frame, Point { x: 0.25, y: 0.5 });
        assert_eq!(locate(&s, x, y), Some((41, 840.0, 540.0)));
        // Right three quarters: on the external monitor, in its local coordinates.
        let (x, y) = to_global(frame, Point { x: 0.75, y: 0.5 });
        assert_eq!(locate(&s, x, y), Some((42, 1080.0, 540.0)));
        // The far corner stays inside the frame.
        let (x, y) = to_global(frame, Point { x: 1.0, y: 1.0 });
        assert_eq!(locate(&s, x, y), Some((42, 1919.0, 1079.0)));
    }

    #[test]
    fn gap_below_the_shorter_monitor_is_not_a_target() {
        let s = two();
        let frame = bounds(&s).unwrap();
        // y = 0.95 of 1080 = 1026: below the 900 px tall laptop.
        let (x, y) = to_global(frame, Point { x: 0.1, y: 0.95 });
        assert_eq!(locate(&s, x, y), None);
    }

    #[test]
    fn single_monitor_matches_the_old_mapping() {
        let s = [SharedStream {
            node: 7,
            rect: rect(1440.0, 0.0, 1920.0, 1080.0),
        }];
        let frame = bounds(&s).unwrap();
        let (x, y) = to_global(frame, Point { x: 0.5, y: 0.5 });
        assert_eq!(locate(&s, x, y), Some((7, 960.0, 540.0)));
    }

    #[test]
    fn unshared_monitor_is_not_a_target() {
        let s = [SharedStream {
            node: 7,
            rect: rect(1440.0, 0.0, 1920.0, 1080.0),
        }];
        // Frame covers the whole desktop (screenshot taken before input connected).
        let frame = rect(0.0, 0.0, 3360.0, 1080.0);
        let (x, y) = to_global(frame, Point { x: 0.1, y: 0.5 });
        assert_eq!(locate(&s, x, y), None);
    }
}
