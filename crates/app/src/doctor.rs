//! `cclinux doctor`: check everything the assistant depends on, with fixes.

use crate::secrets;
use cc_core::config::{Config, LiveProvider, ProviderKind, VoiceMode, expand_home};
use cc_core::traits::Desktop;
use cc_desktop::{WaylandDesktop, WaylandOptions};

pub(crate) mod running;
mod stt;
pub mod timings;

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
    /// Works, with something missing: shown, not counted as a problem.
    fn note(&self, what: &str, fix: &str) {
        println!("  ! {what}\n      fix: {fix}");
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

pub async fn run(
    cfg: &Config,
    screenshot: bool,
    input: bool,
    background: bool,
) -> anyhow::Result<()> {
    let mut r = Report { problems: 0 };
    if !cfg.warnings.is_empty() {
        println!("Config");
        for w in &cfg.warnings {
            r.warn(
                w,
                &format!("edit {}", cc_core::config::config_path()?.display()),
            );
        }
    }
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

    println!("Running assistant");
    let wanted = running::Wanted {
        overlay: cc_desktop::shell::overlay::Overlay::installed(),
        tray: cfg.ui.tray,
    };
    let reply = crate::ipc::status().await;
    stt::report(&mut r, running::lines(reply.as_deref(), wanted));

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

    if cfg.memory.enabled {
        println!("Memory");
        let dir = cc_embed::default_dir()?;
        match cc_embed::LocalEmbedder::load(&dir) {
            Ok(_) => r.ok("search by meaning", cc_embed::MODEL),
            Err(_) => r.warn(
                "no search model: memories are found by exact words only",
                "run scripts/download-models.sh",
            ),
        }
        match cc_assistant::memory::open(cfg)?.take_problem() {
            Some(p) => r.warn(&p, "correct the file by hand (`cclinux memory path`)"),
            None => r.ok(
                "learning from what you say",
                if cfg.memory.learn { "on" } else { "off" },
            ),
        }
    }

    println!("Voice ({:?})", cfg.voice.mode);
    match cfg.voice.mode {
        VoiceMode::Off => {}
        VoiceMode::Pipeline => {
            let model = expand_home(&cfg.voice.whisper_model);
            let found = stt::Found {
                bin: &cfg.voice.whisper_bin,
                bin_ok: on_path(&cfg.voice.whisper_bin),
                model: model.display().to_string(),
                model_ok: model.exists(),
                key: secrets::get(ProviderKind::OpenAi).is_some(),
            };
            stt::report(&mut r, stt::lines(cfg.voice.stt, &found));
            let piper =
                on_path(&cfg.voice.piper_bin) && expand_home(&cfg.voice.piper_voice).exists();
            let espeak = on_path("espeak-ng");
            r.check(piper || espeak, "text to speech", if piper { "piper" } else { "espeak-ng" }, "pipx install piper-tts && scripts/download-models.sh (or sudo apt install espeak-ng)");
            if cfg.voice.tts == cc_core::config::TtsEngine::OpenAi {
                r.check(
                    secrets::get(ProviderKind::OpenAi).is_some(),
                    "natural voice",
                    "openai realtime (piper as fallback)",
                    "voice.tts = \"openai\" needs `cclinux key set openai`",
                );
            }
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
        let mic = &cfg.voice.input_device;
        let which = if mic.is_empty() {
            "default input"
        } else {
            mic.as_str()
        };
        match cc_audio::Microphone::start_on(mic, 16_000) {
            Ok(_) => r.ok("microphone", &format!("{which} opened")),
            Err(e) => r.warn(
                &format!("microphone: {e}"),
                "check Settings › Sound › Input, or set voice.input_device",
            ),
        }
        if cfg.voice.wake {
            let enrolled = cc_audio::wake::enroll::default_path().is_some_and(|p| p.exists());
            r.check(
                enrolled,
                "wake word",
                "set up (hands-free)",
                "run `cclinux wakeword setup`",
            );
        }
        println!(
            "    inputs:  {}",
            cc_audio::io::device::list(true).join(" · ")
        );
        println!(
            "    outputs: {}",
            cc_audio::io::device::list(false).join(" · ")
        );
    }

    println!("Desktop control");
    r.check(
        cfg.control.screen_context,
        "screen context enabled",
        "",
        "set control.screen_context = true to let the model see the screen",
    );
    println!(
        "    actions {} · confirm {}",
        if cfg.control.allow_actions {
            "on"
        } else {
            "off"
        },
        match cfg.control.confirm_policy() {
            cc_core::config::ConfirmPolicy::Every => "every step".to_string(),
            cc_core::config::ConfirmPolicy::Risky =>
                format!("risky steps only ({} s review)", cfg.control.review_seconds),
            cc_core::config::ConfirmPolicy::Never => "NEVER".to_string(),
        }
    );
    let privacy = cc_assistant::privacy::open(cfg);
    hidden_apps(&mut r, &privacy).await;
    let desktop = WaylandDesktop::new(WaylandOptions::default(), Some(privacy));
    if screenshot {
        // Like the running assistant: start the screen stream first, then capture.
        if desktop.warm_up().await.is_ok() {
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        }
        match desktop.screenshot().await {
            Ok(s) => {
                let path = std::env::temp_dir().join("cclinux-doctor.jpg");
                let saved = std::fs::write(&path, &s.jpeg).is_ok();
                r.ok("screenshot", &format!("{}×{} JPEG, {} KB{}", s.width, s.height, s.jpeg.len() / 1024,
                    if saved { format!(", saved to {}", path.display()) } else { String::new() }));
                let monitors = cc_core::traits::Desktop::monitors(&desktop).await;
                if monitors.len() > 1 {
                    let list: Vec<String> = monitors.iter().map(cc_core::traits::MonitorInfo::describe).collect();
                    r.ok("monitors the assistant can look at", &list.join("; "));
                }
            }
            Err(e) => r.warn(&format!("screenshot: {e}"), "allow screenshots for cclinux in Settings › Apps, or update xdg-desktop-portal-gnome"),
        }
    } else {
        println!("    (run with --screenshot to test capture)");
    }
    if input {
        match desktop.connect_input().await {
            Ok(areas) => {
                let list: Vec<String> = areas.iter().map(|a| format!("{}×{} at {},{}", a.width, a.height, a.x, a.y)).collect();
                let label = if areas.len() == 1 { "monitor" } else { "monitors" };
                r.ok("remote input portal", &format!("{} {label}: {}", areas.len(), list.join("; ")));
                // A harmless real event: move the pointer to the middle of the screen.
                match desktop.move_pointer(cc_core::action::Point { x: 0.5, y: 0.5 }).await {
                    Ok(()) => r.ok("pointer control", "moved the pointer to the middle of the screen"),
                    Err(e) => r.warn(&format!("pointer control: {e}"), "the session was refused input; run again, or delete ~/.local/share/cclinux/remote-desktop.token and allow the dialog"),
                }
            }
            Err(e) => r.warn(&format!("remote input: {e}"), "accept the \"Remote Desktop\" dialog (pick every monitor it should control); to reset, delete ~/.local/share/cclinux/remote-desktop.token"),
        }
    } else {
        println!("    (run with --input to test input; GNOME asks for permission once)");
    }
    check_background(cfg, &mut r, background).await;
    println!();
    if r.problems == 0 {
        println!("All good.")
    } else {
        println!("{} thing(s) to fix.", r.problems)
    }
    Ok(())
}

/// Background tasks: whether they can run, and (`--background`) a real start.
/// Hidden apps need the overlay extension to know where their windows are.
async fn hidden_apps(r: &mut Report, privacy: &cc_core::privacy::Policy) {
    let apps = privacy.sensitive();
    if apps.is_empty() {
        println!("    hidden apps: none (mark some under [privacy] or from the pill's shield)");
        return;
    }
    let version = match cc_desktop::shell::overlay::Overlay::connect().await {
        Some(o) => o.version,
        None => 0,
    };
    if version >= cc_desktop::shell::overlay::PRIVACY_VERSION {
        r.ok(
            "hidden apps",
            &format!("{} (blurred, no input)", apps.join(", ")),
        );
    } else {
        r.warn(
            &format!(
                "hidden apps ({}) cannot be hidden: the overlay extension is {}",
                apps.join(", "),
                if version == 0 { "not running".to_string() } else { format!("version {version}, needs 5") }
            ),
            "run scripts/install-extension.sh and log out and in; until then no screenshot is taken",
        );
    }
}

async fn check_background(cfg: &Config, r: &mut Report, try_it: bool) {
    println!("Background tasks (back desk)");
    if !cfg.background.enabled {
        println!("    off (background.enabled = false)");
        return;
    }
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let ready = cc_assistant::back_desk_wanted(cfg, wayland, true);
    r.check(
        ready,
        "background tasks available",
        &format!(
            "say \"in the background, …\"; {}×{}, stops after {} min idle",
            cfg.background.width, cfg.background.height, cfg.background.idle_minutes
        ),
        "they need a Wayland session and control.screen_context + control.allow_actions",
    );
    r.check(
        cc_desktop::backdesk::shell_installed(),
        "gnome-shell and dbus-run-session",
        "",
        "install gnome-shell and dbus (dbus-run-session)",
    );
    r.check(
        cc_desktop::backdesk::browser::binary().is_some(),
        "Chrome or Chromium for web tasks",
        "",
        "install Google Chrome or Chromium; until then nothing runs in the background unless you ask for it",
    );
    if !try_it {
        println!("    (run with --background to start the hidden desktop once)");
        return;
    }
    let path = std::env::temp_dir().join("cclinux-backdesk.jpg");
    match crate::back::shot(cfg, &path, None, None).await {
        Ok(()) => r.ok(
            "back desk",
            &format!("started and captured, saved to {}", path.display()),
        ),
        Err(e) => r.warn(
            &format!("back desk: {e:#}"),
            "see ~/.local/share/cclinux/backdesk/shell.log",
        ),
    }
}
