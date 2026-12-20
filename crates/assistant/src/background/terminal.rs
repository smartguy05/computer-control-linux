//! `<app> ask --background`: one background task in the terminal, on the back
//! desk the binary passed in. Risky steps are asked on the terminal; the
//! hand-off is printed and its report written.

use crate::Parts;
use cc_core::config::Config;

/// Run `text` as one background task on `parts.back`. An error, before any
/// model call, when there is no back desk.
pub async fn ask(cfg: Config, parts: Parts, text: &str) -> cc_core::Result<()> {
    let _ = (cfg, parts, text);
    todo!("move back::ask here")
}
