//! Choose an audio device by (part of) its name, so the mic can be a webcam or USB
//! mic while a Bluetooth headset is used for output only (keeps it in A2DP).

use cc_core::{CoreError, Result};
use cpal::traits::{DeviceTrait, HostTrait};

/// Index of the first name containing `wanted` (case-insensitive). Empty `wanted`
/// means "no preference" and returns `None`.
pub fn pick(names: &[String], wanted: &str) -> Option<usize> {
    let wanted = wanted.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    names
        .iter()
        .position(|n| n.to_lowercase().contains(&wanted))
}

/// The rule every microphone and speaker backend uses (cpal here, WASAPI on
/// Windows): `Ok(None)` for "use the default device" (empty `wanted`), `Ok(Some(i))`
/// for the first name containing `wanted`, and an error naming the devices there
/// are when nothing matches.
pub fn choose(names: &[String], wanted: &str) -> Result<Option<usize>> {
    if wanted.trim().is_empty() {
        return Ok(None);
    }
    match pick(names, wanted) {
        Some(i) => Ok(Some(i)),
        None => Err(CoreError::Audio(format!(
            "no audio device matching \"{}\" (have: {})",
            wanted.trim(),
            names.join(", ")
        ))),
    }
}

fn name(d: &cpal::Device) -> String {
    d.description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "(unnamed)".into())
}

/// Names of the input (`true`) or output devices.
pub fn list(input: bool) -> Vec<String> {
    let host = cpal::default_host();
    let devices = if input {
        host.input_devices()
    } else {
        host.output_devices()
    };
    let mut names: Vec<String> = devices
        .map(|it| it.map(|d| name(&d)).collect())
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| seen.insert(n.clone()));
    names
}

/// The device matching `wanted`, or the default one when `wanted` is empty.
pub fn find(input: bool, wanted: &str) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if !wanted.trim().is_empty() {
        let devices: Vec<cpal::Device> = if input {
            host.input_devices()
        } else {
            host.output_devices()
        }
        .map(|it| it.collect())
        .unwrap_or_default();
        let names: Vec<String> = devices.iter().map(name).collect();
        if let Some(i) = choose(&names, wanted)? {
            return Ok(devices[i].clone());
        }
    }
    let d = if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    };
    d.ok_or_else(|| {
        CoreError::Audio(if input {
            "no microphone found".into()
        } else {
            "no speaker found".into()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{choose, pick};

    fn names() -> Vec<String> {
        [
            "default",
            "pipewire",
            "HD Pro Webcam C920",
            "Anthony's Bose",
        ]
        .map(String::from)
        .to_vec()
    }

    #[test]
    fn empty_means_default() {
        assert_eq!(pick(&names(), ""), None);
        assert_eq!(pick(&names(), "  "), None);
    }

    #[test]
    fn matches_substring_case_insensitively() {
        assert_eq!(pick(&names(), "c920"), Some(2));
        assert_eq!(pick(&names(), "bose"), Some(3));
    }

    #[test]
    fn no_match() {
        assert_eq!(pick(&names(), "yeti"), None);
    }

    #[test]
    fn choose_empty_means_default() {
        assert_eq!(choose(&names(), "").unwrap(), None);
        assert_eq!(choose(&names(), " ").unwrap(), None);
        assert_eq!(choose(&[], "").unwrap(), None);
    }

    #[test]
    fn choose_matches_like_pick() {
        assert_eq!(choose(&names(), "C920").unwrap(), Some(2));
        assert_eq!(choose(&names(), "  bose ").unwrap(), Some(3));
    }

    #[test]
    fn choose_names_the_devices_when_nothing_matches() {
        let err = choose(&names(), "yeti").unwrap_err().to_string();
        assert!(err.contains("no audio device matching \"yeti\""), "{err}");
        assert!(err.contains("HD Pro Webcam C920, Anthony's Bose"), "{err}");
    }
}
