//! What is remembered, as stored in `memory.toml`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// How the user likes things done. Goes into every prompt first.
    Preference,
    #[default]
    Fact,
    /// Named steps the user taught.
    Routine,
    /// Notes on how a longer task was done before.
    Howto,
}

/// One remembered thing. Only `text` is needed in a hand-written entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// 0 in a hand-written entry until the next save numbers it.
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub kind: Kind,
    /// The name of a routine or how-to.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub text: String,
    /// The day it was learned (YYYY-MM-DD).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub learned: String,
}

impl Entry {
    /// The entry as one prompt line.
    pub fn line(&self) -> String {
        match self.kind {
            Kind::Preference | Kind::Fact => self.text.clone(),
            Kind::Routine => format!("Routine \"{}\": {}", self.name, self.text),
            Kind::Howto => format!(
                "How \"{}\" was done before (a hint, may be out of date): {}",
                self.name, self.text
            ),
        }
    }

    /// The text searched, by words and by meaning.
    pub fn search_text(&self) -> String {
        if self.name.is_empty() {
            self.text.clone()
        } else {
            format!("{}: {}", self.name, self.text)
        }
    }
}

/// The whole `memory.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    #[serde(default, rename = "memory")]
    pub entries: Vec<Entry>,
}

impl Doc {
    /// Give hand-written entries (and duplicates) an id of their own.
    pub fn number(&mut self) {
        let mut seen = std::collections::HashSet::from([0]);
        let mut next = self.entries.iter().map(|e| e.id).max().unwrap_or(0);
        for e in &mut self.entries {
            if !seen.insert(e.id) {
                next += 1;
                e.id = next;
                seen.insert(next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_written_entries_need_only_text() {
        let mut d: Doc = toml::from_str(
            "[[memory]]\ntext = \"likes tea\"\n[[memory]]\nid = 4\nkind = \"routine\"\nname = \"work\"\ntext = \"open Slack\"\n[[memory]]\nid = 4\ntext = \"copied\"\n",
        )
        .unwrap();
        d.number();
        let ids: Vec<_> = d.entries.iter().map(|e| e.id).collect();
        assert_eq!(ids, [5, 4, 6]);
        assert_eq!(d.entries[0].kind, Kind::Fact);
        assert_eq!(d.entries[1].line(), "Routine \"work\": open Slack");
    }
}
