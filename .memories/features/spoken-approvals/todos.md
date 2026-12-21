# spoken-approvals: Todos

> Part 2 (cc-assistant) and follow-ups.

- [ ] VoiceConfirmer wrapping UiConfirmer: ask (question::*), wait for playback end + 300 ms, listen without
      the wake word for approve_window_ms, `without_wake` then `interpret`, Repeat/Explain/Unclear loop up to
      approve_retries, timeout or still unclear = Skip + WONT_DO; `both` races the card.
- [ ] Confirmer trait passes no `previous` step and no Risk: extend it (or carry them) so the voice confirmer
      can read back typed text before Enter and know High risk.
- [ ] Explain: one read-only model call, then ask again.
- [ ] Fail-closed `traits::Judge` for Unclear answers (timeout/error stays Unclear).
- [ ] Agent-loop tests with a scripted voice answerer (SPEC §4.6): run, skip, stop, timeout, unclear twice,
      High double check, `both` with the card first; an answer recorded during playback is ignored.
- [ ] Wire approve_by into the session; with `card` nothing changes.
- [ ] Only interpret audio with voice activity after the question ended; drop `is_silence_artefact`
      transcripts; use `interpret_for(t, level, &step_verbs(step, previous))`, never bare `interpret`.
- [ ] Danger verbs for "sell", "top up", "withdraw" (now Money, so the re-ask says "send"); maybe a Danger
      per family, with `step_verbs` synonyms to match.
- [ ] The voice loop must pass the raw transcript punctuation to `interpret_for` (it uses '?', ellipses and
      commas: "Uh... huh" is not "uh huh"); do not strip punctuation before calling it.
