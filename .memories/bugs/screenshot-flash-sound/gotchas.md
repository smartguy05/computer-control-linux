# screenshot-flash-sound: Gotchas
- GNOME (mutter) sends a monitor's frame only when that monitor is repainted, so after the stream starts a still monitor has no frame. Pausing and resuming our consumer stream does NOT help. The fix is the overlay's `Repaint` (`global.stage.queue_redraw()`), called when a grab finds a monitor missing. **Unverified until the extension is loaded after log in.** Without the extension, that case falls back to the portal (flash).
- Negotiated BGRx in MemFd buffers with stride 7680 at 1920x1080 on this machine. DMA-BUF is never offered because we send no modifiers.
