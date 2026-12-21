//! The assistant's presence on the session bus, for the overlay extension.
//!
//! The running assistant owns the well-known name [`NAME`] for as long as it
//! lives. The extension watches it and clears the pill, cards and drawings when
//! it goes, however the app ended (Quit, a crash, `kill`). Before this, a pill
//! with a working-looking mic button stayed on screen after the app had quit
//! (2026-12-21).

use zbus::fdo::{RequestNameFlags, RequestNameReply};

/// The name the extension watches (`extension.js`, `APP_NAME`).
pub const NAME: &str = crate::portal::APP_ID;

/// Holds [`NAME`] until dropped.
pub struct Presence {
    _conn: zbus::Connection,
}

/// Own [`NAME`] on a connection of its own. `None` (with a log line) if the bus
/// is unavailable or another process owns the name.
pub async fn claim() -> Option<Presence> {
    let attempt = async {
        let conn = zbus::Connection::session().await?;
        let reply = conn
            .request_name_with_flags(NAME, RequestNameFlags::DO_NOT_QUEUE)
            .await?;
        Ok::<_, zbus::Error>((conn, reply))
    };
    match attempt.await {
        Ok((conn, RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner)) => {
            Some(Presence { _conn: conn })
        }
        Ok((_, reply)) => {
            tracing::warn!("another process owns {NAME} ({reply:?}); the overlay may outlive us");
            None
        }
        Err(e) => {
            tracing::warn!("could not own {NAME}: {e}");
            None
        }
    }
}
