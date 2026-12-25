//! `Piper` as a process: it is fed the text on stdin, and a reply that is stopped
//! ends it. A shell script stands in for piper (Unix only); nothing is played.

#![cfg(unix)]

use cc_audio::tts::Piper;
use cc_core::traits::{AudioClip, SpeechRate, TextToSpeech};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

/// A fresh folder with a fake `piper` running `body` (`$dir` is the folder, `$4` the
/// WAV it must write), a voice file and `ready.wav` to copy.
fn fake(name: &str, body: &str) -> (PathBuf, Piper) {
    let dir = std::env::temp_dir().join(format!("cc-audio-piper-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = dir.join("piper");
    std::fs::write(
        &bin,
        format!("#!/bin/sh\ndir=\"$(dirname \"$0\")\"\n{body}\n"),
    )
    .unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let voice = dir.join("voice.onnx");
    std::fs::write(&voice, b"").unwrap();
    let clip = AudioClip {
        samples: vec![7; 4],
        sample_rate: 16_000,
    };
    cc_audio::wav::write(&dir.join("ready.wav"), &clip).unwrap();
    let piper = Piper {
        bin: bin.to_string_lossy().into_owned(),
        voice,
        rate: SpeechRate::default(),
    };
    (dir, piper)
}

#[tokio::test]
async fn it_reads_the_text_and_its_wav_is_the_answer() {
    let (dir, piper) = fake("text", "cat > \"$dir/heard\"\ncp \"$dir/ready.wav\" \"$4\"");
    let clip = piper.synthesize("Good **morning**").await.unwrap();
    assert_eq!((clip.samples.len(), clip.sample_rate), (4, 16_000));
    let heard = std::fs::read_to_string(dir.join("heard")).unwrap();
    assert_eq!(heard, "Good morning");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_stopped_reply_ends_it() {
    let (dir, piper) = fake(
        "stop",
        "touch \"$dir/started\"\nsleep 1\ntouch \"$dir/finished\"",
    );
    let stopped = tokio::time::timeout(Duration::from_millis(400), piper.synthesize("hi"));
    assert!(stopped.await.is_err(), "still running when stopped");
    assert!(dir.join("started").exists());
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!dir.join("finished").exists(), "piper ran on after a stop");
    let _ = std::fs::remove_dir_all(dir);
}
