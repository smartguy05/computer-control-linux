# Settings window

Every setting in `~/.config/cclinux/config.toml` (or the file `CCLINUX_CONFIG` names) can be changed
in a window, without editing the file. It is meant for the helper setting the computer up for someone
with poor sight or memory, and for a low-vision user: plain words, large text, full keyboard use, and
an accessible name and description on every control.

## Opening it

- the tray's **Settings…**
- the gear button in the panel
- `cclinux settings` in a terminal (the running assistant opens its window; with none running the
  window opens on its own, and its changes apply at the next start)

One window at a time: asking again brings the open one to the front. The assistant (the model) can
never open it, read it or change it: no tool, action or spoken request reaches it.

## What it shows

- **Eyes-free profile** first: the switch, what the profile is for, and the settings it supplies now.
  Anything you set yourself still wins over the profile.
- One page per section ("What the assistant may do", "Talking and listening", "Keys and cards",
  "Hidden apps", …). The everyday settings show at once; **Show advanced settings** adds the
  technical ones. **Find a setting** searches labels and help (advanced ones too).
- Each setting says where its value comes from: *Set in the settings file*, *From the eyes-free
  profile*, *Built-in default*, or *Changed, not saved yet*. Settings that weaken a protection
  (letting it act, never asking, spoken approvals, hidden apps, learning, recent files, problem reports,
  speech or text sent to OpenAI) carry a **Careful:** note beside them.
- **Keys** last: each API key and the GitHub token for problem reports says only *Stored* or *Not
  stored*. You can paste a new one (Add / Replace) or Remove it; a key is never shown, written to the
  settings file or logged. It goes to the GNOME keyring (a key set in the environment stays set).
- Microphone and speaker are chosen from the devices found; a configured device that is not plugged
  in stays in the list.

## Saving

**Save** (Ctrl+S) writes only what differs from the profile or the built-in default, keeps your
comments, order and any keys it does not know, and keeps the old file beside it
(`config.toml.YYYYMMDD-HHMMSS.bak`, the newest five). Nothing is written when a value does not fit (the
setting says why), or when the file was changed somewhere else since the window opened it.
**Back to default** removes a setting's line; **Undo all changes** drops everything not saved.

New settings need the assistant to restart. When it is idle it restarts at once. When it is working on a
request, waiting for your answer to a step, or running a background task, it asks first: **Restart
now** stops that work and skips a waiting step (it is never done), **Later** keeps the new settings for
the next start. A restart never approves anything.

## Privacy

The window lists the hidden apps and the safety switches, so it is private: while it is open the
assistant's own windows (the panel and this window) are blurred in every screenshot like a hidden app
that cannot be allowed, and without the overlay extension's window list no screenshot is taken at all.
The model's clicks and keys are refused on the panel and on this window (`own window:`). The `open` and
`draft_email` tools refuse the config folder and its backups.

Limit: a separate `cclinux ask` in a terminal while a standalone `cclinux settings` window is open (no
assistant running) does not know the window is open; it still refuses input on it when the overlay
extension is there, but its screenshots are not blurred.
