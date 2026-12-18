# annotations: Notes

> core/src/action/shape.rs, core/src/session/guide.rs, extension annotations.js, ui/src/panel/preview.rs

- `annotate` is one terminal action with `shapes` (arrow, label, box, point), 1–12 of them; `point`/`highlight` are unchanged.
- The model's fractions are of the last screenshot. `Agent::guide` places them on the whole desktop with `Desktop::shown()` before emitting `AgentEvent::Annotate`/`Highlight`; `Planned.at` does the same for the pointer rings. `AgentEvent::Screen.shown` lets the GTK preview map them back onto its picture.
- Overlay v4 `Annotate(s)` takes the shapes as JSON, so new kinds need no D-Bus change (unknown kinds are skipped). v3 overlays get one `Highlight` per shape (`bridge/agent.rs::as_highlight`).
- Arrows are `St.DrawingArea`s (Cairo) on the non-reactive layer; marks last `ANNOTATE_MS` (60 s) or until `ClearAnnotations`.
