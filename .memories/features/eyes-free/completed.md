# Eyes-free: done

- 2026-12-21: Phase C7. `profile = "eyes_free"` (overlay under the file's keys, `config --show`),
  `TurnCheck` if_key, `<PREFIX>_CONFIG`, `ui.{stop_hotkey,big_key,scale,high_contrast}`, shared
  `SpeechRate` in piper/espeak-ng/OneCore/OpenAI voice, the chain ending in the system voice, state
  tones through `Voice::chime` with `voice.cues`, `Parts::sounds` seam, step announcements, "still
  working", the idle reminder, spoken adjustments, the listener and scam/password prompt rules, the echo
  start-up line. Mutation-checked: profile-wins-over-file and adjustments-before-the-floor both fail tests.
  Tests pass in the Windows VM (cc-core, cc-audio, cc-assistant).
