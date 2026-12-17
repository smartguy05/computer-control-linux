# screenshot-flash-sound: Notes
- Symptom: every screenshot flashes the screen and plays the shutter sound.
- Root cause: the XDG Screenshot portal on GNOME always flashes and plays the sound. Fix: read frames from the RemoteDesktop ScreenCast PipeWire stream instead (Phase 2).
