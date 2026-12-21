# portability: Gotchas

> Windows behaviour of the shared crates.

- **Unverified**: no test of the shared crates has run on Windows yet; the `windows` CI job is the first.
  The cfg(windows) tests (`tilde_backslash_expands_on_windows`, `collapse_writes_tilde_backslash_on_windows`,
  `default_data_files_are_local_app_data_on_windows`, `data_is_kept_in_local_app_data_on_windows`) only run there.
- `store_file`: `fs::rename` over the data file fails on Windows if another program holds it open without
  FILE_SHARE_DELETE (some editors). `StoreFile` never keeps it open, and std opens files with that share flag.
  `write_private` closes the temp file before the rename and removes it if the rename fails.
- Cross `cargo check` from Linux: `cc-providers` fails in the `aws-lc-sys` build script (host `cc` cannot
  build it for msvc: `pthread_rwlock_t`, no NASM); it needs a real MSVC toolchain. `cc-tools` checks
  cleanly since C3 (no `cc-desktop`).
- Test-only temp dir names (`cclinux-chart-…`, `cclinux-wav-…`) still say cclinux; harmless.
- `cc_capture::entry::is_terminal` lists Linux terminal desktop ids only (it is data). The Windows desktop crate
  must add its own ids (Windows Terminal, conhost, …) before it relies on the paste chord.
- Paths in tests: on Windows `canonicalize` gives `\\?\C:\…` (verbatim), where `/` is not a separator, so
  `root.join("a/b")` is a different file. Join one part at a time. `collapse_home` writes `~\` on Windows.
