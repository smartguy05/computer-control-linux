# computer-control: Notes

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- One action per model step. Coordinates are 0..1 fractions of the screenshot.
- allow_actions=false and confirm_each_step=true by default. Skip and Stop are fed back to the model.
- Parse failures get 2 retries with 'rejected: …'. Exceeding max_steps returns CoreError::StepLimit.
- Pace: responsive/standard/guided delays before input and settle after it.
