//! Config keys the window does not show, each with the reason.

/// A key left out of the window on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotShown {
    /// Dotted (`"control.confirm_each_step"`), or `"profile"`.
    pub key: &'static str,
    /// Why it is not in the window (for developers).
    pub reason: &'static str,
}

/// The keys the window leaves out. (Not written yet: the settings phase fills it.)
pub const NOT_SHOWN: &[NotShown] = &[];
