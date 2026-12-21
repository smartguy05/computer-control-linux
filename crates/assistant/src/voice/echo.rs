//! Whether the operating system cancels the assistant's own voice in the
//! microphone (`MicHub::os_echo_cancel_for(output_device)`; always false on
//! Linux). Nothing changes with it yet: the session can read it, and one line
//! is logged at start-up. Barge-in keyword detection is a later phase.

/// The start-up log line for whether the OS cancels echo for `output_device`
/// (empty = the default speaker).
pub fn startup_line(os_echo_cancel: bool, output_device: &str) -> String {
    let device = output_device.trim();
    let speaker = if device.is_empty() {
        "the default speaker".to_string()
    } else {
        format!("\"{device}\"")
    };
    if os_echo_cancel {
        format!("The system's echo cancellation is on for {speaker}.")
    } else {
        format!(
            "The system has no echo cancellation for {speaker}: \
             the assistant's own voice may reach the microphone."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_clear_line_either_way() {
        let on = startup_line(true, "");
        assert!(on.contains("echo cancellation"), "{on}");
        assert!(on.contains("default speaker"), "{on}");
        let off = startup_line(false, "USB Headset");
        assert!(off.contains("no echo cancellation"), "{off}");
        assert!(off.contains("USB Headset"), "{off}");
        assert!(!off.contains('\n') && !on.contains('\n'));
    }
}
