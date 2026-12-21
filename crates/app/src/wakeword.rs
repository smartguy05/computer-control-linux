//! `cclinux wakeword setup|test`: record a personal wake word and try it out.
//! Everything here runs locally; no audio leaves the machine.

use anyhow::{Context, bail};
use cc_audio::wake::{WakeDetector, enroll};
use cc_audio::{MicHub, VadConfig, record_utterance};
use cc_core::config::Config;
use cc_core::traits::AudioClip;
use std::io::Write;
use std::time::Duration;

fn mic(cfg: &Config) -> anyhow::Result<MicHub> {
    MicHub::start(&cfg.voice.input_device, cc_audio::wake::RATE).with_context(
        || "opening the microphone (set voice.input_device; `cclinux doctor` lists devices)",
    )
}

/// Short phrases end quickly: stop after half a second of silence.
fn vad() -> VadConfig {
    VadConfig {
        silence_ms: 500,
        max_ms: 4_000,
        ..VadConfig::default()
    }
}

async fn take(hub: &MicHub, prompt: &str) -> anyhow::Result<AudioClip> {
    loop {
        print!("  {prompt} ");
        std::io::stdout().flush()?;
        let mut rx = hub.subscribe();
        let clip = match record_utterance(&mut rx, vad(), Duration::from_secs(8)).await {
            Ok(c) => enroll::trim(&c),
            Err(e) => {
                println!("✗ {e}, try again");
                continue;
            }
        };
        match enroll::problem(&clip) {
            Some(why) => println!("✗ {why}"),
            None => {
                println!("✓ ({:.1} s)", clip.seconds());
                return Ok(clip);
            }
        }
    }
}

pub async fn setup(cfg: &Config, phrase: &str) -> anyhow::Result<()> {
    let phrase = phrase.trim();
    if phrase.split_whitespace().count() > 4 {
        bail!("pick a short phrase (2–4 syllables work best), e.g. \"hey computer\"");
    }
    let hub = mic(cfg)?;
    println!("Wake word setup: \"{phrase}\"");
    println!("Say it naturally, the way you will use it, once per prompt.");
    println!(
        "A quiet room helps. Nothing is recorded except these samples, kept on this computer.\n"
    );
    let mut clips = Vec::new();
    for i in 1..=enroll::SAMPLES {
        clips.push(
            take(
                &hub,
                &format!("({i}/{}) Say \"{phrase}\"…", enroll::SAMPLES),
            )
            .await?,
        );
    }
    let path = enroll::default_path().context("no data directory")?;
    enroll::save(&enroll::build(phrase, &clips)?, &path)?;
    let mut detector = WakeDetector::load(&path, cfg.voice.wake_threshold)?;

    println!("\nNow let's check it. Say it twice more:");
    let mut heard = 0;
    for i in 1..=2 {
        let clip = take(&hub, &format!("(check {i}/2) Say \"{phrase}\"…")).await?;
        match detector.detects(&clip) {
            Some(score) => {
                heard += 1;
                println!("     recognised (score {score:.2})");
            }
            None => println!("     not recognised"),
        }
    }
    println!("\nSaved {}.", path.display());
    if heard < 2 {
        println!(
            "It missed {} of 2 checks. Try `cclinux wakeword setup` again in a quieter spot,\n\
             or lower voice.wake_threshold (now {:.2}) in the config.",
            2 - heard,
            cfg.voice.wake_threshold
        );
    }
    if !cfg.voice.wake {
        println!(
            "Turn it on with `wake = true` under [voice] in the config, then restart cclinux."
        );
    } else {
        println!("Restart cclinux to use it (`cclinux wakeword test` to try it first).");
    }
    Ok(())
}

pub async fn test(cfg: &Config, seconds: u64) -> anyhow::Result<()> {
    let path = enroll::default_path()
        .filter(|p| p.exists())
        .context("no wake word yet: run `cclinux wakeword setup`")?;
    let mut detector = WakeDetector::load(&path, cfg.voice.wake_threshold)?;
    let hub = mic(cfg)?;
    let mut rx = hub.subscribe();
    println!(
        "Listening for {seconds} s (threshold {:.2}). Say your wake word, and also talk normally\n\
         to check it does not trigger by itself. Ctrl+C to stop.",
        cfg.voice.wake_threshold
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(seconds);
    let verifier = cfg.voice.wake_verify.then(|| {
        cc_audio::stt::WhisperCli::new(
            cfg.voice.whisper_bin.clone(),
            cc_core::config::expand_home(&cfg.voice.whisper_model),
        )
    });
    let phrase = detector.phrase().to_string();
    let window_len = cc_audio::wake::RATE as usize * 16 / 10;
    let mut window: std::collections::VecDeque<i16> = Default::default();
    let (mut hits, mut ignored) = (0, 0);
    while let Ok(Some(chunk)) = tokio::time::timeout_at(deadline, rx.recv()).await {
        window.extend(chunk.iter().copied());
        while window.len() > window_len {
            window.pop_front();
        }
        let Some(score) = detector.push(&chunk) else {
            continue;
        };
        let Some(v) = verifier
            .as_ref()
            .filter(|_| !cc_assistant::voice::gate::confident(score, cfg.voice.wake_threshold))
        else {
            hits += 1;
            println!("  ✓ heard it (score {score:.2})");
            continue;
        };
        let clip = AudioClip {
            samples: window.iter().copied().collect(),
            sample_rate: cc_audio::wake::RATE,
        };
        use cc_core::traits::SpeechToText;
        match v.transcribe(&clip).await {
            Ok(t) if cc_assistant::voice::gate::heard_phrase(&t, &phrase) => {
                hits += 1;
                println!("  ✓ heard it (score {score:.2}, whisper: {:?})", t.trim());
            }
            Ok(t) => {
                ignored += 1;
                println!(
                    "  · ignored a look-alike (score {score:.2}, whisper: {:?})",
                    t.trim()
                );
            }
            Err(e) => println!("  ? whisper check failed: {e}"),
        }
        detector.reset();
        window.clear();
    }
    if ignored > 0 {
        println!("{ignored} look-alike(s) ignored by the whisper check.");
    }
    println!("{hits} detection(s).");
    Ok(())
}
