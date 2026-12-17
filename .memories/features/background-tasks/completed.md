# Background tasks: completed

- 2026-12-16: Spike: headless gnome-shell + Mutter RemoteDesktop/ScreenCast on a private bus work without a dialog
  (pointer, keys and PipeWire frames all checked).
- 2026-12-16: backdesk module (process, mutter, desktop, browser), shared `input::{Keys, chord, type_text}`,
  `ScreenCapture::start_default`.
- 2026-12-16: Background queue in the coordinator, routing (prefixes and the "… in the background" suffix), interceptor,
  pause; prompt template; `[background]` config.
- 2026-12-16: `hand_off` tool + report page; `Target::Back` for open_app/open; background tool set.
- 2026-12-16: Overlay v3 (Card, SetBackground, CardResult, BackgroundClicked); bridge split into `overlay/{mod,bridge}.rs`.
- 2026-12-16: Hub, hand-off cards/voice/notify fallback, "show me", "stop the background task", peek window (GTK) with take-over.
- 2026-12-16: Real runs: `ask --background "find the current stable Linux kernel version on kernel.org"` → hand-off with URL
  and report in 28 s; `back shot --app files|calculator` shows the app; kill -9 then restart reaps the desk and Chrome.
