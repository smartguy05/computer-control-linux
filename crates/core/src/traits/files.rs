//! A desktop's full-text file index, for words inside files. Optional: on
//! GNOME `cc-desktop` asks `localsearch`; where there is none, `find_files`
//! only matches names. [`crate::testing::MockFileIndex`] is the test double.

use async_trait::async_trait;
use std::path::PathBuf;

#[async_trait]
pub trait FileIndex: Send + Sync {
    /// Files whose contents match `words`, at most `limit`. Never an error:
    /// empty when the index is missing, slow or fails (callers fall back to
    /// matching names).
    async fn search(&self, words: &[String], limit: usize) -> Vec<PathBuf>;
}
