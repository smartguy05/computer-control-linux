# annotations: Gotchas

> core/src/action/shape.rs, core/src/session/guide.rs, extension annotations.js, ui/src/panel/preview.rs

- `Annotations.clear()` must remove the pending fade-out timers too, or they fire on destroyed actors.
- **Unverified** on a real session: only exercised in a headless GNOME 50 shell (no JS errors; bad JSON and unknown kinds are ignored).
