//! `WhisperCli` as a process: two runs at once each hear their own clip (the
//! wake word check beside a command), and a run given up on ends whisper and
//! leaves no temp file. A shell script stands in for whisper-cli (Unix only);
//! no model is loaded and nothing is recorded or played.

#![cfg(unix)]

use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

/// A fresh folder with a fake `whisper-cli` running `body` (`$f` is the WAV
/// it was given, `$dir` the folder) and an empty model file.
fn fake(body: &str) -> (PathBuf, WhisperCli) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cc-audio-whisper-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = dir.join("whisper-cli");
    let script = format!(
        "#!/bin/sh\ndir=\"$(dirname \"$0\")\"\n\
         while [ $# -gt 0 ]; do [ \"$1\" = \"-f\" ] && f=\"$2\"; shift; done\n{body}\n"
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let model = dir.join("ggml-test.en.bin");
    std::fs::write(&model, b"").unwrap();
    let mut w = WhisperCli::new(bin.to_string_lossy(), model);
    w.threads = 1;
    (dir, w)
}

fn clip(samples: usize) -> AudioClip {
    AudioClip {
        samples: vec![100; samples],
        sample_rate: RATE,
    }
}

#[tokio::test]
async fn two_runs_at_once_each_hear_their_own_clip() {
    // Says how many bytes its WAV has, after a moment (both runs overlap).
    let (dir, w) = fake("sleep 0.3\nwc -c < \"$f\"");
    let (short, long) = (clip(1000), clip(3000));
    let (a, b) = tokio::join!(w.transcribe(&short), w.transcribe(&long));
    // A WAV is a 44-byte header and two bytes a sample.
    assert_eq!(a.unwrap().trim(), "2044");
    assert_eq!(b.unwrap().trim(), "6044");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_run_given_up_on_ends_whisper_and_leaves_no_file() {
    // Notes its WAV, then would finish a second later.
    let (dir, w) = fake("echo \"$f\" > \"$dir/given\"\nsleep 1\ntouch \"$dir/finished\"");
    let heard = clip(1000);
    let given_up = tokio::time::timeout(Duration::from_millis(400), w.transcribe(&heard));
    assert!(given_up.await.is_err(), "still running when given up on");
    let wav = std::fs::read_to_string(dir.join("given")).unwrap();
    assert!(
        !Path::new(wav.trim()).exists(),
        "the temp file was left: {wav}"
    );
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(
        !dir.join("finished").exists(),
        "whisper ran on after the run was dropped"
    );
    let _ = std::fs::remove_dir_all(dir);
}
