//! Which frames a screenshot may use: fresh ones, or the last ones after a short
//! wait, and never those of a stream GNOME ended (they are stale, often black).

use cc_capture::frame::Frame;
use cc_core::CoreError;
use pipewire as pw;
use std::collections::HashMap;

/// The error text of a capture whose stream or session GNOME ended.
const ENDED: &str = "the screen cast ended";

/// The error of a capture whose stream or session GNOME ended.
pub fn ended_error() -> CoreError {
    CoreError::Desktop(format!("screen cast: {ENDED}"))
}

/// Whether `e` says the screen cast ended, so the session must be replaced.
pub fn is_ended_error(e: &CoreError) -> bool {
    matches!(e, CoreError::Desktop(m) if m.contains(ENDED))
}

/// Whether a stream going from `old` to `new` has ended for good.
pub(super) fn stream_ended(old: &pw::stream::StreamState, new: &pw::stream::StreamState) -> bool {
    use pw::stream::StreamState as S;
    match new {
        S::Error(_) => true,
        S::Unconnected => matches!(old, S::Streaming | S::Paused),
        _ => false,
    }
}

/// What [`ScreenCapture::grab`] can hand back now.
#[derive(Debug)]
pub(super) enum Pick {
    Ready(Vec<Frame>),
    Wait,
    Ended,
}

/// Frames for every node, once each has one newer than `before` or `waited` long
/// enough. Never a frame of an ended capture: it is stale and no new one comes.
pub(super) fn pick(
    frames: &HashMap<u32, (u64, Frame)>,
    nodes: &[u32],
    before: u64,
    waited: bool,
    ended: bool,
) -> Pick {
    if ended {
        return Pick::Ended;
    }
    let all = nodes.iter().all(|n| frames.contains_key(n));
    let fresh = nodes
        .iter()
        .all(|n| frames.get(n).is_some_and(|(seq, _)| *seq > before));
    if all && (fresh || waited) {
        return Pick::Ready(nodes.iter().map(|n| frames[n].1.clone()).collect());
    }
    Pick::Wait
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_capture::frame::PixelFormat;
    use pw::stream::StreamState as S;

    fn frame() -> Frame {
        Frame {
            width: 1,
            height: 1,
            stride: 4,
            format: PixelFormat::Bgrx,
            data: vec![0; 4],
        }
    }

    #[test]
    fn an_ended_capture_gives_no_stale_frame() {
        // Regression (2026-12-21): GNOME closed the session after a lock and every
        // screenshot after that was the last, black, frame.
        let frames = HashMap::from([(7, (5, frame()))]);
        assert!(matches!(pick(&frames, &[7], 1, true, true), Pick::Ended));
        assert!(matches!(
            pick(&frames, &[7], 1, true, false),
            Pick::Ready(_)
        ));
    }

    #[test]
    fn a_still_screen_returns_its_last_frame_after_the_wait() {
        let frames = HashMap::from([(7, (5, frame()))]);
        assert!(matches!(pick(&frames, &[7], 5, false, false), Pick::Wait));
        assert!(matches!(
            pick(&frames, &[7], 5, true, false),
            Pick::Ready(_)
        ));
        assert!(matches!(pick(&frames, &[7, 8], 0, true, false), Pick::Wait));
    }

    #[test]
    fn an_ended_capture_is_told_apart_from_other_failures() {
        assert!(is_ended_error(&ended_error()));
        assert!(!is_ended_error(&CoreError::Desktop(
            "screen cast: no frames received".into()
        )));
    }

    #[test]
    fn a_stream_that_stops_after_streaming_has_ended() {
        assert!(stream_ended(&S::Streaming, &S::Unconnected));
        assert!(stream_ended(&S::Paused, &S::Unconnected));
        assert!(stream_ended(&S::Streaming, &S::Error("gone".into())));
        assert!(!stream_ended(&S::Unconnected, &S::Connecting));
        assert!(!stream_ended(&S::Connecting, &S::Unconnected));
        assert!(!stream_ended(&S::Streaming, &S::Paused));
    }
}
