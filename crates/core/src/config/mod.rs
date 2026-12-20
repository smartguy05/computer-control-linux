//! User configuration (`~/.config/cclinux/config.toml`). API keys are NOT stored here;
//! they live in the Secret Service keyring (see `cclinux key set <provider>`).

mod image;
mod load;
mod model;
mod privacy;
mod tuning;

pub use crate::home::{collapse_home, expand_home};
pub use image::{ImageConfig, ImageProvider};
pub use load::{config_dir, config_path, data_dir, default_data_file, load, load_from, save_to};
pub use model::*;
pub use privacy::PrivacyConfig;
pub use tuning::{Effort, Tuning};
