//! `cclinux doctor`: check everything the assistant depends on, with fixes.

use crate::secrets;
use cc_core::config::{Config, LiveProvider, ProviderKind, VoiceMode, expand_home};
use cc_core::traits::Desktop;
use cc_desktop::{WaylandDesktop, WaylandOptions};

struct Report {
    problems: usize,
}

impl Report {
    fn ok(&self, what: &str, detail: &str) {
        println!(
            "  ✓ {what}{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        );
    }
    fn warn(&mut self, what: &str, fix: &str) {
        self.problems += 1;
        println!("  ✗ {what}\n      fix: {fix}");
    }
    fn check(&mut self, cond: bool, what: &str, detail: &str, fix: &str) {
        if cond {
            self.ok(what, detail)
        } else {
            self.warn(what, fix)
        }
    }
}

fn on_path(bin: &str) -> bool {
    if bin.contains('/') {
        return std::path::Path::new(bin).exists();
    }
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

async fn command_output(cmd: &str, args: &[&str]) -> Option<String> {
    let out = tokio::process::Command::new(cmd)
        .args(args)
        .output()
        .await
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

async fn has_bus_name(name: &str) -> bool {
    command_output("busctl", &["--user", "status", name])
        .await
        .is_some()
}

pub async fn run(cfg: &Config, screenshot: bool, input: bool) -> anyhow::Result<()> {
    let mut r = Report { problems: 0 };
    println!("Session");
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    r.check(
        session == "wayland",
        "Wayland session",
        &session,
        "log in with \"Ubuntu\" (Wayland) at the login screen",
    );
    match command_output("gnome-shell", &["--version"]).await {
        Some(v) => r.ok("GNOME Shell", &v),
        None => r.warn(
            "GNOME Shell not found",
            "this app targets GNOME; other desktops may lack the portals it needs",
        ),
    }
    r.check(
        has_bus_name("org.freedesktop.portal.Desktop").await,
        "xdg-desktop-portal",
        "",
        "sudo apt install xdg-desktop-portal xdg-desktop-portal-gnome",
    );
    r.check(
        on_path("gio"),
        "gio (app launching)",
        "",
        "sudo apt install libglib2.0-bin",
    );
    r.check(
        has_bus_name("org.kde.StatusNotifierWatcher").await,
        "tray host (AppIndicator)",
        "",
        "enable the \"Ubuntu AppIndicators\" extension: gnome-extensions enable ubuntu-appindicators@ubuntu.com",
    );

    println!("Model");
    let key_ok = cfg.model.provider == ProviderKind::Demo
        || secrets::get(cfg.model.provider).is_some()
        || !cfg.model.endpoint.is_empty();
    let what = if cfg.model.provider == ProviderKind::Demo {
        "model".to_string()
    } else {
        format!("{} key", cfg.model.provider.key_name())
    };
    r.check(
        key_ok,
        &what,
        cfg.model.model_id(),
        &format!("cclinux key set {}", cfg.model.provider.key_name()),
    );
    if cfg.model.provider == ProviderKind::Demo {
        println!(
            "    (demo mode: set [model] provider in {} for a real model)",
            cc_core::config::config_path()?.display()
        );
    }

    println!("Voice ({:?})", cfg.voice.mode);
    match cfg.voice.mode {
        VoiceMode::Off => {}
        VoiceMode::Pipeline => {
            r.check(
                on_path(&cfg.voice.whisper_bin),
                "whisper.cpp",
                &cfg.voice.whisper_bin,
                "scripts/install.sh builds whisper-cli, or set voice.whisper_bin",
            );
            let model = expand_home(&cfg.voice.whisper_model);
            r.check(
                model.exists(),
                "whisper model",
                &model.display().to_string(),
                "scripts/download-models.sh",
            );
            let piper =
                on_path(&cfg.voice.piper_bin) && expand_home(&cfg.voice.piper_voice).exists();
            let espeak = on_path("espeak-ng");
            r.check(piper || espeak, "text to speech", if piper { "piper" } else { "espeak-ng" }, "pipx install piper-tts && scripts/download-models.sh (or sudo apt install espeak-ng)");
        }
        VoiceMode::Live => {
            let p = match cfg.voice.live_provider {
                LiveProvider::OpenAi => ProviderKind::OpenAi,
                LiveProvider::Gemini => ProviderKind::Gemini,
            };
            r.check(
                secrets::get(p).is_some(),
                &format!("{} key for live voice", p.key_name()),
                "",
                &format!("cclinux key set {}", p.key_name()),
            );
        }
    }
    if cfg.voice.mode != VoiceMode::Off {
        match cc_audio::Microphone::start(16_000) {
            Ok(_) => r.ok("microphone", "default input opened"),
            Err(e) => r.warn(
                &format!("microphone: {e}"),
                "check Settings › Sound › Input",
            ),
        }
    }

    println!("Desktop control");
    r.check(
        cfg.control.screen_context,
        "screen context enabled",
        "",
        "set control.screen_context = true to let the model see the screen",
    );
    println!(
        "    actions {} · confirm each step {}",
        if cfg.control.allow_actions {
            "on"
        } else {
            "off"
        },
        if cfg.control.confirm_each_step {
            "on"
        } else {
            "OFF"
        }
    );
    let desktop = WaylandDesktop::new(WaylandOptions::default());
    if screenshot {
        match desktop.screenshot().await {
            Ok(s) => r.ok("screenshot portal", &format!("{}×{} JPEG, {} KB", s.width, s.height, s.jpeg.len() / 1024)),
            Err(e) => r.warn(&format!("screenshot: {e}"), "allow screenshots for cclinux in Settings › Apps, or update xdg-desktop-portal-gnome"),
        }
    } else {
        println!("    (run with --screenshot to test capture)");
    }
    if input {
        match desktop.connect_input().await {
            Ok(area) => r.ok("remote input portal", &format!("monitor {}×{} at {},{}", area.width, area.height, area.x, area.y)),
            Err(e) => r.warn(&format!("remote input: {e}"), "accept the \"Remote Desktop\" dialog; to reset, delete ~/.local/share/cclinux/remote-desktop.token"),
        }
    } else {
        println!("    (run with --input to test input; GNOME asks for permission once)");
    }
    println!();
    if r.problems == 0 {
        println!("All good.")
    } else {
        println!("{} thing(s) to fix.", r.problems)
    }
    Ok(())
}
