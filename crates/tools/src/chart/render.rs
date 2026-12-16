//! Hand-written SVG for charts (no plotting dependency).

use super::{ChartSpec, Kind};
use crate::svg::{PALETTE, esc};
use std::fmt::Write;

const W: f64 = 960.0;
const H: f64 = 600.0;
const PAD_L: f64 = 80.0;
const PAD_R: f64 = 40.0;
const PAD_T: f64 = 70.0;
const PAD_B: f64 = 90.0;

/// Render a validated spec.
pub fn render_svg(spec: &ChartSpec) -> String {
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" font-family="Ubuntu, DejaVu Sans, sans-serif"><rect width="100%" height="100%" fill="white"/>"#
    );
    let _ = write!(
        s,
        r##"<text x="{}" y="40" font-size="24" font-weight="bold" text-anchor="middle" fill="#222">{}</text>"##,
        W / 2.0,
        esc(&spec.title)
    );
    match spec.kind {
        Kind::Pie => pie(&mut s, spec),
        Kind::Bar | Kind::Line => axes_chart(&mut s, spec),
    }
    s.push_str("</svg>");
    s
}

/// A "nice" axis maximum and step (1, 2, 5 × 10ⁿ).
pub fn nice_scale(min: f64, max: f64) -> (f64, f64, f64) {
    let (lo, hi) = (min.min(0.0), max.max(0.0));
    let span = if hi - lo <= 0.0 { 1.0 } else { hi - lo };
    let raw = span / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * mag);
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

fn fmt(v: f64) -> String {
    if v.abs() >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v.abs() >= 1e4 {
        format!("{:.0}k", v / 1e3)
    } else {
        crate::calculator::format_number((v * 100.0).round() / 100.0)
    }
}

fn axes_chart(s: &mut String, spec: &ChartSpec) {
    let all = spec.series.iter().flat_map(|x| x.values.iter().copied());
    let (min, max) = all.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let (lo, hi, step) = nice_scale(min, max);
    let (pw, ph) = (W - PAD_L - PAD_R, H - PAD_T - PAD_B);
    let y = |v: f64| PAD_T + ph - (v - lo) / (hi - lo) * ph;
    // Grid and y labels.
    let mut t = lo;
    while t <= hi + step / 2.0 {
        let _ = write!(
            s,
            r##"<line x1="{PAD_L}" x2="{}" y1="{y:.1}" y2="{y:.1}" stroke="#e5e5e5"/><text x="{}" y="{:.1}" font-size="14" text-anchor="end" fill="#555">{}</text>"##,
            W - PAD_R,
            PAD_L - 10.0,
            y(t) + 5.0,
            fmt(t),
            y = y(t)
        );
        t += step;
    }
    let n = spec.labels.len() as f64;
    let slot = pw / n;
    for (i, label) in spec.labels.iter().enumerate() {
        let cx = PAD_L + slot * (i as f64 + 0.5);
        let _ = write!(
            s,
            r##"<text x="{cx:.1}" y="{}" font-size="14" text-anchor="middle" fill="#333">{}</text>"##,
            PAD_T + ph + 24.0,
            esc(label)
        );
    }
    let k = spec.series.len() as f64;
    for (si, series) in spec.series.iter().enumerate() {
        let color = PALETTE[si % PALETTE.len()];
        match spec.kind {
            Kind::Bar => {
                let bw = slot * 0.8 / k;
                for (i, v) in series.values.iter().enumerate() {
                    let x = PAD_L + slot * i as f64 + slot * 0.1 + bw * si as f64;
                    let (top, bottom) = (y(v.max(0.0)), y(v.min(0.0)));
                    let _ = write!(
                        s,
                        r#"<rect x="{x:.1}" y="{top:.1}" width="{bw:.1}" height="{:.1}" fill="{color}" rx="3"/>"#,
                        (bottom - top).max(0.5)
                    );
                    if spec.series.len() == 1 {
                        let _ = write!(
                            s,
                            r##"<text x="{:.1}" y="{:.1}" font-size="13" text-anchor="middle" fill="#333">{}</text>"##,
                            x + bw / 2.0,
                            top - 6.0,
                            fmt(*v)
                        );
                    }
                }
            }
            _ => {
                let pts: Vec<String> = series
                    .values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| format!("{:.1},{:.1}", PAD_L + slot * (i as f64 + 0.5), y(*v)))
                    .collect();
                let _ = write!(
                    s,
                    r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="3"/>"#,
                    pts.join(" ")
                );
                for p in &pts {
                    let (px, py) = p.split_once(',').unwrap_or(("0", "0"));
                    let _ = write!(s, r#"<circle cx="{px}" cy="{py}" r="4" fill="{color}"/>"#);
                }
            }
        }
    }
    let _ = write!(
        s,
        r##"<line x1="{PAD_L}" x2="{}" y1="{:.1}" y2="{:.1}" stroke="#333"/>"##,
        W - PAD_R,
        y(0.0),
        y(0.0)
    );
    legend(
        s,
        spec.series.iter().map(|x| x.name.as_str()).collect(),
        H - 30.0,
    );
}

fn legend(s: &mut String, names: Vec<&str>, y: f64) {
    if names.len() < 2 && names.iter().all(|n| n.is_empty()) {
        return;
    }
    let mut x = PAD_L;
    for (i, name) in names.iter().enumerate() {
        let _ = write!(
            s,
            r##"<rect x="{x:.1}" y="{:.1}" width="14" height="14" fill="{}"/><text x="{:.1}" y="{y:.1}" font-size="14" fill="#333">{}</text>"##,
            y - 12.0,
            PALETTE[i % PALETTE.len()],
            x + 20.0,
            esc(name)
        );
        x += 40.0 + name.chars().count() as f64 * 8.0;
    }
}

fn pie(s: &mut String, spec: &ChartSpec) {
    let values = &spec.series[0].values;
    let total: f64 = values.iter().sum();
    let (cx, cy, r) = (W / 2.0 - 120.0, H / 2.0 + 20.0, 210.0);
    if total <= 0.0 {
        let _ = write!(s, r##"<circle cx="{cx}" cy="{cy}" r="{r}" fill="#eee"/>"##);
        return;
    }
    let mut angle = -std::f64::consts::FRAC_PI_2;
    for (i, v) in values.iter().enumerate() {
        let sweep = v / total * std::f64::consts::TAU;
        let color = PALETTE[i % PALETTE.len()];
        if sweep >= std::f64::consts::TAU - 1e-9 {
            let _ = write!(s, r#"<circle cx="{cx}" cy="{cy}" r="{r}" fill="{color}"/>"#);
        } else if sweep > 0.0 {
            let (x1, y1) = (cx + r * angle.cos(), cy + r * angle.sin());
            let end = angle + sweep;
            let (x2, y2) = (cx + r * end.cos(), cy + r * end.sin());
            let large = i32::from(sweep > std::f64::consts::PI);
            let _ = write!(
                s,
                r#"<path d="M{cx},{cy} L{x1:.2},{y1:.2} A{r},{r} 0 {large} 1 {x2:.2},{y2:.2} Z" fill="{color}" stroke="white" stroke-width="2"/>"#
            );
        }
        angle += sweep;
    }
    for (i, (label, v)) in spec.labels.iter().zip(values).enumerate() {
        let y = PAD_T + 30.0 + i as f64 * 26.0;
        let _ = write!(
            s,
            r##"<rect x="{}" y="{:.1}" width="16" height="16" fill="{}"/><text x="{}" y="{:.1}" font-size="15" fill="#333">{} — {:.1}%</text>"##,
            W - 300.0,
            y - 13.0,
            PALETTE[i % PALETTE.len()],
            W - 276.0,
            y,
            esc(label),
            v / total * 100.0
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::Series;

    #[test]
    fn nice_scales() {
        assert_eq!(nice_scale(0.0, 19.0), (0.0, 20.0, 5.0));
        assert_eq!(nice_scale(-3.0, 7.0), (-4.0, 8.0, 2.0));
        assert_eq!(nice_scale(5.0, 5.0), (0.0, 5.0, 1.0));
    }

    #[test]
    fn renders_each_kind() {
        for kind in [Kind::Bar, Kind::Line, Kind::Pie] {
            let spec = ChartSpec {
                kind,
                title: "T & <x>".into(),
                labels: vec!["a".into(), "b".into()],
                values: vec![],
                series: vec![Series {
                    name: "s".into(),
                    values: vec![1.0, 3.0],
                }],
            };
            let svg = render_svg(&spec);
            assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
            assert!(svg.contains("T &amp; &lt;x&gt;"));
            crate::svg::to_png(&svg).unwrap();
        }
    }
}
