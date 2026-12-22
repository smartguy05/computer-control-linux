//! The config folder is the user's: the model's `open` tool never opens the
//! config file, its folder or its backups, however the path is spelled.

use cc_core::config::config_dir;
use cc_core::settings::guard::is_private_path;
use std::path::{Path, PathBuf};

#[test]
fn the_config_folder_and_everything_in_it_is_private() {
    let dir = config_dir().unwrap();
    assert!(is_private_path(&dir));
    assert!(is_private_path(&dir.join("config.toml")));
    assert!(is_private_path(
        &dir.join("config.toml.20261221-101500.bak")
    ));
    assert!(is_private_path(
        &dir.join("sub").join("..").join("config.toml")
    ));
}

#[test]
fn other_paths_are_not() {
    let dir = config_dir().unwrap();
    assert!(
        !is_private_path(dir.parent().unwrap()),
        "the folder above is not the app's"
    );
    assert!(!is_private_path(&dir.parent().unwrap().join("other-app")));
    assert!(!is_private_path(Path::new("/tmp/config.toml")));
    let sibling = PathBuf::from(format!("{}-old", dir.display()));
    assert!(
        !is_private_path(&sibling),
        "a name that only starts the same"
    );
}

#[cfg(unix)]
#[test]
fn a_tilde_path_and_dot_dot_tricks_are_resolved() {
    let home = cc_core::home::home_dir().unwrap();
    let dir = config_dir().unwrap();
    let Ok(rel) = dir.strip_prefix(&home) else {
        return; // XDG_CONFIG_HOME outside the home folder
    };
    assert!(is_private_path(Path::new(&format!(
        "~/{}/config.toml",
        rel.display()
    ))));
    let around = format!("~/Documents/../{}/config.toml", rel.display());
    assert!(is_private_path(Path::new(&around)), "{around}");
}
