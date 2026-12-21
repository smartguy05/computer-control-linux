# screen-understanding: Notes

> Screenshots for the model: crates/desktop/src/portal/screenshot.rs, display.rs; crates/capture/src/geometry.rs; AgentEvent::Screen.

- Portal screenshot → crop to the input monitor (or primary) → resize to screenshot_max_side (1568) → JPEG quality 80.
- screen_context defaults to false. `ask --screen` or the config enables it.
- The temp PNG the portal writes is deleted after reading. uri_to_path handles percent-decoding.
