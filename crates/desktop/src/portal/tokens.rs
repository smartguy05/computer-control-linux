//! Persisted portal restore tokens (so the consent dialog appears only once).

use std::path::PathBuf;

/// Where a named token is stored.
pub fn token_path(name: &str) -> Option<PathBuf> {
    cc_core::config::data_dir()
        .ok()
        .map(|d| d.join(format!("{name}.token")))
}

pub fn load(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(token_path(name)?).ok()?;
    let t = text.trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub fn save(name: &str, token: &str) {
    let Some(path) = token_path(name) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&path, token) {
        tracing::warn!("could not save portal token {}: {e}", path.display());
    }
}

/// Forget a token (e.g. after the user revoked access).
pub fn clear(name: &str) {
    if let Some(path) = token_path(name) {
        let _ = std::fs::remove_file(path);
    }
}
