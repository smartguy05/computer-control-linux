//! User configuration (`~/.config/cclinux/config.toml`). API keys are NOT stored here;
//! they live in the Secret Service keyring (see `cclinux key set <provider>`).

mod image;
mod load;
mod model;
mod privacy;
mod profile;
mod report;
mod tuning;
mod ui;
mod voice;

pub use crate::home::{collapse_home, expand_home};
pub use image::{ImageConfig, ImageProvider};
pub use load::{
    config_dir, config_path, config_path_from, data_dir, default_data_file, load, load_from,
    save_to,
};
pub use model::*;
pub use privacy::PrivacyConfig;
/// The keys a profile sets (`config::profile_defaults(Profile::EyesFree)`).
pub use profile::defaults as profile_defaults;
pub use profile::{Profile, describe, parse};
pub use report::{DEFAULT_HELPER, ReportConfig, split_repo};
pub use tuning::{Effort, Tuning};
pub use ui::UiConfig;
pub use voice::{LiveProvider, SttEngine, TtsEngine, TurnCheck, VoiceConfig, VoiceMode};
