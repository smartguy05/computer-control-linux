//! cc-capture must stay portable: no Linux desktop crates and no dependency on
//! cc-desktop (which would pull them all in).

const FORBIDDEN: &[&str] = &[
    "cc-desktop",
    "pipewire",
    "zbus",
    "ashpd",
    "gtk",
    "gtk4",
    "libadwaita",
];

#[test]
fn depends_on_no_platform_crate() {
    let manifest = include_str!("../Cargo.toml");
    for line in manifest.lines() {
        let name = line.split(['=', '.', ' ']).next().unwrap_or("").trim();
        assert!(
            !FORBIDDEN.contains(&name),
            "cc-capture must not depend on {name}"
        );
    }
}

#[test]
fn has_a_readme() {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))
        .expect("crates/capture/README.md");
    assert!(readme.starts_with("# cc-capture"));
    // The terminal ids in entry.rs are Linux ones; the README says Windows adds its own.
    assert!(readme.contains("Windows"));
}
