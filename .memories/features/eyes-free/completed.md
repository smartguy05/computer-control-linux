# Eyes-free: done

- 2026-12-21: Phase C7. `profile = "eyes_free"` (overlay under the file's keys, `config --show`),
  `TurnCheck` if_key, `<PREFIX>_CONFIG`, `ui.{stop_hotkey,big_key,scale,high_contrast}`, shared
  `SpeechRate` in piper/espeak-ng/OneCore/OpenAI voice, the chain ending in the system voice, state
  tones through `Voice::chime` with `voice.cues`, `Parts::sounds` seam, step announcements, "still
  working", the idle reminder, spoken adjustments, the listener and scam/password prompt rules, the echo
  start-up line. Mutation-checked: profile-wins-over-file and adjustments-before-the-floor both fail tests.
  Tests pass in the Windows VM (cc-core, cc-audio, cc-assistant).
- 2026-12-21: Review fixes. Adjustments never taken while a background step waits for its spoken
  answer; the retry offer kept through "say that again" (`Taken::Again`); the live voice gets the
  protections and listener rules (`templates/protect.md`); `ui.stop_hotkey` reaches the portal;
  "still working" counts silence from the end of speech, questions and his own words, and ends on
  Stop; the working tone is held back only by speech; `StepPlan` in `AgentEvent::Planned` decides
  announcements; steps wait for their announcement (`narrate/cue.rs`, `Confirmer::before_input`).
- 2026-12-21: Plan-owner fixes. New sounds opt-in: `voice.state_cues` (off by default, on in the
  profile) for heard/working/failed, the Stop key's stopped tone and "still working"; a default-config
  session test records nothing new. Step announcements only for the primary worker. Unknown profile
  names list the valid ones; a misplaced `profile` key is a warning (config, doctor, log).
- 2026-12-21: Second plan-owner pass. Spoken adjustments opt-in (`voice.spoken_adjustments`, profile on)
  and only where replies are spoken; the example config comments out the profile's keys (tested with
  `profile` uncommented); files without `profile` parse with `toml::from_str` (errors keep their line);
  a session test for "Still working on it." (`Parts::patience`, `MockModel::delayed`).
