//! Shapes for the `annotate` action, the monitor choice for `look`, and placing
//! screenshot fractions on the whole desktop.

use super::{Point, Rect};
use serde::{Deserialize, Serialize};

/// Most shapes in one `annotate`.
pub const MAX_SHAPES: usize = 12;
/// Longest text on a shape; longer is cut, not rejected.
pub const MAX_LABEL_CHARS: usize = 80;

/// One mark drawn over the screen. Coordinates are fractions like every action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Shape {
    /// An arrow from (`x`, `y`) to its head at (`to_x`, `to_y`); the label sits at the tail.
    Arrow {
        x: f64,
        y: f64,
        to_x: f64,
        to_y: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// Floating text whose top-left corner is at (`x`, `y`).
    Label { x: f64, y: f64, text: String },
    /// A rectangle, like `highlight`.
    Box {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// A spot, like `point`.
    Point {
        x: f64,
        y: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
}

fn unit(v: f64) -> bool {
    (0.0..=1.0).contains(&v)
}

/// Shape text made safe to show (secret values replaced by their description,
/// before cutting, so a cut never leaves part of one) and cut to length.
fn cut(text: &str) -> Option<String> {
    let safe = crate::memory::guard::redact(text.trim());
    let t: String = safe.chars().take(MAX_LABEL_CHARS).collect();
    (!t.is_empty()).then_some(t)
}

impl Shape {
    /// Check the coordinates and tidy the text.
    pub fn validated(self) -> Result<Self, String> {
        let outside = || Err("shape coordinates must be fractions between 0 and 1".to_string());
        Ok(match self {
            Self::Arrow {
                x,
                y,
                to_x,
                to_y,
                label,
            } => {
                if ![x, y, to_x, to_y].into_iter().all(unit) {
                    return outside();
                }
                if (x - to_x).abs() + (y - to_y).abs() < 0.005 {
                    return Err("an arrow needs two different ends".into());
                }
                Self::Arrow {
                    x,
                    y,
                    to_x,
                    to_y,
                    label: label.as_deref().and_then(cut),
                }
            }
            Self::Label { x, y, text } => {
                if !unit(x) || !unit(y) {
                    return outside();
                }
                let Some(text) = cut(&text) else {
                    return Err("a label needs text".into());
                };
                Self::Label { x, y, text }
            }
            Self::Box {
                x,
                y,
                width,
                height,
                label,
            } => {
                let inside =
                    width > 0.0 && height > 0.0 && x + width <= 1.0001 && y + height <= 1.0001;
                if !unit(x) || !unit(y) || !inside {
                    return Err("a box needs width and height inside the screen".into());
                }
                Self::Box {
                    x,
                    y,
                    width,
                    height,
                    label: label.as_deref().and_then(cut),
                }
            }
            Self::Point { x, y, label } => {
                if !unit(x) || !unit(y) {
                    return outside();
                }
                Self::Point {
                    x,
                    y,
                    label: label.as_deref().and_then(cut),
                }
            }
        })
    }

    /// The same shape on the whole desktop, when its fractions are of `view`.
    pub fn placed(self, view: Rect) -> Self {
        let at = |x: f64, y: f64| view.point(Point { x, y });
        match self {
            Self::Arrow {
                x,
                y,
                to_x,
                to_y,
                label,
            } => {
                let (a, b) = (at(x, y), at(to_x, to_y));
                Self::Arrow {
                    x: a.x,
                    y: a.y,
                    to_x: b.x,
                    to_y: b.y,
                    label,
                }
            }
            Self::Label { x, y, text } => {
                let p = at(x, y);
                Self::Label {
                    x: p.x,
                    y: p.y,
                    text,
                }
            }
            Self::Box {
                x,
                y,
                width,
                height,
                label,
            } => {
                let r = view.rect(Rect {
                    x,
                    y,
                    width,
                    height,
                });
                Self::Box {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                    label,
                }
            }
            Self::Point { x, y, label } => {
                let p = at(x, y);
                Self::Point {
                    x: p.x,
                    y: p.y,
                    label,
                }
            }
        }
    }

    /// One line for terminals and logs.
    pub fn describe(&self) -> String {
        let pct = |v: &f64| (v * 100.0).round();
        match self {
            Self::Arrow {
                x,
                y,
                to_x,
                to_y,
                label,
            } => format!(
                "arrow from {}%, {}% to {}%, {}%{}",
                pct(x),
                pct(y),
                pct(to_x),
                pct(to_y),
                label.as_ref().map(|l| format!(": {l}")).unwrap_or_default()
            ),
            Self::Label { x, y, text } => format!("label at {}%, {}%: {text}", pct(x), pct(y)),
            Self::Box { x, y, label, .. } => format!(
                "box at {}%, {}%{}",
                pct(x),
                pct(y),
                label.as_ref().map(|l| format!(": {l}")).unwrap_or_default()
            ),
            Self::Point { x, y, label } => format!(
                "point at {}%, {}%{}",
                pct(x),
                pct(y),
                label.as_ref().map(|l| format!(": {l}")).unwrap_or_default()
            ),
        }
    }
}

/// Check a list of shapes for `annotate`.
pub fn validated(shapes: Vec<Shape>) -> Result<Vec<Shape>, String> {
    if shapes.is_empty() || shapes.len() > MAX_SHAPES {
        return Err(format!("annotate needs 1 to {MAX_SHAPES} shapes"));
    }
    shapes.into_iter().map(Shape::validated).collect()
}

impl Rect {
    /// The whole area.
    pub const FULL: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// A point given as fractions of this rect, as fractions of what this rect is in.
    pub fn point(&self, p: Point) -> Point {
        Point {
            x: self.x + p.x * self.width,
            y: self.y + p.y * self.height,
        }
    }

    /// A rect given as fractions of this rect, as fractions of what this rect is in.
    pub fn rect(&self, r: Rect) -> Rect {
        let p = self.point(Point { x: r.x, y: r.y });
        Rect {
            x: p.x,
            y: p.y,
            width: r.width * self.width,
            height: r.height * self.height,
        }
    }
}

/// Which monitor `look` asks for: a number from 1, or "all".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MonitorPick {
    Index(usize),
    Word(String),
}

impl MonitorPick {
    /// `Ok(None)` for all monitors, `Ok(Some(n))` for monitor `n` (from 1).
    pub fn index(&self) -> Result<Option<usize>, String> {
        let bad = || Err("monitor must be a number from 1, or \"all\"".to_string());
        match self {
            Self::Index(0) => bad(),
            Self::Index(n) => Ok(Some(*n)),
            Self::Word(w) => match w.trim().to_ascii_lowercase().as_str() {
                "all" | "" => Ok(None),
                w => match w.parse::<usize>() {
                    Ok(n) if n > 0 => Ok(Some(n)),
                    _ => bad(),
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes(json: &str) -> Result<Vec<Shape>, String> {
        validated(serde_json::from_str(json).unwrap())
    }

    #[test]
    fn parses_every_kind() {
        let s = shapes(
            r#"[{"type":"arrow","x":0.2,"y":0.3,"to_x":0.4,"to_y":0.35,"label":" 1. Open this "},
                {"type":"label","x":0.6,"y":0.1,"text":"Settings are here"},
                {"type":"box","x":0.1,"y":0.5,"width":0.2,"height":0.1},
                {"type":"point","x":0.8,"y":0.8}]"#,
        )
        .unwrap();
        assert_eq!(s.len(), 4);
        assert!(matches!(&s[0], Shape::Arrow { label: Some(l), .. } if l == "1. Open this"));
        assert_eq!(s[1].describe(), "label at 60%, 10%: Settings are here");
        // Absent labels are not written back.
        assert!(!serde_json::to_string(&s[3]).unwrap().contains("label"));
    }

    #[test]
    fn rejects_bad_shapes() {
        assert!(shapes("[]").is_err());
        assert!(shapes(r#"[{"type":"point","x":1.2,"y":0.5}]"#).is_err());
        assert!(shapes(r#"[{"type":"label","x":0.2,"y":0.5,"text":"  "}]"#).is_err());
        assert!(shapes(r#"[{"type":"arrow","x":0.2,"y":0.5,"to_x":0.2,"to_y":0.5}]"#).is_err());
        assert!(shapes(r#"[{"type":"box","x":0.9,"y":0.5,"width":0.2,"height":0.1}]"#).is_err());
        let many = vec![
            Shape::Point {
                x: 0.5,
                y: 0.5,
                label: None
            };
            MAX_SHAPES + 1
        ];
        assert!(validated(many).is_err());
    }

    #[test]
    fn long_labels_are_cut() {
        let s = Shape::Label {
            x: 0.1,
            y: 0.1,
            text: "x".repeat(200),
        }
        .validated()
        .unwrap();
        assert!(matches!(s, Shape::Label { text, .. } if text.chars().count() == MAX_LABEL_CHARS));
    }

    #[test]
    fn places_shapes_on_the_desktop() {
        // The right half of the desktop.
        let view = Rect {
            x: 0.5,
            y: 0.0,
            width: 0.5,
            height: 1.0,
        };
        let s = Shape::Arrow {
            x: 0.0,
            y: 0.5,
            to_x: 1.0,
            to_y: 1.0,
            label: None,
        }
        .placed(view);
        assert_eq!(
            s,
            Shape::Arrow {
                x: 0.5,
                y: 0.5,
                to_x: 1.0,
                to_y: 1.0,
                label: None
            }
        );
        let b = Shape::Box {
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            label: None,
        }
        .placed(view);
        assert_eq!(
            b,
            Shape::Box {
                x: 0.75,
                y: 0.5,
                width: 0.25,
                height: 0.5,
                label: None
            }
        );
        let p = Shape::Point {
            x: 0.2,
            y: 0.4,
            label: None,
        };
        assert_eq!(p.clone().placed(Rect::FULL), p);
    }

    #[test]
    fn monitor_picks() {
        let pick = |j: &str| serde_json::from_str::<MonitorPick>(j).unwrap().index();
        assert_eq!(pick("2"), Ok(Some(2)));
        assert_eq!(pick(r#""all""#), Ok(None));
        assert_eq!(pick(r#""2""#), Ok(Some(2)));
        assert!(pick("0").is_err());
        assert!(pick(r#""left""#).is_err());
    }
}
