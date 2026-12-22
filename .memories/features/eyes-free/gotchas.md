# Eyes-free: gotchas

- **Unverified by ear**: no audio was played on the dev host or the VM (speakers are in the user's room).
  Tones, gain and the OpenAI voice's pace sentences are tested only through `RecordingSounds` and unit tests.
- An explicit value equal to the default must still beat the profile: decide "set" on the TOML text,
  never by comparing with `Default`. The mutation (profile wins over the file) fails 3 tests in
  `core/tests/config_profile.rs`.
- `confirm_each_step` is a legacy switch used only when `confirm` is unset: a file setting it alone
  must remove the profile's `confirm`, or the profile silently changes the user's policy.
- A spoken "stop" to a question plays the stopped tone (`VoiceHearing::stopped`) and then sends
  `StopAll`, which asks for it again: `Voice::stopped_cue` dedupes within 2 s.
- With no speaker, replies are not streamed (`reply_delta` needs `speaks()`), so `Voice::finish` records
  the line itself; with a speaker `say` records it. The streamed path records in `reply_streamed`.
  Keep exactly one record per line.
- The interceptor is sync: `Voice::adjust` applies the change at once and speaks in a spawned task.
- `set_var` is unsafe in edition 2024 (and `unsafe` is forbidden): the `<PREFIX>_CONFIG` test uses the
  pure `config_path_from`.
- clippy's too-many-arguments: the request note lives in `Voice` (`set_request_note`), not as an extra
  interceptor parameter.
- `AgentEvent::Planned` has a `plan` field now (`StepPlan`): ccwin's tests that build a `Planned`
  need `plan: StepPlan::Runs` when they move to this revision.
- `StepCues` is a FIFO per worker matched to `before_input` calls: the fan-out pushes exactly for
  `StepPlan::Runs` input steps, which are exactly the steps the agent hands to `before_input`. A turn
  that ends early (cancel) leaves cues behind; they are cleared on the worker's next Started/Finished.
- `Speaker::is_playing` is true while a tone is queued: never use `is_speaking` to mean "speech is
  playing" for tone decisions; read `talking`.
- Principle: an install WITHOUT `profile` must make the same sounds and spoken lines as before the
  phase. Anything new that is heard goes behind a key the profile sets (`voice.state_cues`), never
  on by default; `session_default_sounds.rs` fails when a new default sound sneaks in.
- Spoken adjustments ("talk slower", "say that again", the retry offer's `Taken::Again`) are behind
  `voice.spoken_adjustments` (off by default, on in the profile) and taken only where replies are
  spoken (`Voice::takes_adjustments`): with voice off a typed "louder" once vanished with no answer.
  `session_adjust_opt_in.rs` checks they reach the model otherwise.
- The example config comments out every key the profile supplies (a set key overrides the profile);
  `config_profile_place.rs` parses it with `profile` uncommented. A file without `profile` parses with
  `toml::from_str` so type errors keep their line; only the profile path merges `toml::Table`s.
- Never `deny_unknown_fields` on the config: old files with stray keys must keep parsing. Warn instead
  (`Config::warnings`).
