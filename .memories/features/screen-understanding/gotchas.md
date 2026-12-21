# screen-understanding: Gotchas

> Screenshots for the model: crates/desktop/src/portal/screenshot.rs, display.rs; crates/capture/src/geometry.rs; AgentEvent::Screen.

- The panel appears in its own screenshots.
- GNOME shows a permission prompt the first time. After that it is non-interactive.
- Fractional scaling: crop maths uses logical monitor rects from Mutter. This is unverified on 125%/150%.
- `look`: the monitors offered are the shared streams once input is connected, else Mutter's layout. A choice that no longer exists shows all monitors instead of failing. `WaylandDesktop.frame` holds the chosen monitor's rect, so clicks need no other change. **Unverified** on a real two-monitor session.
