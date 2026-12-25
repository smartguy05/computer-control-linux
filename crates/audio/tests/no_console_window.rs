//! On Windows a program started through `exe::command` has no console window, and
//! its pipes work. PowerShell stands in for the speech programs and asks Windows
//! itself (`GetConsoleWindow`), so nothing here needs `unsafe`.
//!
//! The test process may have no console window either (CI), and a child without the
//! flag would then inherit that: a pass there proves the pipes and that the flag is
//! accepted. The flag's value is held by the tests in `src/exe.rs`, and that `command`
//! sets it only by `the_helper_sets_the_flag_on_windows` in `tests/spawn_scope.rs`.

#![cfg(windows)]

use std::process::Stdio;
use tokio::io::AsyncWriteExt;

const ASK: &str = r#"
$k = Add-Type -PassThru -Namespace CcAudioTest -Name Kernel -MemberDefinition '[DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow();'
$heard = [Console]::In.ReadToEnd().Trim()
[Console]::Out.WriteLine('window=' + $k::GetConsoleWindow().ToInt64() + ' heard=' + $heard)
[Console]::Error.WriteLine('told')
"#;

#[tokio::test]
async fn a_child_has_no_console_window_and_keeps_its_pipes() {
    let mut child = cc_audio::exe::command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ASK])
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"hello").await.unwrap();
    drop(input);
    let out = child.wait_with_output().await.unwrap();
    let (said, told) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(out.status.success(), "{told}");
    assert_eq!(said.trim(), "window=0 heard=hello");
    assert!(told.contains("told"), "{told}");
}
