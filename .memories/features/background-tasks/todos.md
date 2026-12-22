# Background tasks: todos

- [ ] On the desktop after a daemon restart and log out/in (overlay v3): chip, review card waits, hand-off card buttons,
      "show me" by voice, Peek and take-over, idle stop after 10 min.
- [ ] Without the overlay: the notify-send action buttons.
- [ ] Race: `Hub::on_event` calls `handoffs.begin` when the fan-out sees `Started`, but the `hand_off` tool runs in
  the agent. If the hand-off arrives first (an instant model, as in `tests/session.rs`
  `hand_offs_become_notifications_only_when_the_overlay_has_no_cards`), `begin` clears the flag and the task's
  `Reply` is handed off a second time (two cards). Not seen with real models (seconds before the first step).

## B1 (owner's feedback 2026-12-22): say what an approval is for, show that a task runs
Tests written first (red), implementation to follow:
- [ ] `cc_core::action::about` (About, Stake, Place, shorten, summarise): the content at stake, bounded
  (CARD_CHARS 240, SPOKEN_CHARS 80), redacted, a password never kept, commands in full up to the bound.
- [ ] `question::background_review_question` and the foreground `ask()`: gist + `OFFER_MORE`; "what is it"
  is an Explain phrase; `approve::explanation` / `background_reply(.., about, ..)` say `About::full`.
- [ ] `UiEvent::Review { about }`, `UiConfirmer::with_place(PlaceSource)` (background only; the hub's
  adapter: `BackDesk::current_url` → `Place::site_of`), `ReviewHook(&Action, &About)`,
  `UiEvent::BackgroundWaiting(bool)` (true with the first background card, false after the last answer/stop).
- [ ] `confirm::review_text` (title, detail, `PEEK_HINT`) for the overlay card, the Ask card and the panel's bar.
- [ ] `overlay::background_words` (chip, `Call::Background(n, text)`, `OverlaySink::set_background_text`,
  DbusOverlay passes the text: SetBackground's text exists since v3) and `background_status` (panel).
- [ ] extension `look.js` `dotLook(state, background)` used by pill.js; `.cclinux-dot.cclinux-background`
  in stylesheet.css (own colour + ring). No protocol bump: the extension draws it from the chip count.
- [ ] session: the spoken background question from `background_review_question` (update
  `tests/session_voice_commands.rs`' expected line).
