//! Windows' default ducking: when a communications stream opens on the default
//! communication device, the system turns every other sound down (by 80% unless
//! the user changed it). The always-open Communications microphone would do
//! that for as long as the assistant runs, so the backend opts its session out:
//! `IAudioClient::GetService(IAudioSessionControl)`, cast to
//! `IAudioSessionControl2`, then `SetDuckingPreference(TRUE)` before the stream
//! starts (learn.microsoft.com: IAudioSessionControl2::SetDuckingPreference,
//! "Disabling the Default Ducking Experience"; Windows 7 and later).
//!
//! The decision and what its answers mean are pure and tested on every
//! platform; the COM calls are in `sys.rs`. A failure never stops the
//! microphone: it is logged once, at info. Unverified on real hardware.

/// The outcome of opting the capture session out of ducking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ducking {
    /// Opted out: other sounds keep their volume while the assistant listens.
    OptedOut,
    /// Not asked: the stream is not a communications stream, so it ducks nothing.
    NotNeeded,
    /// Asking failed (HRESULT); Windows may turn other sounds down.
    Failed(i32),
}

impl Ducking {
    /// `communications` is whether the stream is in the Communications category
    /// (or on the communications role's endpoint); `opt_out` gets the session
    /// control and calls `SetDuckingPreference(TRUE)`, and is only called when
    /// the stream could duck.
    pub(crate) fn decide(
        communications: bool,
        opt_out: impl FnOnce() -> std::result::Result<(), i32>,
    ) -> Self {
        if !communications {
            return Self::NotNeeded;
        }
        match opt_out() {
            Ok(()) => Self::OptedOut,
            Err(hr) => Self::Failed(hr),
        }
    }

    /// One line for the log and for `doctor`; HRESULTs as `0x` and eight
    /// upper-case hex digits.
    pub(crate) fn describe(self) -> String {
        match self {
            Self::OptedOut => {
                "microphone: other sounds keep their volume while listening (ducking off)".into()
            }
            Self::NotNeeded => "microphone: not a communications stream; nothing is ducked".into(),
            Self::Failed(hr) => format!(
                "microphone: could not keep other sounds at their volume (0x{:08X}); \
                 Windows may turn them down while listening",
                hr as u32
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_communications_stream_opts_out() {
        let mut asked = false;
        let d = Ducking::decide(true, || {
            asked = true;
            Ok(())
        });
        assert!(asked);
        assert_eq!(d, Ducking::OptedOut);
        assert_eq!(
            d.describe(),
            "microphone: other sounds keep their volume while listening (ducking off)"
        );
    }

    #[test]
    fn another_stream_is_not_asked() {
        let d = Ducking::decide(false, || panic!("not a communications stream"));
        assert_eq!(d, Ducking::NotNeeded);
    }

    #[test]
    fn a_failure_is_described_and_never_fatal() {
        // AUDCLNT_E_DEVICE_INVALIDATED.
        let hr = 0x8889_0004_u32 as i32;
        let d = Ducking::decide(true, || Err(hr));
        assert_eq!(d, Ducking::Failed(hr));
        assert_eq!(
            d.describe(),
            "microphone: could not keep other sounds at their volume (0x88890004); \
             Windows may turn them down while listening"
        );
    }
}
