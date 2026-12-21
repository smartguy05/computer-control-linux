# vad-level-ratchet: Notes

> End of speech: audio/src/vad.rs, audio/src/record.rs, assistant/src/voice/hear.rs.

- Symptom (2026-12-21): cut off after a few seconds of talking; '…site on' [pause] 'Discord on the right monitor' became two requests.
- Root cause 1: `Vad::level` started at the peak of the first frames and moved only with frames above 0.3 × level, so after a loud syllable normal speech counted as a pause.
- Root cause 2: `Vad::new` started the noise floor at `min_rms / 2`, and speech must be 3 × noise; `hear.rs` raised `min_rms` to 0.5 × the loud-quartile level, so a continuation needed about 0.75 × it.
- Fix: start level = mean of the first frames; while talking a frame moves it by at most `PEAK` (2 ×) the level; audible speech under the bar eases it down by `SETTLE` (0.008 per frame), slow enough that a TV at a sixth still ends it (also after 2 s, with the long pause). Noise starts at `min(min_rms/2, 0.006)`. `hear.rs`: continuation ≥ 0.35 × `Vad::typical_level` (median audible frame).
- `silence_ms` 900 and the long pause are unchanged (the user's rule). A `debug` line logs each utterance's end: length, level, noise.
