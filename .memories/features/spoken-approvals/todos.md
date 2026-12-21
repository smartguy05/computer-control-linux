# spoken-approvals: Todos

> Follow-ups after part 2 (C6b).

- [ ] Explain: one read-only model call ("what's on the screen?"), then ask again. Today a fixed line
      from the step (`approve/explain.rs`). Must fail closed to that line.
- [ ] Fail-closed `traits::Judge` for Unclear answers (timeout/error stays Unclear).
- [ ] Spoken approvals in live voice (`voice.mode = "live"`): today `voice`/`both` fall back to the card
      (no review countdown) with `approve::LIVE_NOTICE`.
- [ ] Barge-in keyword detection while the assistant talks (later phase); today the wake word cuts a
      question off (asked again, or stopped by "stop"), and other speech during playback and the 300 ms
      guard is dropped.
- [ ] Danger verbs for "sell", "top up", "withdraw" (now Money, so the re-ask says "send"); maybe a Danger
      per family, with `step_verbs` synonyms to match.
- [ ] Try on a real desktop with a real microphone (Linux and Windows): the onset rule's
      `rms > min_rms` "voiced" test in a noisy room (a TV that never pauses means no answer, fail safe).
