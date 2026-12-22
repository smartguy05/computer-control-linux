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

One window at a time, whichever way it was opened: asking again brings the open one to the front, and
when another program already has it open (`cclinux settings` started before the assistant) the panel
says *The settings window is already open*.

No tool, action or spoken request of the assistant (the model) reaches the window, reads it or changes
the settings. The model could still click the tray's **Settings…** or the panel's gear like any
button, or type `cclinux settings` in a terminal, so while it is working on a request the window does
not open: you are told *The settings open once the assistant has finished what it is doing. Press Stop
to end it now, then open the settings again.* While a step waits for your answer the model is stopped,
so the window opens then (and opening it approves nothing).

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
  settings file or logged. It goes to the GNOME keyring. A key set in the environment
  (`ANTHROPIC_API_KEY`, `CCLINUX_GITHUB_TOKEN`, …) is used first, so the window says so: adding or
  removing that key here is not used while the environment sets it. After Save each key shows what the
  keyring and environment say then.
- Microphone and speaker are chosen from the devices found; a configured device that is not plugged
  in stays in the list.

## Saving

**Save** (Ctrl+S) writes only what differs from the profile or the built-in default, keeps your
comments, order and any keys it does not know, and keeps the old file beside it
(`config.toml.YYYYMMDD-HHMMSS.bak`, then `-1`, `-2`, … for more in the same second; the newest five).
When the settings file is a link (a dotfiles folder), the file it points to is changed and the link
stays. Nothing is written when a value does not fit (the setting says why), or when the file was
changed somewhere else since the window opened it. **Back to default** removes a setting's line, also
a line the assistant cannot use (shown with its problem) and, for the approvals, the older
`confirm_each_step` line; **Undo all changes** drops everything not saved.

New settings need the assistant to restart. When it is idle it restarts at once. When it is working on a
request, waiting for your answer to a step, or running a background task, it asks first: **Restart
now** stops that work and skips a waiting step (it is never done), **Later** keeps the new settings for
the next start. A restart never approves anything.

Before restarting, the window checks that the assistant can start with the saved settings (for
example that the chosen model's key is stored). When it cannot, nothing is restarted: the window says
what is missing, the assistant keeps running with the settings it started with, and you can fix it
and press Save again.

## Privacy

The window lists the hidden apps and the safety switches, so it is private: while it is open the
assistant's own windows (the panel and this window) are blurred in every screenshot like a hidden app
that cannot be allowed, and without the overlay extension's window list no screenshot is taken at all.
The model's clicks and keys are refused on the panel and on this window (`own window:`). The `open` and
`draft_email` tools refuse the config folder and its backups.

The window holds a lock (`cclinux-settings.lock` beside the socket) while it is open, and every
program that takes screenshots for the model checks it: the assistant, a one-shot `cclinux ask`, and an
assistant started while a `cclinux settings` window is open all hide it the same way.

**Without the overlay extension** the shell's window list cannot be had, so:
- while the settings window is open every screenshot and input action is refused (*the settings
  window is open … Close the settings window, then ask again*);
- while it is closed, nothing keeps the model's clicks and keys off the panel: it could type into the
  panel's box or press its buttons, as before this window existed. Its gear does not open the window
  while the model is working (above), but the panel itself is not protected. Install the extension
  (`scripts/install-extension.sh`) to protect it.
