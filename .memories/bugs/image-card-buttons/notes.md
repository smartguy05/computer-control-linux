# image-card-buttons: Notes

> Picture card and pill caption: extension/cclinux-overlay@cclinux.dev/{image_card,pointer,pill}.js.

- Symptom (2026-12-18): after a generated picture appeared, its Open and Show in Files buttons did nothing and the
  desktop "seemed stuck"; the pill kept saying "Thinking…" after the request had finished.
- Root cause 1: `ImageCard` started a drag on **any** press (buttons included), took `global.stage.grab` and
  returned STOP, then waited for a bubbling `button-release-event` that St.Button keeps. The click never fired and
  the grab stayed, so the card took all pointer input. Same bug the pill had (overlay gotchas, 2026-12-18).
  Fix: the card uses `pointer.js` `Drag` (never starts on a button, ends on the captured release or on motion with
  no button held).
- Root cause 2: the pill's caption fade timer (9 s) gave up when the state was not resting or speaking at that
  moment (here: the user was already talking, a follow-up). The status caption "Thinking…" stayed until the next
  caption, and `setState` does not replace a status caption. Fix: the timer looks again (SOURCE_CONTINUE).
- The app side was fine: the turn ended, the answer streamed and was spoken, and the bridge sent `armed`.
- Regression test: none automatic (the headless harness has no pointer). Verified only that the extension loads
  and ShowImage/Caption/SetState run without JS errors in a capped headless shell.
