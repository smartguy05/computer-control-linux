//! Map screenshot fractions onto the shared monitors.
//!
//! The model sees one image that may span several monitors (the "frame"). A fraction of
//! that frame becomes a global logical point, and input goes to the shared ScreenCast
//! stream (monitor) under it, in that stream's local coordinates.

use crate::geometry::LogicalRect;
use cc_core::action::{Point, Rect};
use cc_core::traits::MonitorInfo;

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

/// Monitors in the order the model counts them: left to right, then top to bottom.
pub fn ordered(mut rects: Vec<LogicalRect>) -> Vec<LogicalRect> {
    rects.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    rects
}

/// Monitor `index` (from 1) of [`ordered`] rects.
pub fn pick(rects: &[LogicalRect], index: usize) -> Option<LogicalRect> {
    rects.get(index.checked_sub(1)?).copied()
}

/// Describe [`ordered`] monitors for the model. `primary` is the primary one's rect.
pub fn describe(rects: &[LogicalRect], primary: Option<LogicalRect>) -> Vec<MonitorInfo> {
    let side_by_side = rects.windows(2).all(|w| w[1].x > w[0].x);
    let stacked = rects.windows(2).all(|w| w[1].y > w[0].y);
    let words: [&str; 3] = if side_by_side {
        ["left", "middle", "right"]
    } else if stacked {
        ["top", "middle", "bottom"]
    } else {
        ["", "", ""]
    };
    let last = rects.len().saturating_sub(1);
    rects
        .iter()
        .enumerate()
        .map(|(i, r)| MonitorInfo {
            index: i + 1,
            width: r.width.round() as u32,
            height: r.height.round() as u32,
            position: match i {
                _ if last == 0 => "",
                0 => words[0],
                i if i == last => words[2],
                _ => words[1],
            }
            .to_string(),
            primary: rects.len() > 1 && primary == Some(*r),
        })
        .collect()
}

/// `frame` as fractions of the whole desktop `all`.
pub fn fraction_of(frame: LogicalRect, all: LogicalRect) -> Rect {
    if all.width <= 0.0 || all.height <= 0.0 {
        return Rect::FULL;
    }
    Rect {
        x: (frame.x - all.x) / all.width,
        y: (frame.y - all.y) / all.height,
        width: frame.width / all.width,
        height: frame.height / all.height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_monitors_from_the_left() {
        let s = two();
        let rects = ordered(vec![s[1].rect, s[0].rect]);
        assert_eq!(rects, [s[0].rect, s[1].rect]);
        assert_eq!(pick(&rects, 2), Some(s[1].rect));
        assert_eq!(pick(&rects, 0), None);
        assert_eq!(pick(&rects, 3), None);
        let info = describe(&rects, Some(s[0].rect));
        assert_eq!(info[0].describe(), "monitor 1 (1440×900, left, primary)");
        assert_eq!(info[1].describe(), "monitor 2 (1920×1080, right)");
        // One monitor needs no words.
        assert_eq!(
            describe(&rects[..1], None)[0].describe(),
            "monitor 1 (1440×900)"
        );
        // Stacked monitors.
        let stacked = [rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 100.0)];
        assert_eq!(describe(&stacked, None)[1].position, "bottom");
    }

    #[test]
    fn a_monitor_is_a_fraction_of_the_desktop() {
        let s = two();
        let all = bounds(&s).unwrap();
        let f = fraction_of(s[1].rect, all);
        assert!((f.x - 1440.0 / 3360.0).abs() < 1e-9 && f.y == 0.0);
        assert!((f.width - 1920.0 / 3360.0).abs() < 1e-9 && f.height == 1.0);
        // The middle of the right monitor is 2400 px across the desktop.
        let p = f.point(Point { x: 0.5, y: 0.5 });
        assert!((p.x * 3360.0 - 2400.0).abs() < 1e-6);
        assert_eq!(fraction_of(all, all), Rect::FULL);
        // The laptop is shorter than the desktop.
        assert!((fraction_of(s[0].rect, all).height - 900.0 / 1080.0).abs() < 1e-9);
    }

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
