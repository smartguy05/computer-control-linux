//! Blur the apps the user has hidden, before a screenshot is scaled and encoded.
//! Pure code: pixels in, pixels out.

use crate::geometry::LogicalRect;
use cc_core::privacy::{Area, Hidden};
use image::{Rgb, RgbImage, imageops};

/// A rectangle in image pixels: x, y, width, height.
pub type Pixels = (u32, u32, u32, u32);

/// One blurred block is at least this many pixels across, and at least 1/40 of the
/// image, so no text survives however sharp the screen is.
const MIN_CELL: u32 = 48;

/// `area` (desktop logical pixels) inside an image that shows `frame`, rounded
/// outwards and clipped to the image. `None` when it is not in the picture.
pub fn to_pixels(area: Area, frame: LogicalRect, width: u32, height: u32) -> Option<Pixels> {
    if frame.width <= 0.0 || frame.height <= 0.0 {
        return None;
    }
    let (sx, sy) = (
        f64::from(width) / frame.width,
        f64::from(height) / frame.height,
    );
    let clip = |v: f64, max: u32| v.clamp(0.0, f64::from(max)) as u32;
    let x0 = clip(((area.x - frame.x) * sx).floor(), width);
    let y0 = clip(((area.y - frame.y) * sy).floor(), height);
    let x1 = clip(((area.x + area.width - frame.x) * sx).ceil(), width);
    let y1 = clip(((area.y + area.height - frame.y) * sy).ceil(), height);
    (x1 > x0 && y1 > y0).then(|| (x0, y0, x1 - x0, y1 - y0))
}

/// Blur every hidden area of `img`, which shows `frame`, and label each with the
/// app's name.
pub fn redact(img: &mut RgbImage, frame: LogicalRect, hidden: &[Hidden]) {
    let (w, h) = img.dimensions();
    let cell = MIN_CELL.max(w.max(h) / 40);
    let mut labels = Vec::new();
    for item in hidden {
        if let Some(px) = to_pixels(item.area, frame, w, h) {
            blur(img, px, cell);
            labels.push((px, item.name.as_str()));
        }
    }
    // Labels last, so a neighbouring blur never smears one.
    for (px, name) in labels {
        label(img, px, name, h);
    }
}

/// Replace a region by a few soft blocks of its average colours.
fn blur(img: &mut RgbImage, (x, y, w, h): Pixels, cell: u32) {
    let part = imageops::crop_imm(img, x, y, w, h).to_image();
    let (cw, ch) = (w.div_ceil(cell).max(1), h.div_ceil(cell).max(1));
    let small = imageops::resize(&part, cw, ch, imageops::FilterType::Triangle);
    let small = imageops::blur(&small, 1.0);
    let big = imageops::resize(&small, w, h, imageops::FilterType::Triangle);
    imageops::replace(img, &big, i64::from(x), i64::from(y));
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// "Hidden: <name>" on a dark plate in the middle of the region, when it fits.
fn label(img: &mut RgbImage, (x, y, w, h): Pixels, name: &str, img_h: u32) {
    let text: String = format!("Hidden: {name}").chars().take(40).collect();
    let font = (f64::from(img_h) / 45.0).clamp(14.0, 64.0).round();
    let lw = (text.chars().count() as f64 * font * 0.62 + font * 1.6).ceil() as u32;
    let lh = (font * 2.0).ceil() as u32;
    if lw > w || lh > h {
        return;
    }
    let Some(plate) = render(&text, font, lw, lh) else {
        return;
    };
    let (ox, oy) = (x + (w - lw) / 2, y + (h - lh) / 2);
    for (px, py, p) in plate.enumerate_pixels() {
        let a = f32::from(p.0[3]) / 255.0;
        let Some(dst) = img.get_pixel_mut_checked(ox + px, oy + py) else {
            continue;
        };
        let mix = |fg: u8, bg: u8| (f32::from(fg) * a + f32::from(bg) * (1.0 - a)).round() as u8;
        *dst = Rgb([
            mix(p.0[0], dst.0[0]),
            mix(p.0[1], dst.0[1]),
            mix(p.0[2], dst.0[2]),
        ]);
    }
}

/// The label as straight-alpha RGBA, drawn with a system font. Without any font
/// the plate is still drawn, just empty.
fn render(text: &str, font: f64, w: u32, h: u32) -> Option<image::RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" rx="{r}" fill="#1e1e1e" fill-opacity="0.85"/><text x="{cx}" y="{ty}" font-family="sans-serif" font-size="{font}" font-weight="bold" text-anchor="middle" fill="#ffffff">{t}</text></svg>"##,
        r = font * 0.5,
        cx = f64::from(w) / 2.0,
        ty = f64::from(h) / 2.0 + font * 0.35,
        t = esc(text),
    );
    let fonts = usvg::FontdbResolver::system();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..usvg::Resolvers::default()
    };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for p in pixmap.pixels() {
        let c = p.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    image::RgbaImage::from_raw(w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: f64, h: f64) -> LogicalRect {
        LogicalRect {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
        }
    }

    /// Fine black and white stripes: the hardest thing to hide, like small text.
    fn stripes(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, _| {
            if x % 2 == 0 {
                Rgb([0, 0, 0])
            } else {
                Rgb([255, 255, 255])
            }
        })
    }

    fn hidden(x: f64, y: f64, w: f64, h: f64) -> Hidden {
        Hidden {
            area: Area::new(x, y, w, h),
            app: "org.signal.Signal".into(),
            name: "Signal".into(),
        }
    }

    #[test]
    fn maps_logical_areas_to_pixels_of_the_frame() {
        // A 2× screen: 1000×500 logical is 2000×1000 px.
        let f = frame(1000.0, 500.0);
        assert_eq!(
            to_pixels(Area::new(100.0, 50.0, 200.0, 100.0), f, 2000, 1000),
            Some((200, 100, 400, 200))
        );
        // Partly off the frame: clipped. Entirely off: nothing.
        assert_eq!(
            to_pixels(Area::new(-50.0, -50.0, 100.0, 100.0), f, 2000, 1000),
            Some((0, 0, 100, 100))
        );
        assert_eq!(
            to_pixels(Area::new(2000.0, 0.0, 10.0, 10.0), f, 2000, 1000),
            None
        );
        // A frame that starts at the second monitor.
        let second = LogicalRect {
            x: 1000.0,
            y: 0.0,
            width: 1000.0,
            height: 500.0,
        };
        assert_eq!(
            to_pixels(Area::new(1100.0, 0.0, 100.0, 100.0), second, 1000, 500),
            Some((100, 0, 100, 100))
        );
        // Fractions round outwards.
        assert_eq!(
            to_pixels(Area::new(10.4, 10.4, 10.2, 10.2), f, 1000, 500),
            Some((10, 10, 11, 11))
        );
    }

    #[test]
    fn the_hidden_area_loses_its_detail_and_the_rest_is_untouched() {
        let mut img = stripes(800, 600);
        let before = img.clone();
        redact(
            &mut img,
            frame(800.0, 600.0),
            &[hidden(100.0, 100.0, 400.0, 100.0)],
        );
        // Inside (above the label plate in the middle): no stripes left, every
        // pixel is near mid grey.
        for x in 110..490 {
            let p = img.get_pixel(x, 108).0;
            assert!(p.iter().all(|c| (90..=165).contains(c)), "{x}: {p:?}");
        }
        // Outside: bit for bit the same.
        for (x, y, p) in img.enumerate_pixels() {
            let inside = (100..500).contains(&x) && (100..200).contains(&y);
            if !inside {
                assert_eq!(p, before.get_pixel(x, y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn a_big_enough_area_gets_a_dark_label_plate() {
        let mut img = RgbImage::from_pixel(1200, 900, Rgb([240, 240, 240]));
        redact(
            &mut img,
            frame(1200.0, 900.0),
            &[hidden(100.0, 100.0, 800.0, 600.0)],
        );
        // Left part of the plate, in the middle of the area: dark, not the blur.
        let p = img.get_pixel(500 - 100, 400).0;
        assert!(p.iter().all(|c| *c < 120), "{p:?}");
        // Far from the middle: only the (light) blur.
        assert!(img.get_pixel(150, 150).0.iter().all(|c| *c > 200));
    }

    #[test]
    fn areas_off_the_picture_are_ignored() {
        let mut img = stripes(100, 100);
        let before = img.clone();
        redact(
            &mut img,
            frame(100.0, 100.0),
            &[hidden(500.0, 500.0, 50.0, 50.0)],
        );
        assert_eq!(img, before);
    }
}
