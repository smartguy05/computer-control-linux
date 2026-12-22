//! Showing a file in its folder with the file selected, through the
//! freedesktop `FileManager1.ShowItems` call (Files answers it). The file is
//! never opened or run.

use cc_core::{CoreError, Result};
use std::path::Path;

/// `file://` and the path, with everything but unreserved characters and `/`
/// percent-encoded.
pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri
}

/// Ask the file manager to show `file` selected in its folder.
pub async fn show_items(file: &Path) -> Result<()> {
    let err = |e: zbus::Error| CoreError::Desktop(format!("file manager: {e}"));
    let conn = zbus::Connection::session().await.map_err(err)?;
    conn.call_method(
        Some("org.freedesktop.FileManager1"),
        "/org/freedesktop/FileManager1",
        Some("org.freedesktop.FileManager1"),
        "ShowItems",
        &(vec![file_uri(file)], ""),
    )
    .await
    .map_err(err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_becomes_a_file_uri() {
        assert_eq!(
            file_uri(Path::new("/home/ann/Downloads/Fedora 41 (x86).iso")),
            "file:///home/ann/Downloads/Fedora%2041%20%28x86%29.iso"
        );
    }
}
