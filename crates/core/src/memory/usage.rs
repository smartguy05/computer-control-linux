//! What the user opens, how often and how recently ("frecency").

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A use counts half as much after this long.
const HALF_LIFE_DAYS: f64 = 14.0;

/// Entries kept; the least used are dropped.
const MAX_ITEMS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UsedKind {
    File,
    App,
    /// A web site, by host only.
    Site,
    Tool,
    /// A kind of chart ("bar").
    Chart,
}

impl UsedKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::App => "app",
            Self::Site => "site",
            Self::Tool => "tool",
            Self::Chart => "chart style",
        }
    }
}

/// One thing used, with its decayed count as of `last`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Used {
    pub kind: UsedKind,
    pub name: String,
    pub score: f64,
    /// Unix seconds.
    pub last: i64,
}

impl Used {
    /// The decayed count at `now`.
    pub fn score_at(&self, now: i64) -> f64 {
        let days = (now - self.last).max(0) as f64 / 86_400.0;
        self.score * 0.5f64.powf(days / HALF_LIFE_DAYS)
    }

    /// The name with path punctuation opened up, for searching.
    pub fn search_text(&self) -> String {
        let name = match self.kind {
            // The folder says as much as the name ("lisbon-trip/IMG_2041.jpg").
            UsedKind::File => {
                let mut parts: Vec<&str> = self.name.rsplit('/').take(2).collect();
                parts.retain(|p| *p != "~");
                parts.reverse();
                parts.join(" ")
            }
            _ => self.name.clone(),
        };
        let name = name.replace(['_', '-', '.'], " ");
        format!("{} {name}", self.kind.word())
    }
}

/// The whole `usage.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    #[serde(default)]
    items: BTreeMap<String, Used>,
}

fn key(kind: UsedKind, name: &str) -> String {
    match kind {
        UsedKind::File => format!("file:{name}"),
        _ => format!("{}:{}", kind.word(), name.to_lowercase()),
    }
}

impl Usage {
    /// Count one use.
    pub fn record(&mut self, kind: UsedKind, name: &str, now: i64) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let used = self.items.entry(key(kind, name)).or_insert(Used {
            kind,
            name: name.to_string(),
            score: 0.0,
            last: now,
        });
        used.score = used.score_at(now) + 1.0;
        used.last = now;
        if self.items.len() > MAX_ITEMS
            && let Some(least) = self
                .items
                .iter()
                .min_by(|a, b| a.1.score_at(now).total_cmp(&b.1.score_at(now)))
                .map(|(k, _)| k.clone())
        {
            self.items.remove(&least);
        }
    }

    /// Everything used, plus `others` (from elsewhere), most used first.
    pub fn ranked(&self, others: &[Used], now: i64) -> Vec<Used> {
        let mut all = self.items.clone();
        for o in others {
            all.entry(key(o.kind, &o.name))
                .and_modify(|u| {
                    u.score = u.score_at(now) + o.score_at(now);
                    u.last = now;
                })
                .or_insert_with(|| o.clone());
        }
        let mut out: Vec<Used> = all.into_values().collect();
        out.sort_by(|a, b| b.score_at(now).total_cmp(&a.score_at(now)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    #[test]
    fn recent_use_beats_old_habits() {
        let mut u = Usage::default();
        for d in 0..5 {
            u.record(UsedKind::App, "GIMP", d * DAY);
        }
        u.record(UsedKind::App, "Firefox", 99 * DAY);
        u.record(UsedKind::App, "firefox", 100 * DAY);
        let r = u.ranked(&[], 100 * DAY);
        assert_eq!(r.len(), 2, "names differ only in case");
        assert_eq!(r[0].name, "Firefox");
        assert!(r[1].score_at(100 * DAY) < 0.1);
    }

    #[test]
    fn merges_other_sources() {
        let mut u = Usage::default();
        u.record(UsedKind::File, "~/a.txt", 0);
        u.record(UsedKind::File, "~/b.txt", 0);
        let other = Used {
            kind: UsedKind::File,
            name: "~/b.txt".into(),
            score: 3.0,
            last: 0,
        };
        let r = u.ranked(&[other], 0);
        assert_eq!((r[0].name.as_str(), r[0].score), ("~/b.txt", 4.0));
    }

    #[test]
    fn files_are_searched_by_folder_and_name() {
        let f = Used {
            kind: UsedKind::File,
            name: "~/Pictures/lisbon-trip/IMG_2041.jpg".into(),
            score: 1.0,
            last: 0,
        };
        assert_eq!(f.search_text(), "file lisbon trip IMG 2041 jpg");
    }
}
