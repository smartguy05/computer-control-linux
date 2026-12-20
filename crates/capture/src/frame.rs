//! Raw video frames from the screen-cast stream, and turning them into one image of
//! the shared monitors. Pure code, so it is unit-tested without PipeWire.

use crate::geometry::LogicalRect;
use image::{RgbImage, imageops};

/// Byte order of a 32-bit pixel as PipeWire names it (`BGRx` = bytes B, G, R, x).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Bgrx,
    Rgbx,
    Xrgb,
    Xbgr,
}

impl PixelFormat {
    /// Offsets of R, G, B within a 4-byte pixel.
    fn rgb_offsets(self) -> (usize, usize, usize) {
        match self {
            Self::Bgrx => (2, 1, 0),
            Self::Rgbx => (0, 1, 2),
            Self::Xrgb => (1, 2, 3),
            Self::Xbgr => (3, 2, 1),
        }
    }
}

/// One captured frame (tightly copied out of the PipeWire buffer).
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Bytes per row (may be larger than width × 4).
    pub stride: usize,
    pub format: PixelFormat,
    pub data: Vec<u8>,
}

impl Frame {
    pub fn to_rgb(&self) -> Option<RgbImage> {
        let (r, g, b) = self.format.rgb_offsets();
        let row = self.width as usize * 4;
        if self.stride < row || self.data.len() < self.stride * (self.height as usize - 1) + row {
            return None;
        }
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize * 3);
        for y in 0..self.height as usize {
            let line = &self.data[y * self.stride..y * self.stride + row];
            for px in line.as_chunks::<4>().0 {
                out.extend_from_slice(&[px[r], px[g], px[b]]);
            }
        }
        RgbImage::from_raw(self.width, self.height, out)
    }
}

/// Lay the monitors' frames out as in Settings › Displays, at the sharpest monitor's
/// pixel density, so fractions of the result map onto the union of `rects`.
pub fn compose(parts: &[(LogicalRect, &Frame)]) -> Option<RgbImage> {
    let union = LogicalRect::union(parts.iter().map(|(r, _)| *r))?;
    let scale = parts
        .iter()
        .map(|(r, f)| f.width as f64 / r.width.max(1.0))
        .fold(1.0f64, f64::max);
    let w = (union.width * scale).round() as u32;
    let h = (union.height * scale).round() as u32;
    if parts.len() == 1 {
        let img = parts[0].1.to_rgb()?;
        return Some(if img.dimensions() == (w, h) {
            img
        } else {
            imageops::resize(&img, w, h, imageops::FilterType::Triangle)
        });
    }
    let mut canvas = RgbImage::new(w.max(1), h.max(1));
    for (rect, frame) in parts {
        let img = frame.to_rgb()?;
        let tw = (rect.width * scale).round() as u32;
        let th = (rect.height * scale).round() as u32;
        let img = if img.dimensions() == (tw, th) {
            img
        } else {
            imageops::resize(&img, tw, th, imageops::FilterType::Triangle)
        };
        let x = ((rect.x - union.x) * scale).round() as i64;
        let y = ((rect.y - union.y) * scale).round() as i64;
        imageops::replace(&mut canvas, &img, x, y);
    }
    Some(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, format: PixelFormat, rgb: [u8; 3], pad: usize) -> Frame {
        let px = match format {
            PixelFormat::Bgrx => [rgb[2], rgb[1], rgb[0], 0],
            PixelFormat::Rgbx => [rgb[0], rgb[1], rgb[2], 0],
            PixelFormat::Xrgb => [0, rgb[0], rgb[1], rgb[2]],
            PixelFormat::Xbgr => [0, rgb[2], rgb[1], rgb[0]],
        };
        let stride = w as usize * 4 + pad;
        let mut data = Vec::new();
        for _ in 0..h {
            for _ in 0..w {
                data.extend_from_slice(&px);
            }
            data.extend(std::iter::repeat_n(0xEE, pad));
        }
        Frame {
            width: w,
            height: h,
            stride,
            format,
            data,
        }
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> LogicalRect {
        LogicalRect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn converts_every_byte_order_and_skips_stride_padding() {
        for f in [
            PixelFormat::Bgrx,
            PixelFormat::Rgbx,
            PixelFormat::Xrgb,
            PixelFormat::Xbgr,
        ] {
            let img = solid(3, 2, f, [10, 20, 30], 8).to_rgb().unwrap();
            assert_eq!(img.dimensions(), (3, 2));
            assert!(img.pixels().all(|p| p.0 == [10, 20, 30]), "{f:?}");
        }
    }

    #[test]
    fn short_buffers_are_rejected() {
        let mut f = solid(4, 4, PixelFormat::Bgrx, [1, 2, 3], 0);
        f.data.truncate(10);
        assert!(f.to_rgb().is_none());
    }

    #[test]
    fn composes_side_by_side_monitors_at_the_highest_density() {
        // Left: 100×50 logical at 2× (200×100 px). Right: 100×50 logical at 1×.
        let left = solid(200, 100, PixelFormat::Bgrx, [255, 0, 0], 0);
        let right = solid(100, 50, PixelFormat::Bgrx, [0, 0, 255], 0);
        let img = compose(&[
            (rect(0.0, 0.0, 100.0, 50.0), &left),
            (rect(100.0, 0.0, 100.0, 50.0), &right),
        ])
        .unwrap();
        assert_eq!(img.dimensions(), (400, 100));
        assert_eq!(img.get_pixel(10, 10).0, [255, 0, 0]);
        assert_eq!(img.get_pixel(390, 90).0, [0, 0, 255]);
    }

    #[test]
    fn single_monitor_is_passed_through() {
        let f = solid(64, 32, PixelFormat::Rgbx, [9, 8, 7], 0);
        let img = compose(&[(rect(0.0, 0.0, 64.0, 32.0), &f)]).unwrap();
        assert_eq!(img.dimensions(), (64, 32));
    }
}
