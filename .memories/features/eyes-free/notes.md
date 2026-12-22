# Eyes-free profile (phase C7, SPEC §3, §5.1–§5.4)

For a user who hears and speaks well but cannot read the screen. One switch: `profile = "eyes_free"`.
Helper-facing doc: `docs/EYES_FREE.md`.

## How it works
- `core/src/config/profile.rs`: `defaults(Profile)` is a TOML table; `parse(text)` reads the file to a
  `toml::Table`, merges it over the profile's table (tables merge, file values win), then deserializes.
  "Set in the file" is decided on the text, so `wake = false` or a value equal to the default wins.
  A file's `confirm_each_step` without `confirm` removes the profile's `confirm`. `load_from` uses it.
  `describe(&Config)` = `<app> config --show` (`# Warning:` lines, a `#` comment naming the profile, then TOML).
  Unknown name: `Profile::named` errors listing `Profile::ALL`. A `profile` key in any table (TOML puts
  a line after `[ui]` there) is ignored as before but pushed to `Config::warnings` (`#[serde(skip)]`):
  printed by `config`, `config --show`, `doctor`, and `tracing::warn!` once in `session::run`.
- The profile leaves `silence_ms`/`long_pause_ms` alone (never shortened, and not lengthened: a longer
  fixed pause is paid on every command). For older speakers who pause longer it sets `carry_on_ms = 5000`
  (go on within 5 s of a command that has done nothing yet: joined and sent again) and
  `adapt_pauses = true` (his pace lengthens `silence_ms` up to 2 s), 2026-12-22; with `turn_check` the
  graded wait (0.7–1.5 s for a doubtful score) applies to everyone. 5 s: a slow speaker restarts late,
  and the window closes anyway as soon as the turn plans a step or begins its reply. `turn_check = "if_key"`:
  `TurnCheck {Off, On, IfKey}` written `false | true | "if_key"`; `TurnCheck::wanted(has_key)` in
  `assistant/src/voice/mod.rs::turn_judge` (IfKey without a key is quietly off; On warns).
- `config_path()` honours `<PREFIX>_CONFIG` (`config_path_from`, pure; blank = default; `~/` expanded).
- New keys: `voice.{speech_rate, narrate_steps, cues, describe_for_listening, idle_reminder_minutes}`,
  `ui.{stop_hotkey ("<Super><Alt>Escape"), big_key (""), scale (1.0), high_contrast (false)}`.
  cclinux does not read `big_key`, `scale`, `high_contrast` (the Windows binary does).
- Speech rate: `cc_core::traits::SpeechRate` (shared atomic, 0.5–2.0, NaN/inf = 1.0). Voice and every
  engine hold a clone: piper `--length_scale` 1/rate, espeak-ng `-s` 175×rate, OneCore via
  `tts::onecore::AtRate`, OpenAI voice via words in the instructions (`realtime/openai/pace.rs`; a new
  rate reconnects so the session.update carries it). At 1.0 no extra argument: Linux unchanged.
- Engine chain: `voice/engines.rs::plan` → OpenAI (chosen + key), piper, `system_voice_at` (espeak-ng /
  OneCore).
- Tones: `voice/state.rs::Voice::chime(Tone)` is the only way a state tone plays; `voice.cues = false`
  or `cue_volume = 0` silences all. `voice.state_cues` (default false; the profile sets it) gates what
  this phase added: `Tone::tells_state` (heard, working, failed), the Stop key's stopped tone
  (`Voice::stop_key_cue`; a spoken stop to a question always played it) and "still working"
  (`turn_started` returns early). Without it a default install sounds exactly as at a58e984
  (`tests/session_default_sounds.rs`). Each tone and each spoken line is told to `Parts::sounds`
  (`voice/sound.rs`). Moments: Heard (`listen.rs`, `follow_up.rs`), Working (foreground `Started`, if
  not speaking, `working.rs`), Failed (`session/events.rs`, before the failure line), Stopped (`StopAll`
  and a spoken stop; `stopped_cue` dedupes within 2 s), Waiting (approvals), Listening/Done (as before).
- "Still working on it.": `voice/still.rs` (`StillWorking`, `Patience` 6 s / 20 s, `watch` loop on
  tokio's clock) started by `Voice::turn_started`, stopped by `turn_ended` and by `Voice::stop`. Quiet =
  not speaking, no floor question, no foreground card waiting (`UiConfirmer::foreground_waiting`), the
  user not speaking (`shown == Listening` or the Talk button). Not quiet restarts the silence.
  `ask_aloud` records its question as a line (`heard_line`). Unit tests: `voice/working_tests.rs`.
- Idle reminder: `voice/idle.rs` + `Voice::start_idle_reminder` (needs a wake phrase and minutes > 0).
  No quiet-hours notion exists, so none was invented.
- Spoken adjustments: `voice/adjust.rs` (pure: whole-utterance phrase table after dropping an address
  "Juniper, …", polite openings/endings and softeners), `voice/tune.rs` (`Voice::adjust`). Called in
  `session/intercept.rs` after the floor, retry and report checks. Session only, config never written.
  "Shorter answers" sets `Parts::note` (`note.rs`, a `TurnContext` wrapper adding a line to the user
  message's matches), never the system prompt. Gain scales playback in `speak.rs` (0.25–2.0).
- Step announcements: `narrate/steps.rs` (`step_line`, `StepPacer` 1.5 s and drop while speaking) used
  by `Narrator::with_steps()`, for worker 0 only (`PRIMARY` in `narrate/mod.rs`: never an extra
  assistant's steps; background ones never reach `planned`), so the one pacer is the primary's; only `StepPlan::Runs` input steps (the agent's `plan` in
  `AgentEvent::Planned`, `session/input.rs::plan`); the model's first `say` replaces the first
  announcement. Spoken with `Voice::announce(line, started)` (not gated by `voice.narrate`); the step
  waits in `Confirmer::before_input` on `narrate/cue.rs` (`StepCues`, one cue per unasked input step,
  per worker, cleared on Started/Finished): max(pause, first audio), at most `LONGEST_WAIT` 2 s.
- Prompt: scam/password rules in `prompt/templates/protect.md` (every desktop prompt and the live
  voice's `live_instructions`, which also gets `listener.md` with `describe_for_listening`);
  `templates/listener.md` added when `AgentSettings::listener` (= `voice.describe_for_listening`).
- Echo: `voice/echo.rs::startup_line`, logged when the mic hub opens; `Voice::os_echo_cancel()`.
