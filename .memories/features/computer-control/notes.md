# computer-control: Notes

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- One action per model step. Coordinates are 0..1 fractions of the screenshot.
- allow_actions=false and confirm_each_step=true by default. Skip and Stop are fed back to the model.
- Parse failures get 2 retries with 'rejected: …'. Exceeding max_steps returns CoreError::StepLimit.
- Pace: responsive/standard/guided delays before input and settle after it.
- Each planned step is logged at info (`step: Click (0.512, 0.300) "Click Send"`); typed text only as a length. Read `cclinux.log` to see what a turn actually did.
- 2026-12-16 test: "search Firefox for Linux news" opened a new tab instead of typing; lookups drove Chrome. Prompt now says questions use web_search, and a named app is typed into directly without new tabs.
