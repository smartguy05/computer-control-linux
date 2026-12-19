# computer-control: Notes

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- One action per model step. Coordinates are 0..1 fractions of the screenshot.
- allow_actions=false and confirm_each_step=true by default. Skip and Stop are fed back to the model.
- Parse failures get 2 retries with 'rejected: …'. Exceeding max_steps returns CoreError::StepLimit.
- Pace: responsive/standard/guided delays before input and settle after it.
- Each planned step is logged at info (`step: Click (0.512, 0.300) "Click Send"`); typed text only as a length. Read `cclinux.log` to see what a turn actually did.
- 2026-12-16 test: "search Firefox for Linux news" opened a new tab instead of typing; lookups drove Chrome. Prompt now says questions use web_search, and a named app is typed into directly without new tabs.

## Spoken feedback rules (2026-12-17, user's spec)
- One visible step ("open a new tab"): silent. Unseen work (web_search, find_files): a natural `say`
  line first. Multi-step task: first-person summary `say` on step one, wrap-up in `done`
  ("All done, it's saved"); the narrator adds "All done." if the model leaves `done` empty.
- point/highlight messages must say where in words (which monitor, which part, what it looks like):
  small marks are hard to spot on big or multiple monitors.
- Background: start + failure + hand-off spoken; a review step is asked aloud (`say` as a yes/no
  question, fallback in `confirm.rs` `review_question`) and a short "yes"/"no"
  (`background::approval`) answers it when exactly one background review waits.

- 2026-12-18: no review card for long/multi-line `type` (planned, dropped): under `risky` it would add the
  countdown to every paste, against the speed goal. Enter after typing is still reviewed.
