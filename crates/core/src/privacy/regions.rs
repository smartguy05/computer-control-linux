//! From the windows on screen to the areas the model must not see or touch.

use super::Policy;
use serde::Deserialize;
use std::time::Instant;

/// Extra border around a hidden window, in logical pixels (window edges are not
/// always exactly where the compositor says).
pub const PAD: f64 = 4.0;

/// A rectangle in logical pixels of the whole desktop.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    #[serde(rename = "w")]
    pub width: f64,
    #[serde(rename = "h")]
    pub height: f64,
}

impl Area {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn right(&self) -> f64 {
        self.x + self.width
    }

    fn bottom(&self) -> f64 {
        self.y + self.height
    }

    fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    fn padded(&self, by: f64) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.width + 2.0 * by,
            self.height + 2.0 * by,
        )
    }

    /// The parts of `self` that `other` does not cover (at most four).
    pub fn minus(&self, other: &Area) -> Vec<Area> {
        let (l, t) = (self.x.max(other.x), self.y.max(other.y));
        let (r, b) = (
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        );
        if other.is_empty() || l >= r || t >= b {
            return vec![*self];
        }
        [
            Area::new(self.x, self.y, self.width, t - self.y),
            Area::new(self.x, b, self.width, self.bottom() - b),
            Area::new(self.x, t, l - self.x, b - t),
            Area::new(r, t, self.right() - r, b - t),
        ]
        .into_iter()
        .filter(|a| !a.is_empty())
        .collect()
    }
}

/// One window on screen, as the shell reports it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Window {
    /// Desktop ID of its app; empty when the shell does not know.
    #[serde(default)]
    pub app: String,
    /// The app's name, for labels and messages.
    #[serde(default)]
    pub name: String,
    #[serde(flatten)]
    pub area: Area,
    #[serde(default)]
    pub focused: bool,
}

impl Window {
    fn label(&self) -> String {
        if self.name.trim().is_empty() {
            self.app.clone()
        } else {
            self.name.clone()
        }
    }
}

/// A visible piece of a hidden app.
#[derive(Debug, Clone, PartialEq)]
pub struct Hidden {
    pub area: Area,
    /// The app's desktop ID, as the shell gave it.
    pub app: String,
    /// The app's name.
    pub name: String,
}

/// A hidden app that is on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct HiddenApp {
    /// Desktop ID.
    pub app: String,
    /// Its name, for people and for the model.
    pub name: String,
}

/// The visible parts of hidden apps' windows. `windows` are top-most first; what a
/// window of another app covers is left alone, so that window stays readable. The
/// overlay (see-through, round corners) covers nothing.
pub fn hidden(windows: &[Window], policy: &Policy, now: Instant) -> Vec<Hidden> {
    let mut above: Vec<Area> = Vec::new();
    let mut out = Vec::new();
    for w in windows.iter().filter(|w| !policy.is_overlay(w)) {
        if !policy.is_hidden(&w.app, now) {
            above.push(w.area);
            continue;
        }
        let mut pieces = vec![w.area.padded(PAD)];
        for cover in &above {
            pieces = pieces.iter().flat_map(|p| p.minus(cover)).collect();
        }
        let name = w.label();
        out.extend(pieces.into_iter().map(|area| Hidden {
            area,
            app: w.app.clone(),
            name: name.clone(),
        }));
    }
    out
}

/// The hidden app at a desktop point, if any.
pub fn blocks(x: f64, y: f64, hidden: &[Hidden]) -> Option<&str> {
    hidden
        .iter()
        .find(|h| h.area.contains(x, y))
        .map(|h| h.name.as_str())
}

/// The hidden app that has keyboard focus, if any.
pub fn focused_hidden(windows: &[Window], policy: &Policy, now: Instant) -> Option<String> {
    windows
        .iter()
        .find(|w| w.focused && policy.is_hidden(&w.app, now))
        .map(Window::label)
}

/// The apps in `hidden`, each once.
pub fn apps(hidden: &[Hidden]) -> Vec<HiddenApp> {
    let mut out: Vec<HiddenApp> = Vec::new();
    for h in hidden {
        let app = HiddenApp {
            app: h.app.clone(),
            name: h.name.clone(),
        };
        if !out.contains(&app) {
            out.push(app);
        }
    }
    out
}

/// Parse the overlay's `Windows` reply (a JSON list, top-most first).
pub fn parse(json: &str) -> Option<Vec<Window>> {
    serde_json::from_str(json).ok()
}
