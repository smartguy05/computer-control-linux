//! Image preparation and coordinate mapping.

use cc_core::action::Point;
use cc_core::traits::Screenshot;
use cc_core::{CoreError, Result};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;

/// A rectangle in compositor logical coordinates (what the RemoteDesktop portal uses).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    /// Map a fraction of this rect to stream-local logical coordinates.
    /// Values are clamped inside the rect (never on its far edge).
    pub fn to_stream(&self, p: Point) -> (f64, f64) {
        let clamp = |v: f64, max: f64| (v.clamp(0.0, 1.0) * max).min((max - 1.0).max(0.0));
        (clamp(p.x, self.width), clamp(p.y, self.height))
    }

    /// Whether a global point lies inside (right and bottom edges excluded).
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// Bounding box of several rects. `None` when there are none.
    pub fn union(rects: impl IntoIterator<Item = LogicalRect>) -> Option<LogicalRect> {
        rects.into_iter().reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            LogicalRect {
                x,
                y,
                width: (a.x + a.width).max(b.x + b.width) - x,
                height: (a.y + a.height).max(b.y + b.height) - y,
            }
        })
    }
}

/// Size after fitting the longest side into `max_side` (never upscales).
pub fn fit(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= max_side || longest == 0 {
        return (width, height);
    }
    let scale = max_side as f64 / longest as f64;
    (
        ((width as f64 * scale).round() as u32).max(1),
        ((height as f64 * scale).round() as u32).max(1),
    )
}

/// Decode any supported image, optionally crop (physical pixels), downscale and JPEG-encode.
pub fn prepare(
    bytes: &[u8],
    crop: Option<(u32, u32, u32, u32)>,
    max_side: u32,
    quality: u8,
) -> Result<Screenshot> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| CoreError::Desktop(format!("bad screenshot: {e}")))?;
    prepare_image(img, crop, max_side, quality)
}

/// Like [`prepare`], for an image already in memory (screen-cast frames).
pub fn prepare_image(
    mut img: image::DynamicImage,
    crop: Option<(u32, u32, u32, u32)>,
    max_side: u32,
    quality: u8,
) -> Result<Screenshot> {
    if let Some((x, y, w, h)) = crop {
        let w = w.min(img.width().saturating_sub(x));
        let h = h.min(img.height().saturating_sub(y));
        if w > 0 && h > 0 {
            img = img.crop_imm(x, y, w, h);
        }
    }
    let (w, h) = fit(img.width(), img.height(), max_side);
    if (w, h) != (img.width(), img.height()) {
        img = img.resize_exact(w, h, FilterType::Triangle);
    }
    let rgb = img.to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, quality.clamp(30, 95))
        .encode_image(&rgb)
        .map_err(|e| CoreError::Desktop(format!("jpeg encode: {e}")))?;
    Ok(Screenshot {
        jpeg,
        width: w,
        height: h,
    })
}

/// [`prepare_image`] on the runtime's blocking pool (`spawn_blocking`), so the
/// resize and the JPEG encode (tens to hundreds of milliseconds on an old CPU)
/// never hold up a runtime worker that the microphone and the voice need. The
/// result is the same.
pub async fn prepare_image_async(
    img: image::DynamicImage,
    crop: Option<(u32, u32, u32, u32)>,
    max_side: u32,
    quality: u8,
) -> Result<Screenshot> {
    tokio::task::spawn_blocking(move || prepare_image(img, crop, max_side, quality))
        .await
        .map_err(|e| CoreError::Desktop(format!("screenshot encode stopped: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_longest_side() {
        assert_eq!(fit(3840, 2160, 1568), (1568, 882));
        assert_eq!(fit(800, 600, 1568), (800, 600));
        assert_eq!(fit(1000, 4000, 1000), (250, 1000));
    }

    #[test]
    fn maps_fractions_into_stream() {
        let r = LogicalRect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        assert_eq!(r.to_stream(Point { x: 0.5, y: 0.5 }), (960.0, 540.0));
        assert_eq!(r.to_stream(Point { x: 1.0, y: 1.0 }), (1919.0, 1079.0));
        assert_eq!(r.to_stream(Point { x: -1.0, y: 0.0 }), (0.0, 0.0));
    }

    #[test]
    fn prepares_jpeg() {
        let img = image::RgbImage::from_pixel(400, 200, image::Rgb([10, 200, 30]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let shot = prepare(&png, Some((0, 0, 200, 200)), 100, 80).unwrap();
        assert_eq!((shot.width, shot.height), (100, 100));
        assert_eq!(&shot.jpeg[..2], &[0xFF, 0xD8]);
    }
}
