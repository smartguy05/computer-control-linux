//! `cclinux settings` and the settings window's platform half: the config
//! file, the keyring, cc-audio's device lists, and restarting in place after
//! a save.

use crate::secrets::KeyStore;
use cc_assistant::settings::{Activity, SecretKeys};
use cc_core::privacy::Policy;
use cc_core::settings::DeviceKind;
use cc_ui::UiCommand;
use cc_ui::settings::{Devices, SettingsHost};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

/// The microphones and speakers cc-audio finds.
pub fn devices() -> Devices {
    Arc::new(|kind| cc_audio::io::device::list(kind == DeviceKind::Microphone))
}

/// What the window needs: `privacy` and `commands` are the running
/// assistant's (`None` for the window alone).
pub fn host(
    privacy: Option<Arc<Policy>>,
    commands: Option<UnboundedSender<UiCommand>>,
    activity: Arc<Mutex<Activity>>,
) -> anyhow::Result<SettingsHost> {
    Ok(SettingsHost {
        path: cc_core::config::config_path()?,
        keys: Arc::new(SecretKeys(Arc::new(KeyStore))),
        privacy,
        devices: devices(),
        commands,
        activity,
    })
}

/// `cclinux settings`: the running assistant opens its window; with none
/// running, the window opens alone (one at a time).
pub fn open() -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    if rt.block_on(crate::ipc::running()) {
        return rt.block_on(crate::ipc::send("settings"));
    }
    drop(rt);
    let lock_path = crate::ipc::socket_path().with_file_name("cclinux-settings.lock");
    let Some(_lock) = crate::instance::lock(&lock_path)? else {
        println!("The settings window is already open.");
        return Ok(());
    };
    cc_ui::settings::standalone(host(None, None, Arc::default())?);
    Ok(())
}

/// The program to start again: this one, even when an upgrade replaced its
/// file meanwhile (Linux then names it `… (deleted)`).
pub fn program(exe: &Path) -> PathBuf {
    let text = exe.to_string_lossy();
    match text.strip_suffix(" (deleted)") {
        Some(path) => PathBuf::from(path),
        None => exe.to_path_buf(),
    }
}

/// Start again in place, with the same arguments, after the quit path ran
/// (new settings): returns only when that fails.
pub fn restart() -> anyhow::Error {
    use std::os::unix::process::CommandExt;
    let exe = match std::env::current_exe() {
        Ok(exe) => program(&exe),
        Err(e) => return anyhow::anyhow!("cannot find this program to restart it: {e}"),
    };
    tracing::info!("restarting for new settings");
    let err = std::process::Command::new(&exe)
        .args(std::env::args_os().skip(1))
        .exec();
    anyhow::anyhow!("could not restart {}: {err}", exe.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replaced_program_is_started_from_its_new_file() {
        assert_eq!(
            program(Path::new("/usr/bin/cclinux (deleted)")),
            Path::new("/usr/bin/cclinux")
        );
        assert_eq!(
            program(Path::new("/usr/bin/cclinux")),
            Path::new("/usr/bin/cclinux")
        );
    }
}
