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
- [ ] The place is the app the task last opened with `open_app` (else its page's site). An app the model
  opened another way (a click on the dock, a key) is not known: the card then says no place.
- [ ] Windows (ccwin) must mirror: `review_text` cards, the background dot while idle/armed with tasks
  counted, `OverlaySink::set_background_text` on its chip, `background_status` in its viewer.
- [ ] A "needs you" look on the dot itself (the chip says it in words now).
