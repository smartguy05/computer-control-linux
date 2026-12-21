# Background tasks: todos

- [ ] On the desktop after a daemon restart and log out/in (overlay v3): chip, review card waits, hand-off card buttons,
      "show me" by voice, Peek and take-over, idle stop after 10 min.
- [ ] Without the overlay: the notify-send action buttons.
- [ ] Race: `Hub::on_event` calls `handoffs.begin` when the fan-out sees `Started`, but the `hand_off` tool runs in
  the agent. If the hand-off arrives first (an instant model, as in `tests/session.rs`
  `hand_offs_become_notifications_only_when_the_overlay_has_no_cards`), `begin` clears the flag and the task's
  `Reply` is handed off a second time (two cards). Not seen with real models (seconds before the first step).
