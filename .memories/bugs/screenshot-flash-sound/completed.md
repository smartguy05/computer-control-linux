# screenshot-flash-sound: Completed
- 2026-12-16: Silent capture from the RemoteDesktop ScreenCast streams (`desktop/src/capture/{frame,stream}.rs`). Frames are copied only on demand plus a 2 s refresh, then composed across monitors (`frame::compose`, tested). The portal is a fallback only. The daemon warms the stream up at startup (`Desktop::warm_up`). The cursor is embedded in the frames.
