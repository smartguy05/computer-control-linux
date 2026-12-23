//! Learning from what the user says, and only from that.
//!
//! The main model reads screenshots and web pages, so it gets no tool to save
//! memories: a page could talk it into one. Instead a separate text-only call sees
//! the user's words, the names of what was opened for them, and the memories that
//! might need changing. A local check (`cc_core::memory::cue`) skips the call for
//! most requests.

use super::say::{forgotten, spoken};
use cc_core::action::extract_json_object;
use cc_core::memory::{Entry, Kind, Memory, NewEntry, cue, guard};
use cc_core::traits::{ChatModel, StepRequest};
use serde::Deserialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Earlier sentences sent along, so "remember that" has something to point at.
const EARLIER: usize = 3;

/// Most things learned from one sentence.
const MAX_SAVES: usize = 4;

const SYSTEM: &str = "You keep the long-term memory of a desktop voice assistant. You see what the \
user just said and decide what is worth keeping for months. Reply with exactly one JSON object:\n\
{\"save\":[{\"kind\":\"preference\"|\"fact\"|\"routine\",\"name\":\"\",\"text\":\"…\",\"say\":\"…\",\"replaces\":null}],\"forget\":[]}\n\
- preference: how the user likes things done. fact: something lasting about them, their people, things or \
files, or what they call something (\"the budget\" is ~/Documents/Budget.xlsx).\n\
- routine: steps the user wants carried out when they say a phrase (\"when I say start my workday, open \
Slack\"). name is the phrase, text is the steps.\n\
- Keep only what the user states about themselves or asks to have remembered. A request, question, \
one-off instruction, reminder, to-do, passing mood or guess is not a memory: save nothing.\n\
- Never save passwords, codes, card or account numbers.\n\
- text is one short sentence that makes sense on its own, without \"the user\": \"Prefers metric units\".\n\
- say is the same thing told back to the user, to finish the sentence \"I'll remember that …\": \
\"you prefer metric units\".\n\
- When something stored is changed or corrected, set replaces to its id instead of saving a second one. \
Do not save what is stored already.\n\
- forget: ids of stored memories the user asks to forget. \"Forget that\" means the newest one, unless \
their earlier words say otherwise.\n\
Most of the time the answer is {\"save\":[],\"forget\":[]}.";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Verdict {
    save: Vec<Save>,
    forget: Vec<u32>,
}

#[derive(Debug, Deserialize)]
struct Save {
    kind: Kind,
    #[serde(default)]
    name: Option<String>,
    text: String,
    /// The memory in the second person, to follow "I'll remember that".
    #[serde(default)]
    say: Option<String>,
    #[serde(default)]
    replaces: Option<u32>,
}

/// What changed, for the user.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Learned {
    /// Said aloud.
    pub line: String,
    /// Shown on the pill: what exactly was kept or dropped.
    pub detail: String,
}

/// The request for one decision.
fn request(said: &str, earlier: &[String], opened: &[String], stored: &[Entry]) -> StepRequest {
    let mut user = String::new();
    if !earlier.is_empty() {
        user.push_str("Earlier the user said:\n");
        for e in earlier {
            user.push_str(&format!("- {e:?}\n"));
        }
    }
    if !stored.is_empty() {
        user.push_str("Stored memories that may be related, oldest first:\n");
        for e in stored {
            user.push_str(&format!("{}. {}\n", e.id, e.line()));
        }
    }
    if !opened.is_empty() {
        user.push_str(&format!(
            "Just opened for the user: {}\n",
            opened.join(", ")
        ));
    }
    user.push_str(&format!("The user just said: {said:?}"));
    let mut r = StepRequest::text(SYSTEM, user);
    r.max_tokens = 400;
    r
}

fn parse(reply: &str) -> Option<Verdict> {
    serde_json::from_str(extract_json_object(reply)?).ok()
}

pub struct Learner {
    pub(super) memory: Arc<Memory>,
    pub(super) model: Arc<dyn ChatModel>,
    earlier: Mutex<VecDeque<String>>,
    /// One at a time, so two sentences cannot save the same thing twice.
    pub(super) busy: tokio::sync::Mutex<()>,
}

impl Learner {
    pub fn new(memory: Arc<Memory>, model: Arc<dyn ChatModel>) -> Self {
        Self {
            memory,
            model,
            earlier: Mutex::default(),
            busy: tokio::sync::Mutex::default(),
        }
    }

    /// Learn from something the user said. Returns what to tell them, if anything.
    pub async fn heard(&self, said: &str, opened: &[String]) -> Option<Learned> {
        let said = said.trim();
        if said.is_empty() {
            return None;
        }
        let earlier: Vec<String> = {
            let mut e = self.earlier.lock().unwrap();
            let before = e.iter().cloned().collect();
            if !guard::is_secret(said) {
                e.push_back(said.chars().take(400).collect());
            }
            if e.len() > EARLIER {
                e.pop_front();
            }
            before
        };
        let _busy = self.busy.lock().await;
        let stored = {
            let (memory, said) = (self.memory.clone(), said.to_string());
            tokio::task::spawn_blocking(move || {
                memory
                    .worth_learning(&said)
                    .then(|| related(&memory, &said))
            })
            .await
            .ok()??
        };
        let explicit = cue::is_explicit(said);
        // Nothing that looks like a secret is even sent to be judged.
        if guard::is_secret(said) {
            return explicit.then(|| Learned {
                line: "I don't keep passwords or other secrets.".into(),
                ..Learned::default()
            });
        }
        let req = request(said, &earlier, opened, &stored);
        let verdict = match tokio::time::timeout(TIMEOUT, self.model.complete(&req)).await {
            Ok(Ok(reply)) => parse(&reply),
            Ok(Err(e)) => {
                tracing::warn!("memory: {e}");
                None
            }
            Err(_) => {
                tracing::warn!("memory: the model took too long");
                None
            }
        };
        let Some(verdict) = verdict else {
            return explicit.then(|| Learned {
                line: "Sorry, I couldn't update my memory just now.".into(),
                ..Learned::default()
            });
        };
        let (memory, offered) = (self.memory.clone(), stored.iter().map(|e| e.id).collect());
        let result = tokio::task::spawn_blocking(move || apply(&memory, verdict, offered))
            .await
            .ok()?;
        match result {
            Ok(Some(learned)) => Some(learned),
            Ok(None) if explicit => Some(Learned {
                line: if said.to_lowercase().contains("forget") {
                    "I didn't find anything like that in my memory."
                } else {
                    "I have nothing new to remember there."
                }
                .into(),
                ..Learned::default()
            }),
            Ok(None) => None,
            Err(e) => Some(Learned {
                line: "Sorry, I couldn't update my memory.".into(),
                detail: e.to_string(),
            }),
        }
    }
}

/// Memories the sentence may be about, and the newest, which "that" may mean.
fn related(memory: &Memory, said: &str) -> Vec<Entry> {
    let mut out = memory.search(said, 8);
    let mut all = memory.entries();
    all.sort_by_key(|e| std::cmp::Reverse(e.id));
    for e in all.into_iter().take(2) {
        if !out.iter().any(|o| o.id == e.id) {
            out.push(e);
        }
    }
    out.sort_by_key(|e| e.id);
    out
}

/// Carry out the verdict. Only memories that were `offered` can be changed.
fn apply(memory: &Memory, v: Verdict, offered: Vec<u32>) -> cc_core::Result<Option<Learned>> {
    let forget: Vec<u32> = v
        .forget
        .into_iter()
        .filter(|id| offered.contains(id))
        .collect();
    let gone = if forget.is_empty() {
        Vec::new()
    } else {
        memory.forget(&forget)?
    };
    let mut kept = Vec::new();
    let mut changed = false;
    for s in v.save.into_iter().take(MAX_SAVES) {
        let name = s.name.unwrap_or_default();
        if s.kind == Kind::Howto || (s.kind == Kind::Routine && name.trim().is_empty()) {
            continue;
        }
        let say = s.say;
        let replaces = s.replaces.filter(|id| offered.contains(id));
        let new = NewEntry {
            kind: s.kind,
            name: if s.kind == Kind::Routine {
                name
            } else {
                String::new()
            },
            text: s.text,
            replaces,
        };
        match memory.save(new) {
            Ok(e) => {
                changed |= replaces.is_some();
                kept.push((e, say));
            }
            // A secret or an empty line: leave that one out.
            Err(cc_core::CoreError::Tool { message, .. }) => {
                tracing::info!("memory: not saved: {message}")
            }
            Err(e) => return Err(e),
        }
    }
    let list = |entries: &mut dyn Iterator<Item = &Entry>| {
        entries.map(Entry::line).collect::<Vec<_>>().join(" · ")
    };
    Ok(match (kept.as_slice(), gone.as_slice()) {
        ([], []) => None,
        ([], gone) => Some(Learned {
            line: match gone {
                [one] => forgotten(one),
                _ => format!("Okay, I've forgotten {} things.", gone.len()),
            },
            detail: format!("Forgot: {}", list(&mut gone.iter())),
        }),
        (kept, _) => Some(Learned {
            line: spoken(kept, changed),
            detail: format!("Remembered: {}", list(&mut kept.iter().map(|(e, _)| e))),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::testing::MockModel;

    fn learner(replies: &[&str]) -> (tempfile::TempDir, Arc<MockModel>, Learner) {
        let dir = tempfile::tempdir().unwrap();
        let memory = Arc::new(Memory::open(dir.path(), &Default::default()));
        let model = Arc::new(MockModel::new(replies.iter().copied()));
        let l = Learner::new(memory, model.clone());
        (dir, model, l)
    }

    #[tokio::test]
    async fn saves_replaces_and_forgets() {
        let (_d, model, l) = learner(&[
            r#"{"save":[{"kind":"preference","text":"Prefers metric units","say":"you prefer metric units"}]}"#,
            r#"{"save":[{"kind":"preference","text":"Prefers imperial units","say":"you prefer imperial units","replaces":1}],"forget":[]}"#,
            r#"{"save":[],"forget":[1, 77]}"#,
        ]);
        let a = l.heard("I prefer metric units", &[]).await.unwrap();
        assert_eq!(a.line, "I'll remember that you prefer metric units.");
        assert_eq!(a.detail, "Remembered: Prefers metric units");
        let b = l.heard("I prefer imperial units now", &[]).await.unwrap();
        assert_eq!(
            b.line,
            "Okay, I've updated my memory: you prefer imperial units."
        );
        assert_eq!(l.memory.entries().len(), 1);
        {
            let requests = model.requests.lock().unwrap();
            assert!(requests[1].user.contains("1. Prefers metric units"));
            assert!(
                requests[1].user.contains("I prefer metric units"),
                "earlier"
            );
            assert!(requests.iter().all(|r| r.image.is_none()));
        }
        let c = l.heard("forget that", &[]).await.unwrap();
        assert_eq!(c.line, "Okay, forgotten: Prefers imperial units.");
        assert!(l.memory.entries().is_empty());
    }

    #[tokio::test]
    async fn learns_routines_and_names_for_files() {
        let (_d, model, l) = learner(&[
            r#"{"save":[{"kind":"routine","name":"start my workday","text":"Open Slack and the calendar"}]}"#,
            r#"{"save":[{"kind":"fact","text":"The budget is ~/b.xlsx"}]}"#,
        ]);
        let r = l
            .heard(
                "when I say start my workday, open Slack and the calendar",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(r.line, "Got it. Just say \"start my workday\".");
        l.heard("remember this is my budget", &["~/b.xlsx".into()])
            .await
            .unwrap();
        assert!(
            model.requests.lock().unwrap()[1]
                .user
                .contains("Just opened for the user: ~/b.xlsx")
        );
    }

    #[tokio::test]
    async fn what_was_kept_is_always_named() {
        let (_d, _m, l) = learner(&[
            r#"{"save":[{"kind":"fact","text":"Lives in Arvada","say":"that you live in Arvada."},
                        {"kind":"fact","text":"Has a dog","say":"you have a dog"}]}"#,
            r#"{"save":[{"kind":"fact","text":"Works from home"}]}"#,
        ]);
        let two = l
            .heard("remember I live in Arvada and have a dog", &[])
            .await;
        assert_eq!(
            two.unwrap().line,
            "I'll remember that you live in Arvada, and that you have a dog."
        );
        // The model left the wording out.
        let plain = l.heard("remember that I work from home", &[]).await;
        assert_eq!(plain.unwrap().line, "I'll remember this: Works from home.");
    }

    #[test]
    fn a_name_or_a_date_is_not_cut_at_its_full_stop() {
        for say in [
            "your doctor is Samuel L. Jackson",
            "your birthday is Jan. 5",
            "your doctor's office is at 12 Oak Ave. in Denver",
        ] {
            let e = Entry {
                kind: Kind::Fact,
                ..Entry::default()
            };
            assert_eq!(
                spoken(&[(e, Some(say.into()))], false),
                format!("I'll remember that {say}.")
            );
        }
    }

    #[tokio::test]
    async fn a_long_memory_is_named_in_a_few_words_and_shown_whole() {
        let (_d, _m, l) = learner(&[
            r#"{"save":[{"kind":"fact","text":"Takes the blue pills with breakfast and the white ones with dinner except on Sundays","say":"you take the blue pills with breakfast and the white ones with dinner except on Sundays"}]}"#,
            r#"{"save":[{"kind":"fact","text":"Has a dog called Rex","say":"you have a dog called Rex"},
                        {"kind":"fact","text":"Lives in Arvada","say":"you live in Arvada near the park"},
                        {"kind":"fact","text":"Budget is https://a.example/b","say":"your budget is at https://a.example/b"}]}"#,
        ]);
        let one = l.heard("remember my pills", &[]).await.unwrap();
        // A part of it ("… and the white ones.") would be the wrong advice.
        assert_eq!(
            one.line,
            "I'll remember that, and all of it is on your screen."
        );
        assert!(
            one.detail.contains("except on Sundays"),
            "all of it is shown"
        );
        let many = l.heard("remember my dog and home", &[]).await.unwrap();
        assert!(many.line.split_whitespace().count() <= 15, "{}", many.line);
        assert!(many.line.contains("a dog") && many.line.ends_with("and 2 more things."));
    }

    #[tokio::test]
    async fn most_requests_cost_nothing() {
        let (_d, model, l) = learner(&[]);
        assert_eq!(l.heard("scroll down", &[]).await, None);
        assert_eq!(l.heard("what's the weather tomorrow", &[]).await, None);
        assert_eq!(model.calls(), 0);
    }

    #[tokio::test]
    async fn failures_are_said_only_when_asked() {
        let (_d, _m, l) = learner(&["no json here", "no json here", r#"{"save":[]}"#]);
        let e = l.heard("remember that I like tea", &[]).await.unwrap();
        assert!(e.line.starts_with("Sorry"));
        assert_eq!(l.heard("I always take the train", &[]).await, None);
        let n = l.heard("forget what I said about cats", &[]).await.unwrap();
        assert!(n.line.contains("didn't find"));
    }

    #[tokio::test]
    async fn secrets_never_leave() {
        let (_d, model, l) = learner(&[]);
        let s = l
            .heard("remember that my password is hunter2", &[])
            .await
            .unwrap();
        assert!(s.line.contains("don't keep passwords"));
        assert_eq!(model.calls(), 0);
        // A later sentence does not carry it along either.
        let (_d, model, l) = learner(&[r#"{"save":[]}"#]);
        l.heard("my password is hunter2", &[]).await;
        l.heard("I prefer tea", &[]).await;
        assert!(!model.requests.lock().unwrap()[0].user.contains("hunter2"));
    }
}
