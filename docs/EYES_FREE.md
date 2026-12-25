# Eyes-free: setting it up for someone who listens instead of looks

This page is for the helper (a family member, a friend) who sets the assistant up for someone who
hears and speaks well but cannot read the screen. You turn on one setting. After that the assistant
is meant to be used by voice alone.

## The one switch

Add this line at the very top of the config file, above every `[section]` (`cclinux config`
prints where the file is):

```toml
profile = "eyes_free"
```

Then restart the assistant. `cclinux config --show` prints every setting in effect, with the
profile's values filled in, and says the profile is on.

Written below a `[section]` line (for example at the end of the file, after `[ui]`), the line
belongs to that section and does nothing: `cclinux config` and `cclinux doctor` then warn
"`profile` under [ui] does nothing". A misspelt name ("eyesfree") stops the assistant from
starting with a message that lists the names there are.

The profile only fills in settings the file does not set. Anything you write in the file yourself
still wins. For example, this keeps everything else but turns the wake word off:

```toml
profile = "eyes_free"

[voice]
wake = false
```

Without the line, nothing changes: the same sounds and spoken lines as before, and every safety
setting off. The new sounds and "Still working on it." come from `voice.state_cues`, and the voice
commands below from `voice.spoken_adjustments`; the profile turns both on, and without the profile
you can set either alone.

## What it turns on

| Setting | Value | Why |
|---|---|---|
| `voice.wake`, `voice.greet` | on | He says the name ("Juniper") instead of finding a button. The hello at start-up names the word. |
| `voice.follow_up_ms` | 30000 | He can go on without the name for 30 seconds after an answer. |
| `voice.turn_check` | `"if_key"` | When an OpenAI key exists, a pause that sounds unfinished ("open my email and…") keeps listening. |
| `voice.silence_ms`, `long_pause_ms` | not changed | Slow speech with pauses is never cut off sooner than for anyone else, and a clear command is not slowed: a longer fixed pause would be paid on every command. |
| `voice.carry_on_ms` | `5000` | Cut off anyway? Go on talking within 5 s, before it did anything: it stops and takes the whole sentence, no wake word needed. |
| `voice.adapt_pauses` | `true` | It learns how long you pause (numbers only, `pace.json`) and waits that long for you, never less than `silence_ms` and never more than 2 s. |
| `voice.stt` | `openai` | Speech to text in the cloud, so a modest PC does no heavy work. **His spoken requests (and spoken answers to questions) are sent to OpenAI** to be turned into text. So is speech in the follow-up window after an answer, before it is judged whether it was meant for the assistant: side talk in the room just then is uploaded too. A wake-word detection the local check accepts (or skips: a very confident score, `wake_verify = false`, or no whisper installed) starts a recording that is uploaded, so after a false detection what the room says next is sent as well. Offline, without an OpenAI key or on an error, local whisper hears that request instead when it is installed. The wake word and its double check always stay on the computer. Set `stt = "whisper"` to keep speech local. |
| `voice.tts`, `tts_style` | `openai`, "calm, clear, unhurried" | A natural voice. Without an OpenAI key or offline, piper, then the system voice. |
| `voice.speech_rate` | 0.9 | A little slower than normal. |
| `voice.cue_volume` | 1.5 | The state sounds are easier to hear. |
| `voice.state_cues` | on | The heard, working, failed and stopped sounds and "Still working on it." below. |
| `voice.spoken_adjustments` | on | "Talk slower", "say that again" and the other voice commands below are answered at once. |
| `voice.narrate`, `narrate_steps` | on | He hears what is happening, including each step on screen ("Clicking Reply."). |
| `voice.describe_for_listening` | on | The screen is described for someone who cannot see it: the most important thing first, no positions or colours, short sentences. |
| `control.screen_context`, `allow_actions` | on | The assistant can see the screen and act on it. |
| `control.confirm`, `approve_by`, `pace` | `risky`, `voice`, `guided` | Steps that are hard to undo (send, delete, buy, install, remote access) are asked aloud and answered by voice. Opening a folder, looking, and checking a file are not asked. A download is asked ("Should I download this file?") only when he did not ask for it himself: "download the manual" or a yes to "Shall I download it?" is enough. Keeping a file the browser warned about, and remote-access programs, are always asked. Opening or running an installer or a program is asked when the step's description names it as one; opening an ordinary document or a disc image is not. The check reads the assistant's own description of the step, so a step it describes wrongly is judged by that description (`docs/ACTIONS.md`). Steps go a little slower. |
| `memory.learn` | on | It remembers his preferences and routines from what he says. |
| `ui.big_key` | `Scroll_Lock` | One big key (or a USB big button that sends it): press to talk, press while asked to mean no, hold to stop. It never means yes. Used by the Windows build; cclinux does not read it yet. |
| `ui.scale`, `high_contrast` | 2.0, on | A bigger, high-contrast overlay where the platform has one (the Windows build). cclinux's GNOME overlay ignores them. |

`voice.idle_reminder_minutes` stays 0 (off). Set it, for example to 60, if he forgets the name: after
that long with nothing said or done, the assistant says "Say 'Juniper' when you need me."

## What he hears

| What is happening | What he hears |
|---|---|
| He said the name and paused | A soft tock: go on. |
| It took what he said | A short "heard" sound. |
| It started working | A "working" sound, once (not when it is already talking). |
| It works for a while with nothing to say | "Still working on it." after about 6 seconds of quiet, then at most every 20 seconds. Never while he is talking or a question is open, and not after Stop. |
| Each step on screen (the task he is waiting for; never a background task's steps) | A short line before it: "Clicking Reply.", "Typing.", "Scrolling down.", "Opening Mail." The step waits (up to 2 seconds) for the line to start. Never what is typed, and never numbers or positions. |
| It does something out of sight (find, download, look up) | One line, "I'll download the latest FreeBSD ISO and tell you when it's ready.", then nothing until one line says how it ended or asks him. "No, do it here" right after ("actually do that here instead of the background") brings it to his screen, "never mind", "stop that" or "cancel that" ends it: "Okay, I stopped that." "Stop the background task" works at any time. These are acted on at once, without the usual checks whether he had finished or meant it, so somebody else's "stop" in the seconds after a reply counts too. |
| A download or copy he asked for, on his screen or out of sight | Nothing while it goes on, then one line when it is really there: "Your free BSD ISO download is ready.", or "The download stopped partway." What else he asked ("and tell me which version it is") is answered at once. If no file is ever seen: "I didn't see the download start." If the assistant itself waits long for a file: "I'm still waiting for the file.", once. The line waits until he and the assistant have finished talking, and never comes into a question. Stop ends the wait. (`background.tell_when_done`, on.) |
| A step needs his OK | The question aloud ("Should I send the email to Sarah?"), then a "waiting" sound: answer yes or no. A purchase needs its own word: "yes, buy it". |
| Something went wrong | A "failed" sound, then what went wrong in words. |
| Stop took effect (the Stop key, or "stop" said to a question, over what it says, or by itself) | A "stopped" sound, once, also when nothing was running. It ends everything at once: what it says, what it is listening to (also words he had just said: they never become a request), the task on his screen and its questions. After it only his name wakes it. When a task it took out of sight by itself some time ago goes on, one line says so and how to end it, once for each task (say his name first, then "stop the background task"). |
| It did not catch what he said | A low note, and "I didn't catch that" in the panel. |

The assistant chooses by itself what it does out of sight (`background.by_context`). The profile leaves that
on: he sees neither screen, hears the same line and the same result either way, and what he had open
stays as he left it. His email, bank and other accounts always stay on his own screen, where he is signed in. To have
everything done on his screen unless he says "in the background", set `background.by_context = false`.

To silence every one of these sounds (the words stay), set `voice.cues = false`. To keep only the
sounds an install has without the profile (listening, the low note, and a spoken question's
waiting sound and the stopped sound after "stop" to it), set `voice.state_cues = false`: that also ends "Still working on it.".

## Voice commands that need no model

With the profile (or `voice.spoken_adjustments = true`) these are answered at once, without the
model. They last until the assistant is restarted (the config file is not changed):

- "Talk slower", "slower", "speak more slowly", "slow down"; "faster", "talk faster".
- "Louder", "speak up"; "quieter", "not so loud" (within safe limits, never silent).
- "Say that again", "repeat that", "what did you say": repeats the last answer.
- "Shorter answers", "keep it short": answers stay to one or two sentences.

They must be the whole thing said (the name and "please" are fine). "Play it louder on YouTube",
"make the text bigger" or "say that again in French" are ordinary requests. While a question is
being asked, or a background task waits for his yes or no, they do nothing: answer the question
first ("say that again" then repeats the question). After "Want me to try again with a stronger
model?", "say that again" repeats the offer and a "yes" after it still retries.

Without the key they are requests like any other and go to the model, as before. They are also
left to the model whenever nothing is spoken (`voice.mode = "off"`, `speak_replies = false` or the
live voice), so a typed "louder" is never swallowed without an answer.

To make a speed or volume permanent, set `voice.speech_rate` (0.5 to 2.0) or `voice.cue_volume` in the
file.

## What still needs a helper

- **Passwords and codes.** The assistant never types a password, a one-time code, a PIN or a card
  number. When a page needs one it says so: he types it himself, or asks you.
- **Scams.** Pages that say the computer is infected, give a number to call, ask to install
  remote-access software, or ask for gift cards, a wire transfer or crypto: the assistant warns him
  out loud and does none of it. It never calls a number or installs remote-access software because a
  page said to. Tell him that a real company never asks for that.
- **Setting up.** Recording the wake word (`cclinux wakeword setup`), the keys (`cclinux key set
  openai`), the microphone and speaker (`voice.input_device`, `output_device`) and problem reports
  (`[report]`, [REPORTS.md](REPORTS.md)) are done by you.
- **Talking over it.** On Linux the system does not cancel the assistant's own voice in the
  microphone, so he cannot interrupt a long answer by talking: say the name, or press Stop.
