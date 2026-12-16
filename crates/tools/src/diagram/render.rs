//! SVG for diagrams.

use super::{DiagramSpec, Direction, layout};
use crate::svg::{PALETTE, esc};
use std::fmt::Write;

const BOX_W: f64 = 200.0;
const BOX_H: f64 = 64.0;
const GAP_MAIN: f64 = 90.0;
const GAP_CROSS: f64 = 36.0;
const MARGIN: f64 = 40.0;
const TITLE: f64 = 60.0;

/// Wrap a label into at most 3 lines of ~22 characters.
fn wrap(label: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in label.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + word.chars().count() < 22 => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    if lines.len() > 3 {
        lines.truncate(3);
        lines[2].push('…');
    }
    lines
}

pub fn render_svg(spec: &DiagramSpec) -> String {
    let edges: Vec<(usize, usize)> = spec.edges.iter().map(|e| e.ends()).collect();
    let l = layout(spec.nodes.len(), &edges);
    let right = spec.direction == Direction::Right;
    let main = l.layers as f64 * (if right { BOX_W } else { BOX_H })
        + (l.layers.saturating_sub(1)) as f64 * GAP_MAIN;
    let cross = l.widest as f64 * (if right { BOX_H } else { BOX_W })
        + (l.widest.saturating_sub(1)) as f64 * GAP_CROSS;
    let (w, h) = if right { (main, cross) } else { (cross, main) };
    let (w, h) = (w + 2.0 * MARGIN, h + 2.0 * MARGIN + TITLE);
    let mut counts = vec![0usize; l.layers.max(1)];
    for &ly in &l.layer {
        counts[ly] += 1;
    }
    // Top-left of each node, centring each layer on the cross axis.
    let pos: Vec<(f64, f64)> = (0..spec.nodes.len())
        .map(|i| {
            let (ly, ord) = (l.layer[i] as f64, l.order[i] as f64);
            let size_cross = if right { BOX_H } else { BOX_W };
            let layer_len = counts[l.layer[i]] as f64 * size_cross
                + (counts[l.layer[i]] as f64 - 1.0) * GAP_CROSS;
            let offset = (cross - layer_len) / 2.0 + ord * (size_cross + GAP_CROSS);
            let along = ly * ((if right { BOX_W } else { BOX_H }) + GAP_MAIN);
            if right {
                (MARGIN + along, MARGIN + TITLE + offset)
            } else {
                (MARGIN + offset, MARGIN + TITLE + along)
            }
        })
        .collect();
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="Ubuntu, DejaVu Sans, sans-serif"><defs><marker id="arrow" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="#444"/></marker></defs><rect width="100%" height="100%" fill="white"/>"##
    );
    let _ = write!(
        s,
        r##"<text x="{}" y="{}" font-size="24" font-weight="bold" text-anchor="middle" fill="#222">{}</text>"##,
        w / 2.0,
        MARGIN + 20.0,
        esc(&spec.title)
    );
    for e in &spec.edges {
        let (a, b) = e.ends();
        if a == b {
            continue;
        }
        let (ax, ay) = (pos[a].0 + BOX_W / 2.0, pos[a].1 + BOX_H / 2.0);
        let (bx, by) = (pos[b].0 + BOX_W / 2.0, pos[b].1 + BOX_H / 2.0);
        let (x1, y1, x2, y2) = clip(ax, ay, bx, by);
        let _ = write!(
            s,
            r##"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#444" stroke-width="2" marker-end="url(#arrow)"/>"##
        );
        if !e.label().is_empty() {
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{:.1}" font-size="13" text-anchor="middle" fill="#555" stroke="white" stroke-width="4" paint-order="stroke">{}</text>"##,
                (x1 + x2) / 2.0,
                (y1 + y2) / 2.0 - 6.0,
                esc(e.label())
            );
        }
    }
    for (i, label) in spec.nodes.iter().enumerate() {
        let (x, y) = pos[i];
        let color = PALETTE[l.layer[i] % 6];
        let _ = write!(
            s,
            r##"<rect x="{x:.1}" y="{y:.1}" width="{BOX_W}" height="{BOX_H}" rx="10" fill="white" stroke="{color}" stroke-width="3"/>"##
        );
        let lines = wrap(label);
        let first = y + BOX_H / 2.0 - (lines.len() as f64 - 1.0) * 9.0 + 5.0;
        for (j, line) in lines.iter().enumerate() {
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{:.1}" font-size="15" text-anchor="middle" fill="#222">{}</text>"##,
                x + BOX_W / 2.0,
                first + j as f64 * 18.0,
                esc(line)
            );
        }
    }
    s.push_str("</svg>");
    s
}

/// Shorten a centre-to-centre segment so it starts and ends on the box borders.
fn clip(ax: f64, ay: f64, bx: f64, by: f64) -> (f64, f64, f64, f64) {
    let (dx, dy) = (bx - ax, by - ay);
    let t = |dx: f64, dy: f64| {
        let tx = if dx.abs() > 1e-9 {
            (BOX_W / 2.0) / dx.abs()
        } else {
            f64::INFINITY
        };
        let ty = if dy.abs() > 1e-9 {
            (BOX_H / 2.0) / dy.abs()
        } else {
            f64::INFINITY
        };
        tx.min(ty).min(0.5)
    };
    let k = t(dx, dy);
    (ax + dx * k, ay + dy * k, bx - dx * k, by - dy * k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagram::Edge;

    #[test]
    fn renders() {
        let spec = DiagramSpec {
            title: "Flow".into(),
            nodes: vec![
                "Mic".into(),
                "Speech to text engine on device".into(),
                "Model".into(),
            ],
            edges: vec![Edge::Plain(0, 1), Edge::Labelled(1, 2, "text".into())],
            direction: Direction::Down,
        };
        let svg = render_svg(&spec);
        assert!(svg.contains("marker-end"));
        assert!(svg.contains(">text<"));
        crate::svg::to_png(&svg).unwrap();
        assert_eq!(
            wrap("one two three four five six seven eight nine ten eleven twelve"),
            vec![
                "one two three four",
                "five six seven eight",
                "nine ten eleven twelve"
            ]
        );
        assert_eq!(
            wrap("alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu").len(),
            3
        );
        assert!(
            wrap("alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu")[2]
                .ends_with('…')
        );
    }
}
