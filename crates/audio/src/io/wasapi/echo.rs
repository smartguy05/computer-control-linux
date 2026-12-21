//! What the OS echo canceller's answers mean. At start the backend asks the capture
//! client for `IAcousticEchoCancellationControl` and, if it is there, points it at
//! the default speaker with `SetEchoCancellationRenderEndpoint`. Many endpoints do
//! not offer it (E_NOINTERFACE in the dev VM): that is normal, logged at info, and
//! never an error. The microphone still opens; only [`EchoCancel::is_active`] is false.

/// `E_NOINTERFACE`, the answer of an endpoint with no OS echo canceller.
pub(crate) const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;

/// The outcome of asking for the OS echo canceller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EchoCancel {
    /// The canceller uses the default speaker as its reference.
    Active,
    /// This endpoint does not offer one (E_NOINTERFACE).
    NotOffered,
    /// It is offered but asking for it or setting the reference failed (HRESULT).
    Failed(i32),
}

impl EchoCancel {
    /// `service` is the HRESULT of `GetService(IAcousticEchoCancellationControl)`;
    /// `set_reference` calls `SetEchoCancellationRenderEndpoint` and is only called
    /// when the control was returned.
    pub(crate) fn probe(
        service: std::result::Result<(), i32>,
        set_reference: impl FnOnce() -> std::result::Result<(), i32>,
    ) -> Self {
        match service.and_then(|()| set_reference()) {
            Ok(()) => Self::Active,
            Err(E_NOINTERFACE) => Self::NotOffered,
            Err(hr) => Self::Failed(hr),
        }
    }

    pub(crate) fn is_active(self) -> bool {
        self == Self::Active
    }

    /// One line for the log (info level in every case) and for `doctor`. HRESULTs
    /// are written as `0x` and eight upper-case hex digits.
    pub(crate) fn describe(self) -> String {
        const FALLBACK: &str = "talking over the assistant uses the keyword-only fallback";
        match self {
            Self::Active => {
                "microphone: OS echo cancellation on (reference: the default speaker)".into()
            }
            Self::NotOffered => format!(
                "microphone: OS echo cancellation not offered by this endpoint (0x{:08X}); {FALLBACK}",
                E_NOINTERFACE as u32
            ),
            Self::Failed(hr) => format!(
                "microphone: OS echo cancellation could not be set up (0x{:08X}); {FALLBACK}",
                hr as u32
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const E_ACCESSDENIED: i32 = 0x8007_0005_u32 as i32;

    #[test]
    fn active_when_offered_and_the_reference_is_set() {
        let called = Cell::new(false);
        let e = EchoCancel::probe(Ok(()), || {
            called.set(true);
            Ok(())
        });
        assert!(called.get());
        assert_eq!(e, EchoCancel::Active);
        assert!(e.is_active());
    }

    #[test]
    fn not_offered_is_not_an_error_and_skips_the_reference() {
        let e = EchoCancel::probe(Err(E_NOINTERFACE), || panic!("must not be called"));
        assert_eq!(e, EchoCancel::NotOffered);
        assert!(!e.is_active());
    }

    #[test]
    fn other_failures_keep_their_hresult() {
        let e = EchoCancel::probe(Err(E_ACCESSDENIED), || panic!("must not be called"));
        assert_eq!(e, EchoCancel::Failed(E_ACCESSDENIED));
        assert!(!e.is_active());
        let e = EchoCancel::probe(Ok(()), || Err(E_ACCESSDENIED));
        assert_eq!(e, EchoCancel::Failed(E_ACCESSDENIED));
        assert!(!e.is_active());
    }

    #[test]
    fn descriptions_say_what_happened() {
        let on = EchoCancel::Active.describe();
        assert!(on.contains("echo cancellation on"), "{on}");
        let none = EchoCancel::NotOffered.describe();
        assert!(none.contains("not offered"), "{none}");
        assert!(none.contains("0x80004002"), "{none}");
        assert!(none.contains("keyword"), "{none}");
        let failed = EchoCancel::Failed(E_ACCESSDENIED).describe();
        assert!(failed.contains("0x80070005"), "{failed}");
        assert!(failed.contains("keyword"), "{failed}");
    }
}
