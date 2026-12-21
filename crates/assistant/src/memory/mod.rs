//! Learning: what is worth keeping from a finished turn.
//!
//! - [`learn`]: facts, preferences and routines, from the user's own words only
//! - [`howto`]: short notes on how a longer task was done
//! - [`turns`]: collects the turns from the agent's events

mod howto;
mod learn;
mod say;
mod turns;

pub use learn::Learner;
pub use turns::{TurnLog, Turned};

use crate::secrets::Secrets;
use cc_core::config::Config;
use cc_core::memory::{Memory, default_dir};
use cc_core::traits::{ChatModel, Embedder};
use std::sync::Arc;

/// The user's memory as `cfg` describes it.
pub fn open(cfg: &Config) -> cc_core::Result<Arc<Memory>> {
    let mut memory = Memory::open(&default_dir()?, &cfg.memory).with_embedder(|| {
        let e = cc_embed::LocalEmbedder::load(&cc_embed::default_dir()?)?;
        Ok(Arc::new(e) as Arc<dyn Embedder>)
    });
    if cfg.memory.gnome_recents {
        memory = memory.with_recents(cc_tools::files::recents::reader());
    }
    Ok(Arc::new(memory))
}

/// The model that learns: `memory.learn_model` (its key from `secrets`), or the
/// main one.
pub fn learning_model(
    cfg: &Config,
    main: &Arc<dyn ChatModel>,
    secrets: &dyn Secrets,
) -> Arc<dyn ChatModel> {
    if cfg.memory.learn_model.is_empty() {
        return main.clone();
    }
    let mut model = cfg.model.clone();
    model.model = cfg.memory.learn_model.clone();
    match cc_providers::chat_model(&model, secrets.get(model.provider)) {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!("memory.learn_model: {e}; using the main model");
            main.clone()
        }
    }
}
