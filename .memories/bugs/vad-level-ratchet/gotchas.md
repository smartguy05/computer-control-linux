# vad-level-ratchet: Gotchas

> End of speech: audio/src/vad.rs, audio/src/record.rs, assistant/src/voice/hear.rs.

- SETTLE has little margin: a TV at 1/6 ends a long request only because 0.992^80 keeps the bar above it. Tests: `a_tv_still_ends_a_long_request`, `quieter_voices_in_the_room_do_not_keep_it_open`.
