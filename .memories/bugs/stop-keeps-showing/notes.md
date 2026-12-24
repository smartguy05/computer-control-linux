# stop-keeps-showing: Notes

> One Stop: assistant/src/{session/commands.rs,session/stop.rs,voice/,overlay/}, core/src/session/{input,toolbox}.rs, app/src/{daemon,ipc}.rs, ui/src/tray.rs.

- Reported 2026-12-23: "I pressed stop because I misspoke and it was still trying to do things, or at least it showed like it was"; "it just kept showing what it had".
- The log fits this reading (inferred: a Stop left no line then): the reply ended, a 14.1 s follow-up was being recorded, Stop came during it. The clip was transcribed at 21:47:52 all the same and came to nothing (noise: no "was that for me?" check and no turn followed).
- Every path (shortcut, pill, Esc twice, panel, tray, `cclinux stop`) sent `UiCommand::StopAll`. Its arm cancelled the turn, answered the cards, called `Voice::stop`, sent "Stopped.".
- Root causes:
  1. `Voice::stop` aborts only the Talk key's task. The hands-free loop's `wake_command`, `follow_up` and `carry_on` are awaited in that loop and never told: they record on, show Listening and Thinking again after Stop's Armed, and submit what they heard.
  2. The bridge clears nothing on a Stop. `State(armed)` becomes "thinking" while `busy > 0`; marks go only at the next `Started`; the user's and assistant's words are never cleared; events of the stopped turn still on their way are drawn.
  3. A tool in progress is not raced with the cancel: the turn (and "thinking") lasts until it returns, and a tool that ends the turn is then answered.
  4. `run_input` does not look at the cancel after the pause before a step (`Pace::Guided`, or a narrated step's line: the eyes-free profile), also after a yes or a countdown: the step runs after the Stop.
  5. "Stop" said: with a turn running only its cancel flag is set (its card stays up, speech goes on); with none it is a request to the model. In `carry.rs` and `own.rs` it stops the voice and the turn, not the cards.
- The model call itself was already dropped at once (`session/ask.rs`), and a countdown answered after the Stop never ran its step.
- Not an extension fault, but one limit there: `pill.js` `_addTranscript` returns early for empty words, so an *opened* transcript keeps its old text after `Caption(user, "")`.
