//! [`FileIndex`] for GNOME: full-text lookups through `localsearch search`.

use async_trait::async_trait;
use cc_core::traits::FileIndex;
use std::path::PathBuf;

/// GNOME's file index. Answers nothing (not an error) when `localsearch` is
/// missing, slow or fails.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalSearch;

#[async_trait]
impl FileIndex for LocalSearch {
    async fn search(&self, words: &[String], limit: usize) -> Vec<PathBuf> {
        let _ = (words, limit);
        todo!("C3: the localsearch call moves here from cc-tools' files/index.rs")
    }
}
