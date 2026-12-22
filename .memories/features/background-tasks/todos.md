# Background tasks: todos

- [ ] On the desktop after a daemon restart and log out/in (overlay v3): chip, review card waits, hand-off card buttons,
      "show me" by voice, Peek and take-over, idle stop after 10 min.
- [ ] Without the overlay: the notify-send action buttons.
- [ ] Race: `Hub::on_event` calls `handoffs.begin` when the fan-out sees `Started`, but the `hand_off` tool runs in
  the agent. If the hand-off arrives first (an instant model, as in `tests/session.rs`
  `hand_offs_become_notifications_only_when_the_overlay_has_no_cards`), `begin` clears the flag and the task's
  `Reply` is handed off a second time (two cards). Not seen with real models (seconds before the first step).

## B1 (owner's feedback 2026-12-22): say what an approval is for, show that a task runs
Done in code and tests (see completed.md); left:
- [ ] On the desktop (nothing was run there): the gold ringed dot and its breathe beside the chip, the
  card's quoted command and Peek hint, the panel's bar and status line, the spoken question and "what is it".
- [ ] The place is followed from the task's steps (`background/place.rs`): only while known to be
  current, else none. A structural signal would be better: the back desk's focused window (Mutter's
  window list on its private bus) and the focused field's role (AT-SPI `PASSWORD_TEXT`), so neither the
  place nor "is this a password" has to be guessed. Ctrl+Alt+T is taken to open a terminal (GNOME's
  default; **unverified** that the headless back desk honours it).
- [ ] Windows (ccwin) must mirror: `review_text` cards (pass `confirm::Peek::NotOffered` unless its card
  has a Peek button), the background dot while idle/armed with tasks counted,
  `OverlaySink::set_background_text` on its chip, `background_status` in its viewer.
- [ ] **ccwin compile fix when its shared rev moves past B1** (`UiEvent` is not `#[non_exhaustive]`):
  `crates/app/src/transcript.rs`'s exhaustive `match event` needs an arm for
  `UiEvent::BackgroundWaiting(_)` (ignore it, or show the "needs you" line); every `UiEvent::Review { .. }`
  and `UiEvent::Confirm { .. }` it builds (tests included) needs the new `about: About` field
  (`cc_core::action::about::about(&action, previous, None)`, or `Default::default()` in tests); a
  `confirm::PlaceSource` it implements takes `(step, previous)`; `review_text` takes a `Peek`; and
  `UiConfirmer::show_confirm` takes the previous step. Making `UiEvent` `#[non_exhaustive]` would be a
  separate, coordinated change.
- [ ] A "needs you" look on the dot itself (the chip says it in words now).
