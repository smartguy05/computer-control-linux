//! Tools save into a folder named after the running app.
//!
//! Its own process, so choosing `ccwin` here leaves the unit tests as `cclinux`.

use cc_core::app::{self, AppId};
use std::path::Path;

#[test]
fn output_folder_follows_the_app() {
    app::set(AppId {
        name: "ccwin",
        env_prefix: "CCWIN",
    })
    .unwrap();
    let home = Path::new("/home/u");
    assert_eq!(
        cc_tools::registry::default_output_dir_in(Some(home)),
        home.join("Pictures").join("ccwin")
    );
    let dir = cc_tools::registry::default_output_dir();
    assert!(
        dir.ends_with(Path::new("Pictures").join("ccwin")),
        "{}",
        dir.display()
    );
}
