//! Monitor layout from Mutter's `org.gnome.Mutter.DisplayConfig` D-Bus API.
//!
//! The Screenshot portal captures every monitor in one image, while input goes to
//! one monitor. We crop the screenshot to that monitor so the model's fractions
//! line up with where clicks land.

use crate::geometry::LogicalRect;
use ashpd::zbus;
use ashpd::zbus::OwnedVariant as OwnedValue;
use std::collections::HashMap;

type Props = HashMap<String, OwnedValue>;
type Spec = (String, String, String, String);
type Mode = (String, i32, i32, f64, f64, Vec<f64>, Props);
type Monitor = (Spec, Vec<Mode>, Props);
type Logical = (i32, i32, f64, u32, bool, Vec<Spec>, Props);
type State = (u32, Vec<Monitor>, Vec<Logical>, Props);

/// One logical monitor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorRect {
    pub rect: LogicalRect,
    pub primary: bool,
}

/// Read the current layout. `None` when not running GNOME (or the call fails).
pub async fn layout() -> Option<Vec<MonitorRect>> {
    let conn = zbus::Connection::session().await.ok()?;
    let reply = conn
        .call_method(
            Some("org.gnome.Mutter.DisplayConfig"),
            "/org/gnome/Mutter/DisplayConfig",
            Some("org.gnome.Mutter.DisplayConfig"),
            "GetCurrentState",
            &(),
        )
        .await
        .ok()?;
    let state: State = reply.body().deserialize().ok()?;
    Some(from_state(&state))
}

fn is_true(props: &Props, key: &str) -> bool {
    props
        .get(key)
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false)
}

/// Pure conversion, unit-tested.
fn from_state(state: &State) -> Vec<MonitorRect> {
    let (_, monitors, logicals, props) = state;
    // layout-mode: 1 = logical (default on Wayland), 2 = physical.
    let logical_layout = props
        .get("layout-mode")
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(1)
        == 1;
    logicals
        .iter()
        .filter_map(|(x, y, scale, transform, primary, specs, _)| {
            let spec = specs.first()?;
            let (_, modes, _) = monitors.iter().find(|(s, _, _)| s == spec)?;
            let (_, w, h, ..) = modes.iter().find(|m| is_true(&m.6, "is-current"))?;
            let (mut w, mut h) = (f64::from(*w), f64::from(*h));
            if logical_layout && *scale > 0.0 {
                w /= scale;
                h /= scale;
            }
            if transform % 2 == 1 {
                std::mem::swap(&mut w, &mut h);
            }
            Some(MonitorRect {
                rect: LogicalRect {
                    x: f64::from(*x),
                    y: f64::from(*y),
                    width: w.round(),
                    height: h.round(),
                },
                primary: *primary,
            })
        })
        .collect()
}

/// Bounding box of all monitors.
pub fn bounds(monitors: &[MonitorRect]) -> Option<LogicalRect> {
    let min_x = monitors.iter().map(|m| m.rect.x).reduce(f64::min)?;
    let min_y = monitors.iter().map(|m| m.rect.y).reduce(f64::min)?;
    let max_x = monitors
        .iter()
        .map(|m| m.rect.x + m.rect.width)
        .reduce(f64::max)?;
    let max_y = monitors
        .iter()
        .map(|m| m.rect.y + m.rect.height)
        .reduce(f64::max)?;
    Some(LogicalRect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

/// Pixel crop of `area` inside a full-desktop screenshot of `img_w` pixels wide.
/// Returns `None` when no crop is needed.
pub fn crop_for(area: LogicalRect, all: LogicalRect, img_w: u32) -> Option<(u32, u32, u32, u32)> {
    if all.width <= 0.0
        || (area.width - all.width).abs() < 1.0 && (area.height - all.height).abs() < 1.0
    {
        return None;
    }
    let s = f64::from(img_w) / all.width;
    let px = |v: f64| (v * s).round().max(0.0) as u32;
    Some((
        px(area.x - all.x),
        px(area.y - all.y),
        px(area.width),
        px(area.height),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ashpd::zbus::Variant as Value;

    fn props(pairs: &[(&str, Value<'static>)]) -> Props {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), OwnedValue::try_from(v.clone()).unwrap()))
            .collect()
    }

    fn spec(c: &str) -> Spec {
        (c.into(), "v".into(), "p".into(), "s".into())
    }

    #[test]
    fn converts_scaled_two_monitor_layout() {
        let current = props(&[("is-current", Value::Bool(true))]);
        let monitors = vec![
            (
                spec("eDP-1"),
                vec![("m".into(), 2880, 1800, 60.0, 2.0, vec![], current.clone())],
                props(&[]),
            ),
            (
                spec("HDMI-1"),
                vec![("m".into(), 1920, 1080, 60.0, 1.0, vec![], current)],
                props(&[]),
            ),
        ];
        let logicals = vec![
            (0, 0, 2.0, 0, true, vec![spec("eDP-1")], props(&[])),
            (1440, 0, 1.0, 0, false, vec![spec("HDMI-1")], props(&[])),
        ];
        let m = from_state(&(
            1,
            monitors,
            logicals,
            props(&[("layout-mode", Value::U32(1))]),
        ));
        assert_eq!(
            m[0].rect,
            LogicalRect {
                x: 0.0,
                y: 0.0,
                width: 1440.0,
                height: 900.0
            }
        );
        assert!(m[0].primary);
        assert_eq!(m[1].rect.x, 1440.0);
        let all = bounds(&m).unwrap();
        assert_eq!((all.width, all.height), (3360.0, 1080.0));
        // Screenshot rendered at scale 2: 6720 px wide.
        assert_eq!(crop_for(m[1].rect, all, 6720), Some((2880, 0, 3840, 2160)));
        assert_eq!(crop_for(all, all, 6720), None);
    }
}
