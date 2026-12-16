//! Screenshot portal: returns the PNG bytes of the whole desktop.

use super::err;
use ashpd::desktop::screenshot::Screenshot;
use cc_core::Result;

/// Take a non-interactive screenshot and return the image bytes.
///
/// GNOME writes the file to `~/Pictures/Screenshots`; we delete it after reading so
/// the user's folder does not fill up.
pub async fn capture() -> Result<Vec<u8>> {
    let response = Screenshot::request()
        .interactive(false)
        .modal(false)
        .send()
        .await
        .map_err(|e| err("screenshot portal", e))?
        .response()
        .map_err(|e| err("screenshot was refused", e))?;
    let uri = response.uri().as_str().to_string();
    let path =
        uri_to_path(&uri).ok_or_else(|| err("screenshot", format!("unexpected uri {uri}")))?;
    let bytes = tokio::fs::read(&path).await?;
    if let Err(e) = tokio::fs::remove_file(&path).await {
        tracing::debug!("could not remove {}: {e}", path.display());
    }
    Ok(bytes)
}

/// `file:///home/me/Pictures/Screenshot%20x.png` → path (percent-decoded).
pub fn uri_to_path(uri: &str) -> Option<std::path::PathBuf> {
    let raw = uri.strip_prefix("file://")?;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(std::path::PathBuf::from(String::from_utf8(out).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_file_uri() {
        assert_eq!(
            uri_to_path("file:///home/me/Pictures/Screenshot%20from%202026.png").unwrap(),
            std::path::PathBuf::from("/home/me/Pictures/Screenshot from 2026.png")
        );
        assert!(uri_to_path("https://x").is_none());
    }
}
