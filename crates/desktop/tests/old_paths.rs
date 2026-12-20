//! The helpers moved to cc-capture are still reachable at their old cc-desktop
//! paths, and those paths name the very same items (re-exports, not copies).

use std::any::TypeId;

fn same<A: 'static, B: 'static>() -> bool {
    TypeId::of::<A>() == TypeId::of::<B>()
}

#[test]
fn old_type_paths_are_the_shared_types() {
    assert!(same::<
        cc_desktop::geometry::LogicalRect,
        cc_capture::geometry::LogicalRect,
    >());
    assert!(same::<
        cc_desktop::layout::SharedStream,
        cc_capture::layout::SharedStream,
    >());
    assert!(same::<
        cc_desktop::capture::frame::Frame,
        cc_capture::frame::Frame,
    >());
    assert!(same::<
        cc_desktop::capture::frame::PixelFormat,
        cc_capture::frame::PixelFormat,
    >());
    assert!(same::<cc_desktop::capture::Frame, cc_capture::frame::Frame>());
    assert!(same::<
        cc_desktop::capture::PixelFormat,
        cc_capture::frame::PixelFormat,
    >());
    assert!(same::<
        cc_desktop::capture::redact::Pixels,
        cc_capture::redact::Pixels,
    >());
    assert!(same::<
        cc_desktop::input::entry::Entry,
        cc_capture::entry::Entry,
    >());
    assert_eq!(
        cc_desktop::input::entry::TYPE_MAX,
        cc_capture::entry::TYPE_MAX
    );
}

fn old_rect(x: f64, y: f64, width: f64, height: f64) -> cc_desktop::geometry::LogicalRect {
    cc_desktop::geometry::LogicalRect {
        x,
        y,
        width,
        height,
    }
}

fn new_rect(x: f64, y: f64, width: f64, height: f64) -> cc_capture::geometry::LogicalRect {
    cc_capture::geometry::LogicalRect {
        x,
        y,
        width,
        height,
    }
}

/// Both paths give the same answers. Values are built on each side so this
/// compiles before the move too; once the old paths are re-exports the two
/// sides are literally the same calls.
#[test]
fn old_function_paths_agree_with_the_shared_ones() {
    use cc_capture as new;
    use cc_core::action::Point;
    use cc_desktop as old;

    assert_eq!(
        old::geometry::fit(4000, 2000, 1000),
        new::geometry::fit(4000, 2000, 1000)
    );

    let p = Point { x: 0.25, y: 0.5 };
    assert_eq!(
        old::layout::to_global(old_rect(0.0, 0.0, 200.0, 100.0), p),
        new::layout::to_global(new_rect(0.0, 0.0, 200.0, 100.0), p)
    );
    let old_streams = [old::layout::SharedStream {
        node: 7,
        rect: old_rect(0.0, 0.0, 200.0, 100.0),
    }];
    let new_streams = [new::layout::SharedStream {
        node: 7,
        rect: new_rect(0.0, 0.0, 200.0, 100.0),
    }];
    assert_eq!(
        old::layout::locate(&old_streams, 5.0, 5.0),
        new::layout::locate(&new_streams, 5.0, 5.0)
    );

    let old_frame = old::capture::Frame {
        width: 1,
        height: 1,
        stride: 4,
        format: old::capture::PixelFormat::Bgrx,
        data: vec![3, 2, 1, 0],
    };
    let new_frame = new::frame::Frame {
        width: 1,
        height: 1,
        stride: 4,
        format: new::frame::PixelFormat::Bgrx,
        data: vec![3, 2, 1, 0],
    };
    assert_eq!(
        old::capture::compose(&[(old_rect(0.0, 0.0, 1.0, 1.0), &old_frame)]),
        new::frame::compose(&[(new_rect(0.0, 0.0, 1.0, 1.0), &new_frame)])
    );

    let area = cc_core::privacy::Area::new(0.0, 0.0, 10.0, 10.0);
    assert_eq!(
        old::capture::redact::to_pixels(area, old_rect(0.0, 0.0, 200.0, 100.0), 200, 100),
        new::redact::to_pixels(area, new_rect(0.0, 0.0, 200.0, 100.0), 200, 100)
    );

    for text in ["hi", "a\nb", &"x".repeat(80)] {
        for can_paste in [false, true] {
            assert_eq!(
                format!("{:?}", old::input::entry::plan_entry(text, can_paste)),
                format!("{:?}", new::entry::plan_entry(text, can_paste))
            );
        }
    }
    for id in ["kitty", "org.gnome.Ptyxis.desktop", "firefox"] {
        assert_eq!(
            old::input::entry::is_terminal(id),
            new::entry::is_terminal(id)
        );
    }
    assert_eq!(
        old::input::entry::paste_chord(true),
        new::entry::paste_chord(true)
    );
    assert_eq!(
        old::input::entry::normalize("a\r\nb"),
        new::entry::normalize("a\r\nb")
    );
}
