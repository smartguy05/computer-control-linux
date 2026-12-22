# Speed: gotchas

- **Unverified**: B5 ducking opt-out (Windows only, never run; the VM must not play audio).
- `assistant/tests/session_report_guard.rs::a_request_that_mentions_trouble_still_runs` failed once
  under a full parallel `cargo test --workspace` and passed 3 of 3 alone: timing-sensitive, pre-existing.
- Log-capture tests use `tracing::subscriber::set_default` (this thread only): keep them on a
  current-thread runtime. `assistant/tests/session_timing.rs` sets a global subscriber, so it must
  stay the only test binary doing so in its file.
