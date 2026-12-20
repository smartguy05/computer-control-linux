//! The shared helpers are usable on their own, without cc-desktop (and so without
//! PipeWire, D-Bus or GTK): this is what a Windows desktop crate builds on.

use cc_capture::entry::{Entry, TYPE_MAX, is_terminal, normalize, paste_chord, plan_entry};
use cc_capture::frame::{Frame, PixelFormat, compose};
use cc_capture::geometry::{LogicalRect, fit, prepare, prepare_image};
use cc_capture::layout::{
    SharedStream, bounds, describe, fraction_of, locate, ordered, pick, to_global,
};
use cc_capture::redact::{Pixels, redact, to_pixels};
use cc_core::action::keys::Modifier;
use cc_core::action::{Point, Rect};
use cc_core::privacy::{Area, Hidden};
use image::{Rgb, RgbImage};

fn rect(x: f64, y: f64, width: f64, height: f64) -> LogicalRect {
    LogicalRect {
        x,
        y,
        width,
        height,
    }
}

/// A solid BGRx frame.
fn solid(w: u32, h: u32, [r, g, b]: [u8; 3]) -> Frame {
    let data = (0..w * h).flat_map(|_| [b, g, r, 0]).collect();
    Frame {
        width: w,
        height: h,
        stride: w as usize * 4,
        format: PixelFormat::Bgrx,
        data,
    }
}

#[test]
fn two_monitors_compose_into_one_picture() {
    let red = solid(4, 2, [255, 0, 0]);
    let blue = solid(4, 2, [0, 0, 255]);
    let img = compose(&[
        (rect(0.0, 0.0, 4.0, 2.0), &red),
        (rect(4.0, 0.0, 4.0, 2.0), &blue),
    ])
    .expect("an image");
    assert_eq!(img.dimensions(), (8, 2));
    assert_eq!(img.get_pixel(0, 0), &Rgb([255, 0, 0]));
    assert_eq!(img.get_pixel(7, 1), &Rgb([0, 0, 255]));
    assert_eq!(red.to_rgb().expect("rgb").dimensions(), (4, 2));
}

#[test]
fn a_hidden_area_is_blurred_and_the_rest_is_untouched() {
    let mut img = RgbImage::from_fn(400, 200, |x, _| {
        if x % 2 == 0 {
            Rgb([0, 0, 0])
        } else {
            Rgb([255, 255, 255])
        }
    });
    let before = img.clone();
    let frame = rect(0.0, 0.0, 400.0, 200.0);
    let area = Area::new(0.0, 0.0, 200.0, 200.0);
    let px: Option<Pixels> = to_pixels(area, frame, 400, 200);
    assert_eq!(px, Some((0, 0, 200, 200)));
    redact(
        &mut img,
        frame,
        &[Hidden {
            area,
            app: "org.signal.Signal".into(),
            name: "Signal".into(),
        }],
    );
    // Near the top of the hidden half (above any label plate) the stripes are gone.
    let p = img.get_pixel(50, 4).0;
    assert!(p.iter().all(|c| (90..=165).contains(c)), "{p:?}");
    // The other half is bit for bit the same.
    for x in 200..400 {
        assert_eq!(img.get_pixel(x, 100), before.get_pixel(x, 100), "{x}");
    }
}

#[test]
fn text_is_typed_or_pasted() {
    assert_eq!(TYPE_MAX, 60);
    assert_eq!(plan_entry("hello", true), Entry::Type);
    assert_eq!(plan_entry(&"x".repeat(TYPE_MAX + 1), true), Entry::Paste);
    assert_eq!(plan_entry("a\nb", false), Entry::Lines);
    assert_eq!(normalize("a\r\nb\rc"), "a\nb\nc");
    assert!(is_terminal("org.gnome.Ptyxis.desktop"));
    assert!(!is_terminal("org.gnome.TextEditor"));
    assert!(paste_chord(true).modifiers.contains(&Modifier::Shift));
    assert!(!paste_chord(false).modifiers.contains(&Modifier::Shift));
}

#[test]
fn geometry_fits_maps_and_encodes() {
    assert_eq!(fit(4000, 2000, 1000), (1000, 500));
    let r = rect(0.0, 0.0, 100.0, 50.0);
    assert_eq!(r.to_stream(Point { x: 0.5, y: 0.5 }), (50.0, 25.0));
    assert!(r.contains(10.0, 10.0));
    assert_eq!(
        LogicalRect::union([r, rect(100.0, 0.0, 100.0, 50.0)]),
        Some(rect(0.0, 0.0, 200.0, 50.0))
    );
    let img = image::DynamicImage::ImageRgb8(RgbImage::new(64, 32));
    let shot = prepare_image(img.clone(), None, 32, 80).expect("a screenshot");
    assert_eq!((shot.width, shot.height), (32, 16));
    assert!(shot.jpeg.starts_with(&[0xFF, 0xD8]));
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("png");
    let shot = prepare(&png, Some((0, 0, 16, 16)), 100, 80).expect("a screenshot");
    assert_eq!((shot.width, shot.height), (16, 16));
}

#[test]
fn layout_finds_monitors_and_fractions() {
    let left = rect(0.0, 0.0, 100.0, 100.0);
    let right = rect(100.0, 0.0, 100.0, 100.0);
    let streams = [
        SharedStream {
            node: 1,
            rect: left,
        },
        SharedStream {
            node: 2,
            rect: right,
        },
    ];
    let all = bounds(&streams).expect("bounds");
    assert_eq!(all, rect(0.0, 0.0, 200.0, 100.0));
    let (gx, gy) = to_global(all, Point { x: 0.75, y: 0.5 });
    assert_eq!(locate(&streams, gx, gy), Some((2, 50.0, 50.0)));
    let rects = ordered(vec![right, left]);
    assert_eq!(pick(&rects, 1), Some(left));
    let info = describe(&rects, Some(right));
    assert_eq!(info[1].position, "right");
    assert!(info[1].primary);
    let part: Rect = fraction_of(right, all);
    assert_eq!((part.x, part.width), (0.5, 0.5));
}
