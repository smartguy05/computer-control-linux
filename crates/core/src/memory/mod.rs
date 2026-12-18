//! What the assistant remembers about the user, kept in local files.
//!
//! - [`entry`]: preferences, facts, routines and how-tos (`memory.toml`, hand-editable)
//! - [`usage`]: the files, apps and sites the user opens (`usage.json`)
//! - [`select`]: which of it fits a request, by meaning and by words
//! - [`cue`] / [`guard`]: what is worth learning, and what must never be kept
//!
//! A small core goes into every system prompt. Everything else is added only to the
//! requests it fits, or looked up with the `recall` tool: the prompt is sent again on
//! every step, so its size is what memory costs.

mod context;
pub mod cue;
pub mod entry;
pub mod guard;
pub mod select;
pub mod usage;
mod vectors;

pub use entry::{Doc, Entry, Kind};
pub use usage::{Usage, Used, UsedKind};

use crate::config::MemoryConfig;
use crate::error::{CoreError, Result};
use crate::store_file::{Format, StoreFile};
use crate::traits::Embedder;
use select::Item;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use vectors::Vectors;

/// Longest text kept for one entry, in characters.
pub const MAX_TEXT: usize = 400;

/// Frequent files, apps and sites that can be found.
const SEARCHED_USED: usize = 300;

/// New vectors computed while a request waits (about 5 ms each).
const BUDGET: usize = 20;

type Loader = Box<dyn Fn() -> Result<Arc<dyn Embedder>> + Send + Sync>;
/// Files used outside the assistant (GNOME's recent files).
pub type Recents = Box<dyn Fn() -> Vec<Used> + Send + Sync>;

/// `~/.local/share/cclinux/memory`
pub fn default_dir() -> Result<PathBuf> {
    Ok(crate::config::data_dir()?.join("memory"))
}

pub fn unix_now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// A new or changed entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewEntry {
    pub kind: Kind,
    pub name: String,
    pub text: String,
    /// The entry this one takes the place of.
    pub replaces: Option<u32>,
}

/// Shared by every assistant, the learner and the CLI.
pub struct Memory {
    doc: StoreFile<Doc>,
    usage: StoreFile<Usage>,
    vectors: Vectors,
    cfg: MemoryConfig,
    loader: Option<Loader>,
    embedder: OnceLock<Option<Arc<dyn Embedder>>>,
    examples: OnceLock<cue::Examples>,
    recents: Option<Recents>,
}

impl Memory {
    pub fn open(dir: &Path, cfg: &MemoryConfig) -> Self {
        Self {
            doc: StoreFile::new(dir.join("memory.toml"), Format::Toml),
            usage: StoreFile::new(dir.join("usage.json"), Format::Json),
            vectors: Vectors::new(dir.join("vectors.bin")),
            cfg: cfg.clone(),
            loader: None,
            embedder: OnceLock::new(),
            examples: OnceLock::new(),
            recents: None,
        }
    }

    /// Search by meaning with the model `loader` returns (loaded on first use).
    /// Without one, or if it fails, only words are compared.
    pub fn with_embedder(
        mut self,
        loader: impl Fn() -> Result<Arc<dyn Embedder>> + Send + Sync + 'static,
    ) -> Self {
        self.loader = Some(Box::new(loader));
        self
    }

    pub fn with_recents(mut self, recents: Recents) -> Self {
        self.recents = Some(recents);
        self
    }

    /// `memory.toml`
    pub fn path(&self) -> &Path {
        self.doc.path()
    }

    /// The memory file cannot be read (reported once per change).
    pub fn take_problem(&self) -> Option<String> {
        self.doc.take_problem()
    }

    fn embedder(&self) -> Option<&dyn Embedder> {
        self.embedder
            .get_or_init(|| match self.loader.as_ref()?() {
                Ok(e) => Some(e),
                Err(e) => {
                    tracing::warn!("memory is searched by words only: {e}");
                    None
                }
            })
            .as_deref()
    }

    /// Load the model and the vectors ahead of the first request. Blocks for a moment.
    pub fn warm_up(&self) {
        let mut texts: Vec<String> = self.entries().iter().map(Entry::search_text).collect();
        texts.extend(self.searched_used().iter().map(Used::search_text));
        self.vectors_for(&texts, usize::MAX);
        self.is_about_user("");
    }

    fn vectors_for(&self, texts: &[String], budget: usize) -> Vec<Option<Vec<f32>>> {
        self.embedder()
            .and_then(|e| {
                self.vectors
                    .get(e, texts, budget)
                    .map_err(|e| tracing::warn!("{e}"))
                    .ok()
            })
            .unwrap_or_else(|| vec![None; texts.len()])
    }

    fn vector(&self, text: &str) -> Option<Vec<f32>> {
        let mut v = self.embedder()?.embed(&[text.to_string()]).ok()?;
        v.pop()
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut doc = self.doc.get();
        doc.number();
        doc.entries
    }

    /// Files, apps and sites, most used first.
    pub fn used(&self) -> Vec<Used> {
        let others = self.recents.as_ref().map(|r| r()).unwrap_or_default();
        self.usage.get().ranked(&others, unix_now())
    }

    fn searched_used(&self) -> Vec<Used> {
        let mut used = self.used();
        used.retain(|u| !matches!(u.kind, UsedKind::Tool | UsedKind::Chart));
        used.truncate(SEARCHED_USED);
        used
    }

    /// Count one use of a file, app, site or tool.
    pub fn record(&self, kind: UsedKind, name: &str) {
        if let Err(e) = self.usage.update(|u| u.record(kind, name, unix_now())) {
            tracing::warn!("could not record use: {e}");
        }
    }

    /// Keep something. Refuses secrets.
    pub fn save(&self, new: NewEntry) -> Result<Entry> {
        let text = tidy(&new.text);
        let name = tidy(&new.name);
        if text.is_empty() {
            return Err(CoreError::tool("memory", "nothing to save"));
        }
        if guard::is_secret(&text) || guard::is_secret(&name) {
            return Err(CoreError::tool(
                "memory",
                "passwords and other secrets are never saved",
            ));
        }
        self.doc.update(|doc| {
            doc.number();
            let id = doc.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
            let mut entry = Entry {
                id,
                kind: new.kind,
                name,
                text,
                learned: jiff::ZonedDateTime::now().date().to_string(),
            };
            let same = |e: &Entry| {
                Some(e.id) == new.replaces
                    || e.kind == entry.kind
                        && if entry.name.is_empty() {
                            e.text.eq_ignore_ascii_case(&entry.text)
                        } else {
                            e.name.eq_ignore_ascii_case(&entry.name)
                        }
            };
            // A replacement keeps its place and id.
            match doc.entries.iter().position(same) {
                Some(i) => {
                    entry.id = doc.entries[i].id;
                    doc.entries[i] = entry.clone();
                }
                None => doc.entries.push(entry.clone()),
            }
            entry
        })
    }

    /// Drop entries by id; returns what was dropped.
    pub fn forget(&self, ids: &[u32]) -> Result<Vec<Entry>> {
        self.doc.update(|doc| {
            doc.number();
            let (gone, kept) = std::mem::take(&mut doc.entries)
                .into_iter()
                .partition(|e| ids.contains(&e.id));
            doc.entries = kept;
            gone
        })
    }

    /// Drop everything: memories, usage and vectors.
    pub fn clear(&self) -> Result<()> {
        self.doc.update(|d| d.entries.clear())?;
        self.usage.update(|u| *u = Usage::default())?;
        match std::fs::remove_file(self.path().with_file_name("vectors.bin")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// The entries that fit `text`, best first. Blocks for a moment.
    pub fn search(&self, text: &str, limit: usize) -> Vec<Entry> {
        let vector = self.vector(text);
        self.search_entries(text, vector.as_deref(), &self.entries(), limit)
    }

    fn search_entries(
        &self,
        text: &str,
        vector: Option<&[f32]>,
        entries: &[Entry],
        limit: usize,
    ) -> Vec<Entry> {
        let items = self.items(entries.iter().map(Entry::search_text).collect());
        select::search(text, vector, &items, limit)
            .into_iter()
            .map(|i| entries[i].clone())
            .collect()
    }

    fn items(&self, texts: Vec<String>) -> Vec<Item> {
        let vectors = self.vectors_for(&texts, BUDGET);
        texts
            .into_iter()
            .zip(vectors)
            .map(|(text, vector)| Item { text, vector })
            .collect()
    }

    fn search_used(&self, text: &str, vector: Option<&[f32]>, limit: usize) -> Vec<Used> {
        let used = self.searched_used();
        let items = self.items(used.iter().map(Used::search_text).collect());
        select::search(text, vector, &items, limit)
            .into_iter()
            .map(|i| used[i].clone())
            .collect()
    }

    /// Whether `said` may hold something to learn or forget. Local and quick.
    pub fn worth_learning(&self, said: &str) -> bool {
        cue::has_cue(said) || said.split_whitespace().count() >= 3 && self.is_about_user(said)
    }

    fn is_about_user(&self, said: &str) -> bool {
        let Some(e) = self.embedder() else {
            return false;
        };
        let examples = self
            .examples
            .get_or_init(|| cue::examples(e).unwrap_or_default());
        self.vector(said)
            .is_some_and(|v| cue::margin(&v, examples) > cue::MARGIN)
    }

    /// What the `recall` tool answers. An empty query lists what is used most.
    pub fn recall(&self, query: &str) -> String {
        let (entries, used) = if query.trim().is_empty() {
            let mut entries = self.entries();
            entries.truncate(20);
            let mut used = self.used();
            used.truncate(15);
            (entries, used)
        } else {
            let vector = self.vector(query);
            let vector = vector.as_deref();
            (
                self.search_entries(query, vector, &self.entries(), 10),
                self.search_used(query, vector, 10),
            )
        };
        if entries.is_empty() && used.is_empty() {
            return "Nothing is remembered about that.".into();
        }
        let mut out = String::new();
        for e in &entries {
            out.push_str(&format!("- {}\n", one_line(&e.line())));
        }
        for u in &used {
            out.push_str(&format!(
                "- often used {}: {}\n",
                u.kind.word(),
                one_line(&u.name)
            ));
        }
        out
    }
}

/// One line, so stored text cannot pass for another part of the prompt.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tidy(text: &str) -> String {
    one_line(text).chars().take(MAX_TEXT).collect()
}

#[cfg(test)]
mod tests;
