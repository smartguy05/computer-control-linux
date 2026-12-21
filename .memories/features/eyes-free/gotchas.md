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
