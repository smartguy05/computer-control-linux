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
- 2026-12-22 (B1): approvals say what they are for. `cc_core::action::about` (About/Stake/Place:
  bounded, redacted, a password never kept, commands in full up to 240), `question::background_review_question`
  and the foreground questions (gist + "To hear all of it, say: what is it", an Explain phrase that reads
  `About::full`), `confirm::review_text` (overlay card, Allow card, panel bar; Peek hint on background
  cards), `background::TaskPlace` (open_app, else `Place::site_of(current_url)`), `UiEvent::BackgroundWaiting`
  (once on, once off), chip words and panel line, the pill's background dot (`look.js`, no protocol bump).
  The start line "Okay, I'm working on that in the background." is said with the default config and the
  eyes-free profile (narrate + background.announce; test in `narrate/tests.rs`).
