# portability: Todos

> Shared crates on Windows.

- [ ] Add `cc-providers` to the `windows` CI job once it is shown to build with MSVC (aws-lc-sys).
- [ ] `cclinux`-named strings still in `crates/app` (clap name, keyring service) belong to the Linux binary; leave them.
- [ ] Windows terminal ids for `cc_capture::entry::is_terminal` (or a per-platform list) with the Windows desktop crate.
- [ ] Watch the first `windows` CI run of `cargo test -p cc-tools`: its tests were made path-neutral by reading
  (separators, `Path::join`), never run on Windows. `allowed_target` (`open`) only accepts `/` and `~/` paths: a
  Windows launcher will want `C:\` and `~\` too, which changes the tool contract (docs/ACTIONS.md, prompts).
- [ ] `privacy::Policy::normalize` trims only `.desktop`; trim `.lnk` too when the Windows launcher lists shortcuts.
- [ ] `crates/app/src/daemon.rs` is over 400 lines (472 after C5 added the Notifier; 461 before). Its hotkey, IPC and
  tray handling stayed in place in C5: no `HotkeySource`/`IpcServer` traits yet. Extract them when the Windows binary
  needs the same event loop, instead of copying it.
