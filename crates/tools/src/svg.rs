//! Shared SVG helpers: escaping, palette, and PNG rendering via resvg.

use cc_core::{CoreError, Result};
use std::path::{Path, PathBuf};

/// Colour-blind-friendly categorical palette (Okabe–Ito).
pub const PALETTE: [&str; 8] = [
    "#0072B2", "#E69F00", "#009E73", "#D55E00", "#CC79A7", "#56B4E9", "#F0E442", "#000000",
];

/// Escape text for SVG content and attributes.
pub fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Render SVG markup to PNG bytes using system fonts.
pub fn to_png(svg: &str) -> Result<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let fonts = usvg::FontdbResolver::system();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..usvg::Resolvers::default()
    };
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers)
        .map_err(|e| CoreError::tool("svg", e.to_string()))?;
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| CoreError::tool("svg", "empty image"))?;
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| CoreError::tool("svg", e.to_string()))
}

/// Write `stem.svg` and `stem.png` into `dir`; returns both paths.
pub fn save(dir: &Path, stem: &str, svg: &str) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let svg_path = dir.join(format!("{stem}.svg"));
    std::fs::write(&svg_path, svg)?;
    let png_path = dir.join(format!("{stem}.png"));
    std::fs::write(&png_path, to_png(svg)?)?;
    Ok(vec![png_path, svg_path])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_png() {
        let png = to_png(r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5" fill="red"/></svg>"#).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(esc("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
    }
}
