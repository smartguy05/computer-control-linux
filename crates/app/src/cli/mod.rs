//! Command-line interface.

mod keys;
pub mod report;
mod stores;
pub mod timings;

use crate::{daemon, doctor, ipc, secrets};
use anyhow::{Context, bail};
use cc_core::config::{self, ProviderKind};
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "cclinux",
    version,
    about = "Voice + vision assistant that can drive your Ubuntu desktop"
)]
pub struct Args {
    /// Use the offline demo model (no API key needed).
    #[arg(long, global = true)]
    pub demo: bool,
    /// Verbose logs (or set CCLINUX_LOG=debug).
    #[arg(short, long, global = true)]
    pub verbose: bool,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Start the assistant (panel + tray + hotkey). This is the default.
    Run {
        /// Start with the panel hidden (for autostart).
        #[arg(long)]
        hidden: bool,
    },
    /// Ask once in the terminal, without the panel.
    Ask {
        /// The request.
        text: Vec<String>,
        /// Attach a screenshot.
        #[arg(long)]
        screen: bool,
        /// Allow input actions (each one is confirmed in the terminal).
        #[arg(long)]
        act: bool,
        /// Run as a background task on the back desk (a hidden desktop).
        #[arg(long)]
        background: bool,
    },
    /// Speak text aloud with the configured reply voice (to try voices).
    Say {
        text: Vec<String>,
        /// Override the engine: openai or piper.
        #[arg(long)]
        engine: Option<String>,
        /// Override the OpenAI voice (e.g. marin, cedar, coral).
        #[arg(long)]
        voice: Option<String>,
        /// Play the "listening" and "didn't catch that" cues instead (at `cue_volume`).
        #[arg(long)]
        cue: bool,
    },
    /// Show/hide the panel of the running assistant (bind this to a GNOME shortcut).
    Toggle,
    /// Quit the running assistant.
    Quit,
    /// Open the settings window (the running assistant's, or one of its own).
    Settings,
    /// Start talking to the running assistant.
    Talk,
    /// Stop everything the running assistant is doing.
    Stop,
    /// Check portals, audio, models and keys.
    Doctor {
        /// Also take a test screenshot.
        #[arg(long)]
        screenshot: bool,
        /// Also connect remote input (shows GNOME's consent dialog once).
        #[arg(long)]
        input: bool,
        /// Also start the hidden desktop background tasks use, once.
        #[arg(long)]
        background: bool,
        /// Also time speech to text, the model, the reply voice and a
        /// screenshot (no microphone, nothing played; uses the network).
        #[arg(long)]
        timings: bool,
    },
    /// Sum up the timing lines of a log (median, worst, count per part):
    /// `journalctl --user -u cclinux | cclinux timings`. Reads only timing lines.
    Timings {
        /// A log file (standard input without one).
        file: Option<std::path::PathBuf>,
    },
    /// Set up or try the hands-free wake word (recorded and detected locally).
    Wakeword {
        #[command(subcommand)]
        action: WakeAction,
    },
    /// Try the back desk, the hidden desktop background tasks run on.
    Back {
        #[command(subcommand)]
        action: BackAction,
    },
    /// See or change what is remembered about you.
    Memory {
        #[command(subcommand)]
        action: MemoryAction,
    },
    /// See or cancel reminders and scheduled tasks.
    Schedule {
        #[command(subcommand)]
        action: ScheduleAction,
    },
    /// Send a problem report to the helper's GitHub repository, or print it
    /// with --dry-run (to check the [report] setup; no voice).
    Report {
        /// What happened, in a few words.
        what: Vec<String>,
        /// Print the report and send nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Manage API keys (and the `github` token) in the GNOME keyring.
    Key {
        #[command(subcommand)]
        action: KeyAction,
    },
    /// Show or create the config file (CCLINUX_CONFIG names another one).
    Config {
        /// Write a config file with all defaults if none exists.
        #[arg(long)]
        init: bool,
        /// Print the settings in effect (with a profile's defaults filled in).
        #[arg(long)]
        show: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum WakeAction {
    /// Record your wake phrase a few times.
    Setup {
        /// The phrase to say (2–4 syllables work best).
        #[arg(long, default_value = "hey computer")]
        phrase: String,
    },
    /// Listen and report detections, to tune voice.wake_threshold.
    Test {
        #[arg(long, default_value_t = 30)]
        seconds: u64,
    },
}

#[derive(Subcommand, Debug)]
pub enum BackAction {
    /// Start it, optionally open a page in its browser, save a screenshot, stop it.
    Shot {
        /// JPEG file to write.
        out: std::path::PathBuf,
        /// Page to open first.
        #[arg(long)]
        url: Option<String>,
        /// App to launch there first (by name, like open_app).
        #[arg(long)]
        app: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum MemoryAction {
    /// Show memories with their ids, and what you use most.
    List,
    /// Forget memories by id.
    Forget {
        #[arg(required = true)]
        ids: Vec<u32>,
    },
    /// Print the path of the memory file, to edit it by hand.
    Path,
    /// Forget everything, including what you use most.
    Clear {
        /// Needed, since this cannot be undone.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ScheduleAction {
    /// Show what is scheduled, with ids.
    List,
    /// Cancel one by id.
    Cancel { id: u32 },
}

#[derive(Subcommand, Debug)]
pub enum KeyAction {
    /// Store a key (read from stdin, never from the command line): a
    /// provider, or `github` for problem reports.
    Set { provider: String },
    /// Remove a stored key.
    Clear { provider: String },
    /// Show which keys are available.
    Status,
}

pub fn dispatch(args: Args) -> anyhow::Result<()> {
    // Before the config is read: the window is how a bad line gets fixed.
    if matches!(args.command, Some(Command::Settings)) {
        return crate::settings::open();
    }
    let mut cfg = config::load().context("reading config")?;
    if args.demo {
        cfg.model.provider = ProviderKind::Demo;
    }
    match args.command.unwrap_or(Command::Run { hidden: false }) {
        Command::Run { hidden } => {
            // Clicking the launcher while it runs shows it instead of failing unseen.
            let rt = runtime()?;
            let lock_path = crate::instance::lock_path(&crate::ipc::socket_path());
            let Some(lock) = crate::instance::lock(&lock_path)? else {
                // Another copy runs (it may still be starting: give its socket a moment).
                if let Some(command) = crate::ipc::second_start(hidden) {
                    rt.block_on(async {
                        for _ in 0..20 {
                            if crate::ipc::running().await {
                                return crate::ipc::send(command).await;
                            }
                            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                        }
                        anyhow::bail!("cclinux is starting or stopping; try again in a moment")
                    })?;
                }
                println!("cclinux is already running");
                return Ok(());
            };
            drop(rt);
            match daemon::run(cfg, !hidden, lock)? {
                daemon::Exit::Quit => Ok(()),
                // New settings: start again in place (the lock and socket are gone).
                daemon::Exit::Restart => Err(crate::settings::restart()),
            }
        }
        Command::Ask {
            text,
            screen,
            act,
            background,
        } => {
            let text = text.join(" ");
            if text.trim().is_empty() {
                bail!("say what to do, e.g. cclinux ask \"what is 17% of 230?\"");
            }
            cfg.control.screen_context |= screen || act || background;
            cfg.control.allow_actions |= act || background;
            if background {
                return runtime()?.block_on(crate::back::ask(cfg, &text));
            }
            runtime()?.block_on(async {
                let parts = cc_assistant::Parts::new(&cfg, crate::host::build(&cfg)?)?;
                cc_assistant::ask_once(cfg, parts, &text).await?;
                anyhow::Ok(())
            })
        }
        Command::Say {
            text,
            engine,
            voice,
            cue,
        } => {
            match engine.as_deref() {
                Some("openai") => cfg.voice.tts = config::TtsEngine::OpenAi,
                Some("piper") => cfg.voice.tts = config::TtsEngine::Piper,
                Some(other) => bail!("unknown engine `{other}` (openai, piper)"),
                None => {}
            }
            if let Some(v) = voice {
                cfg.voice.tts_voice = v;
            }
            cfg.voice.speak_replies = true;
            if cfg.voice.mode == cc_core::config::VoiceMode::Off {
                cfg.voice.mode = cc_core::config::VoiceMode::Pipeline;
            }
            let text = text.join(" ");
            runtime()?.block_on(async move {
                let (ui, _rx) = async_channel::unbounded();
                let voice = cc_assistant::voice::Voice::new(
                    &cfg,
                    ui,
                    std::sync::Arc::new(secrets::KeyStore),
                );
                if cue {
                    voice.preview_cues().await;
                } else {
                    voice.speak(&text).await;
                }
                Ok(())
            })
        }
        Command::Toggle => runtime()?.block_on(ipc::send("toggle")),
        Command::Quit => runtime()?.block_on(ipc::send("quit")),
        Command::Settings => unreachable!("handled before the config is read"),
        Command::Talk => runtime()?.block_on(ipc::send("talk")),
        Command::Stop => runtime()?.block_on(ipc::send("stop")),
        Command::Doctor {
            screenshot,
            input,
            background,
            timings,
        } => runtime()?.block_on(async {
            doctor::run(&cfg, screenshot, input, background).await?;
            if timings {
                doctor::timings::run(&cfg).await?;
            }
            Ok(())
        }),
        Command::Timings { file } => timings::run(file.as_deref()),
        Command::Wakeword { action } => runtime()?.block_on(async {
            match action {
                WakeAction::Setup { phrase } => crate::wakeword::setup(&cfg, &phrase).await,
                WakeAction::Test { seconds } => crate::wakeword::test(&cfg, seconds).await,
            }
        }),
        Command::Back { action } => match action {
            BackAction::Shot { out, url, app } => runtime()?.block_on(crate::back::shot(
                &cfg,
                &out,
                url.as_deref(),
                app.as_deref(),
            )),
        },
        Command::Memory { action } => stores::memory(&cfg, action),
        Command::Schedule { action } => stores::schedule(action),
        Command::Key { action } => keys::run(action),
        Command::Report { what, dry_run } => report::run(&cfg, &what.join(" "), dry_run),
        Command::Config { init, show } => {
            let path = config::config_path()?;
            if !show {
                for w in &cfg.warnings {
                    eprintln!("warning: {w}");
                }
            }
            if show {
                print!("{}", config::describe(&cfg));
            } else if init && !path.exists() {
                config::save_to(&path, &cfg)?;
                println!("wrote {}", path.display());
            } else {
                println!("{}", path.display());
                if let Some(profile) = cfg.profile {
                    println!(
                        "The {} profile is on: `cclinux config --show` prints the settings in effect.",
                        profile.name()
                    );
                }
            }
            Ok(())
        }
    }
}

fn runtime() -> anyhow::Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?)
}
