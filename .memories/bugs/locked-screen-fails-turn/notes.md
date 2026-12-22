# locked-screen-fails-turn: Notes

> cc-core: screen_block.rs, error.rs (ScreenUnavailable), session/{observe,turn,input,live}.rs, prompt/templates/unseen.md, report/reason.rs; cc-assistant: narrate/failure.rs, voice/live.rs.

- Symptom (found hardening the Windows build, 2026-12-21): with `control.screen_context = true` (on in the
  eyes-free profile) every request failed while the PC was locked or a UAC prompt was up, even "what time
  is it"; the user only heard that it failed.
- Root cause: `Agent::drive` captured with `desktop.screenshot_of(..).await?` at the start of every step,
  so any capture error failed the whole turn. The Windows desktop had no way to say "cannot be seen right
  now" other than `CoreError::Desktop` texts starting `locked:` / `secure desktop:`.
- Fix: `CoreError::ScreenUnavailable { reason: ScreenBlock, detail }` (Display omits `detail`: no internal
  words reach the model or the user). `ScreenBlock::of_error` also accepts the two legacy prefixes until
  ccwin re-pins; `in_message` reads it back from `AgentEvent::Error` text (all the session sees).
  `observe.rs`: a blocked capture gives no image, sets `Turn::blocked`, the user message gets
  `ScreenBlock::note`. A step needing the screen (input, point, highlight, annotate) is refused before any
  approval; the second refusal in a turn ends it with the block (also when the desktop refuses input
  itself, e.g. screen_context off). The repeat note only fires on the same step 3 times, so it could not
  stop mixed tries.
- Session: `narrate::failure::line` says `ScreenBlock::spoken`; `Trouble::of` is `None` (maps to
  `Ended::Cancelled`, so no report offer and no repeat count); `is_step_limit` false (no retry offer).
- Live voice: `look_at_screen` answers `live::look_failed` (the note); `desktop_action` gets the refusal.
- Linux (item 5): nothing mapped. The only lock-related signal is GNOME ending the screen cast
  (`capture/fresh.rs`, portal `Closed`), which is only "probably after a lock" and is handled by
  reconnecting; a lock is not certain from it, so it stays an ordinary error.
- Review fixes (2026-12-21): a tool error with a block (`open_app` while the Windows launcher refuses) went
  through `run_tool` as `failed: desktop: locked: ...` (internal words, never ended, StepLimit + retry
  offer). Now `toolbox.rs` routes it through `observe::unseen`. Decided: `open_app`/`open` on the main
  desktop are refused up front while blocked (`Tool::needs_screen`; back desk: no), so nothing opens behind
  the lock. `look` needs the screen too, and `observe::out_of_steps` ends a blocked turn with the block,
  not StepLimit. `Desktop::screen_block` (probe, default `None`; MockDesktop answers it unless
  `with_unreported_block`) is asked before planning a needs-screen step (`Agent::unseen_now`), so live voice
  and screen_context off ask no approval; a desktop that does not answer still refuses after it.
  `StepPlan::Refused` now also covers any step refused for the block; `Narrator::planned` says nothing for
  a refused step (its `say` announced a click that never ran).
