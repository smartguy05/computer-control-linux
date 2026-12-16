# screen-understanding: Gotchas

> Screenshots for the model: crates/desktop/src/portal/screenshot.rs, geometry.rs, display.rs; AgentEvent::Screen.

- The panel appears in its own screenshots.
- GNOME shows a permission prompt the first time. After that it is non-interactive.
- Fractional scaling: crop maths uses logical monitor rects from Mutter. This is unverified on 125%/150%.
