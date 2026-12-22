//! Config keys the window does not show, each with the reason.

/// A key left out of the window on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotShown {
    /// Dotted (`"control.confirm_each_step"`), or `"profile"`.
    pub key: &'static str,
    /// Why it is not in the window (for developers).
    pub reason: &'static str,
}

/// The keys the window leaves out.
pub const NOT_SHOWN: &[NotShown] = &[
    NotShown {
        key: "profile",
        reason: "the eyes-free profile has its own switch at the top of the window (Form::profile)",
    },
    NotShown {
        key: "control.confirm_each_step",
        reason: "the legacy switch for control.confirm, which the window shows instead; \
                 reading counts it as the file's confirm while confirm is unset",
    },
];
