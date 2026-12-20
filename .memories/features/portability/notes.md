# portability: Notes

> crates/core/src/{app.rs,home.rs,store_file.rs,config/load.rs}; the shared crates that a Windows binary (ccwin) reuses.

- `cc_core::app`: `AppId { name, env_prefix }`, one process-wide `OnceLock`. `crates/app/src/main.rs` calls
  `app::set(AppId::CCLINUX)` first thing. Unset means cclinux, so tests and Linux behaviour stay as they were.
  Setting a different app later is a `CoreError::Config` and changes nothing.
- Uses: `config::dirs()` (ProjectDirs), `registry::default_output_dir` (`Pictures/<app>`), whisper/piper temp
  files (`temp_path`), mic/speaker thread names, the wake word and key hints, the demo text, the HTTP user
  agent (`http::client`, built once), the .eml MIME boundary, `CCLINUX_LOG` (`env_var("LOG")`).
- `cc_core::home`: `home_dir()` is `directories::BaseDirs` (reads `$HOME` on Linux, the profile folder on
  Windows). `expand_home_in(path, home)` is the test seam: edition 2024 makes `set_var` unsafe, which is
  forbidden, so tests pass the home folder in. `~\` expands only on Windows.
- `config::data_dir()` is `ProjectDirs::data_local_dir()` (same as `data_dir()` on Linux; `%LOCALAPPDATA%\<app>\data`
  on Windows, so models do not roam). `config_dir()` stays roaming (`%APPDATA%\<app>\config`).
- `default_data_file(app, rel)`: the default whisper/piper paths. Unix keeps the literal
  `~/.local/share/<app>/<rel>` (does not follow `$XDG_DATA_HOME`, as before); Windows gets an absolute path.
- Check without a Windows machine: `rustup target add x86_64-pc-windows-msvc`, then
  `cargo clippy -p cc-core -p cc-audio -p cc-embed -p cc-capture --all-targets --target x86_64-pc-windows-msvc -- -D warnings`.
  CI job `windows` (windows-latest) runs clippy and the tests of those three and cc-capture.
- `cc-capture` (crates/capture): pure screen/input helpers for every desktop crate. Flat modules, nothing at the
  root: `cc_capture::{geometry, layout, frame, redact, entry}`. Depends on cc-core, image, resvg only;
  `tests/portable.rs` fails if its Cargo.toml names a platform crate. `cc-desktop` keeps the old paths with
  `pub use cc_capture::{geometry, layout}` (lib.rs), `{frame, redact}` (capture/mod.rs), `entry` (input/mod.rs).
  Check: `cargo check -p cc-capture --target x86_64-pc-windows-msvc`.
- cc-tools is platform-neutral (C3): `cc_tools::Platform { launcher, index }` and `Arc<dyn BackDesk>` are
  built in `assistant/src/wiring.rs`. `tests/portable.rs` fails if Cargo.toml names cc-desktop or `src/` runs
  gio/localsearch/xdg-open; `tests/contract.rs` pins tool names, order and usage text. Check:
  `cargo check -p cc-tools --target x86_64-pc-windows-msvc`.
- cc-assistant (C5, crates/assistant): the assistant without a platform. The binary passes `Host { desktop, back:
  Option<BackHost>, platform, secrets, privacy }` to `Parts::new`, an `OverlaySink` + `OverlayCaps` to
  `overlay::forward`, a `Notifier` and `AppLauncher` to `Hub::new`, `Secrets` to `Voice::new` and
  `memory::learning_model`. cc-ui depends on it for `UiEvent` and the peek types (re-exported at the old paths;
  `crates/app/tests/ui_paths.rs`). `tests/portable.rs` walks the manifests (direct and through workspace crates) and
  greps `src/` for platform names, Wayland variables, `gio`/`notify-send`/`xdg-open`/`date` and `cclinux`.
  Cross-check from Linux: see gotchas (aws-lc-sys override).
