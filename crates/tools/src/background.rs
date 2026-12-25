//! `background`: start a task in the background now, from the conversation.
//!
//! "In the background, …" goes there by itself. This is for when the request
//! needed a word first ("Do you mean FreeBSD?" / "yes"), or said it in the
//! middle: before (B3) the only way there was a `schedule` for a minute from
//! now, announced as such.
//!
//! The task's text is the model's, so nothing about it is trusted more than a
//! scheduled task's: it runs through the same door with the same rules (a
//! fresh agent, risky steps always wait for his approval, hidden apps stay
//! closed, nothing is learnt from its words). It starts only when HIS words
//! ask for the background ([`Asked`]), so a page cannot start one, and only
//! from the assistant he talks to, so a task cannot start tasks.
//!
//! Where the session lets the assistant choose (`background.by_context`, with
//! a back desk: [`BackgroundDoor::chooses`]), it may also start one when his
//! words leave the place open ([`Where::Open`]). What runs then is his own
//! request ([`Asked::task`]), never the model's wording.

use async_trait::async_trait;
use cc_core::spoken::{changes_meaning, lower_first, naming};
use cc_core::traits::{Confirm, Tool, ToolOutput};
use cc_core::workers::{Asked, BACKGROUND_TOOL, BackgroundDoor, Where};
use cc_core::{CoreError, Result};

/// Longest task, in characters (as a scheduled one's).
const MAX_REQUEST: usize = 600;

/// Said when a task starts: the answer to him, so it is said whatever
/// `background.announce` is, and once (the narrator leaves it to the tool).
pub const WORKING: &str = "Okay, I'm working on that in the background.";
/// Said when another task is still running.
pub const NEXT: &str = "Okay, I'll do that in the background next.";

/// Said when the assistant chose the background and the task has no name.
pub const CHOSEN: &str = "I'll do that and tell you when it's ready.";

/// The same while another task is still running.
pub const CHOSEN_NEXT: &str = "I'll do that next and tell you when it's ready.";

/// How a task's name may begin: "I'll <title> and tell you when it's ready."
const NAMES_BEGIN: [&str; 15] = [
    "find",
    "download",
    "look",
    "search",
    "research",
    "check",
    "compare",
    "get",
    "fetch",
    "grab",
    "read",
    "see",
    "save",
    "browse",
    "summarize",
];

fn refuse(why: &str) -> CoreError {
    CoreError::tool(BACKGROUND_TOOL, why)
}

/// Start `request` in the background now, if his words allow it.
/// `title`: what the model calls it, for the line he hears when it was the
/// assistant's choice.
pub fn start_now(
    door: &BackgroundDoor,
    request: &str,
    title: &str,
    asked: &Asked,
) -> Result<ToolOutput> {
    let request: String = request.trim().chars().take(MAX_REQUEST).collect();
    if request.is_empty() {
        return Err(refuse("request is empty"));
    }
    if asked.worker != 0 {
        return Err(refuse("a task cannot start another one; do it yourself"));
    }
    if !asked.is_known() {
        return Err(refuse(
            "a background task cannot be started from here; tell the user so, and that they can \
             ask for it outside this live conversation",
        ));
    }
    if !asked.keeps_background(door.chooses()) {
        return choose(door, title, asked, asked.place());
    }
    if asked.names_a_time() {
        return Err(refuse(
            "the user named a time, so nothing starts now: use the schedule tool for it; if the \
             time is only part of what they want to know, ask whether to start now",
        ));
    }
    if !door.is_connected() {
        return Err(refuse(
            "nothing can run in the background here; do it here yourself",
        ));
    }
    let handed = door.start(&request, asked.consent()).ok_or_else(|| {
        refuse("too much is running already; tell the user to ask again when it is done")
    })?;
    Ok(ToolOutput {
        message: format!("Started in the background: {request}"),
        files: vec![],
        finish: true,
        confirm: if handed.waits {
            Confirm::Say(NEXT.into())
        } else {
            Confirm::Say(WORKING.into())
        },
    })
}

/// He did not ask for the background: start his request there if the assistant
/// may choose it and his words leave the place open.
fn choose(door: &BackgroundDoor, title: &str, asked: &Asked, place: Where) -> Result<ToolOutput> {
    if !door.chooses() {
        return Err(refuse(
            "the user did not ask for the background; do it here yourself",
        ));
    }
    match place {
        Where::Open => {}
        Where::NoDesktop => {
            return Err(refuse(
                "this is for a time or a tool, not for a desktop: use the schedule tool, or just \
                 answer",
            ));
        }
        Where::Here | Where::Background => {
            return Err(refuse(
                "the user did not ask for the background: their words are about their screen; do \
                 it here yourself",
            ));
        }
    }
    if asked.is_on_his_screen() {
        return Err(refuse(
            "you already began this on the user's screen; finish it here yourself",
        ));
    }
    let nothing = || refuse("nothing was started; do it here yourself");
    let task = asked.task().ok_or_else(nothing)?;
    let handed = door
        .start_chosen(&task, asked.consent())
        .ok_or_else(nothing)?;
    Ok(ToolOutput {
        confirm: Confirm::Say(chosen_line(title, &task, handed.waits)),
        message: format!("Started in the background: {task}"),
        files: vec![],
        finish: true,
    })
}

/// The one line he hears: with the model's `title` when that says nothing but
/// what he asked for in `task`. `waits`: another task is still running, so this
/// one comes next.
fn chosen_line(title: &str, task: &str, waits: bool) -> String {
    let (after, plain) = if waits {
        ("next and tell you when it's ready", CHOSEN_NEXT)
    } else {
        ("and tell you when it's ready", CHOSEN)
    };
    let words = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (name, his) = (words(title), words(task));
    let small = ["a", "an", "the", "of", "for", "and", "up", "your"];
    let is_his = name
        .iter()
        .all(|w| his.contains(w) || small.contains(&w.as_str()));
    // "A hotel in Denver" is not "a hotel not in Denver".
    let turned = his.iter().any(|w| changes_meaning(w) && !name.contains(w));
    let begins = name
        .first()
        .is_some_and(|w| NAMES_BEGIN.contains(&w.as_str()));
    (is_his && begins && !turned)
        .then(|| naming("I'll", &lower_first(title.trim()), after))
        .flatten()
        .unwrap_or_else(|| plain.into())
}

/// The tool. Registered for the assistant he talks to, never for a
/// background task's agent.
pub struct BackgroundTool {
    pub door: BackgroundDoor,
}

#[async_trait]
impl Tool for BackgroundTool {
    fn name(&self) -> &'static str {
        BACKGROUND_TOOL
    }
    fn usage(&self) -> &'static str {
        if self.door.chooses() {
            r#"start a task in the background NOW, out of the user's sight, when they asked for that ("in the background"), also in the request your question was about, or when they ask to find, download, fetch, look up, research, check or compare something and nothing about it is open and in view. Then their own request runs as they said it, so add nothing. args: {"request":"Download the latest FreeBSD ISO to ~/Downloads","title":"download the latest FreeBSD ISO"}. "title" is the task in a few of the user's own words, beginning with its verb: the app says "I'll <title> and tell you when it's ready." Ask first only if you cannot tell what they mean. It ends your turn and the app tells the user, so leave "say" out and do anything else they asked for before it."#
        } else {
            r#"start a task in the background NOW, out of the user's sight, when they asked for that ("in the background"), also in the request your question was about. args: {"request":"Download the latest FreeBSD ISO to ~/Downloads"}. Write it as a full request that makes sense on its own. Ask first only if you cannot tell what they mean. It ends your turn and the app tells the user, so leave "say" out and do anything else they asked for before it."#
        }
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        self.run_for(args, &Asked::default()).await
    }
    async fn run_for(&self, args: serde_json::Value, asked: &Asked) -> Result<ToolOutput> {
        start_now(
            &self.door,
            args["request"].as_str().unwrap_or_default(),
            args["title"].as_str().unwrap_or_default(),
            asked,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::{HANDED_BASE, HANDED_EXTRA_BASE, Handed};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    type Started = Arc<Mutex<Vec<String>>>;

    fn door(answer: Option<Handed>) -> (BackgroundDoor, Started) {
        let (door, started) = (BackgroundDoor::default(), Started::default());
        let s = started.clone();
        door.connect(Arc::new(move |r, _| {
            s.lock().unwrap().push(r.to_string());
            answer
        }));
        (door, started)
    }

    fn handed(worker: usize, waits: bool) -> Option<Handed> {
        Some(Handed { worker, waits })
    }

    fn said(words: &str) -> Asked {
        Asked::new(0, words, &[], &[])
    }

    #[tokio::test]
    async fn starts_what_he_asked_for_and_leaves_the_words_to_the_app() {
        for (answer, confirm) in [
            (handed(HANDED_BASE, false), Confirm::Say(WORKING.into())),
            (handed(HANDED_BASE, true), Confirm::Say(NEXT.into())),
            (
                handed(HANDED_EXTRA_BASE, false),
                Confirm::Say(WORKING.into()),
            ),
        ] {
            let (door, started) = door(answer);
            let out = BackgroundTool { door }
                .run_for(
                    json!({"request": " Download FreeBSD "}),
                    &said("get FreeBSD in the background, please"),
                )
                .await
                .unwrap();
            assert_eq!(*started.lock().unwrap(), ["Download FreeBSD"]);
            assert_eq!(out.message, "Started in the background: Download FreeBSD");
            assert_eq!(out.confirm, confirm);
            assert!(out.finish);
        }
    }

    #[tokio::test]
    async fn his_words_decide_not_the_models() {
        let (door, started) = door(handed(HANDED_BASE, false));
        let tool = BackgroundTool { door };
        let extra = Asked::new(1, "in the background, x", &[], &[]);
        for (asked, request, why) in [
            (Asked::default(), "x", "cannot be started from here"),
            (
                said("Download it here, not in the background"),
                "x",
                "did not ask",
            ),
            (
                said("At 7:06 tonight download the ISO in the background and tell me"),
                "x",
                "named a time",
            ),
            (
                said("Tonight get the ISO in the background and tell me"),
                "x",
                "named a time",
            ),
            (
                said("Tomorrow download the ISO in the background and tell me"),
                "x",
                "named a time",
            ),
            (said("summarize this page"), "x", "did not ask"),
            (
                said("every morning check the news in the background"),
                "x",
                "named a time",
            ),
            (extra, "x", "another one"),
            (said("do it in the background"), "  ", "empty"),
        ] {
            let e = tool
                .run_for(json!({ "request": request }), &asked)
                .await
                .unwrap_err()
                .to_string();
            assert!(e.contains(why), "{e}");
        }
        assert!(tool.run(json!({"request": "x"})).await.is_err());
        assert!(started.lock().unwrap().is_empty());
    }

    /// The task's text is the model's: what he allowed comes from his words,
    /// also through our question, and goes with the task.
    #[tokio::test]
    async fn his_consent_to_a_download_goes_with_the_task() {
        let question = |words: &str| {
            let now = std::time::Instant::now();
            let before = [cc_core::session::Exchange::answered(
                vec![words.into()],
                "Do you mean FreeBSD?",
                now,
                now,
            )];
            Asked::new(0, "yes", &[], &before)
        };
        for (asked, download) in [
            (said("download the BSD ISO in the background"), true),
            (question("download the BSD ISO in the background"), true),
            (said("look up the BSD ISO in the background"), false),
            (question("find the BSD ISO in the background"), false),
            (said("download AnyDesk in the background"), false),
        ] {
            let (door, given) = (BackgroundDoor::default(), Arc::new(Mutex::new(Vec::new())));
            let g = given.clone();
            door.connect(Arc::new(move |_, consent| {
                g.lock().unwrap().push(consent.download);
                handed(HANDED_BASE, false)
            }));
            let request = json!({"request": "Download the FreeBSD ISO, as the user asked"});
            BackgroundTool { door }
                .run_for(request, &asked)
                .await
                .unwrap();
            assert_eq!(*given.lock().unwrap(), [download], "{asked:?}");
        }
    }

    #[tokio::test]
    async fn says_when_nothing_can_start() {
        let asked = said("do it in the background");
        let none = BackgroundTool {
            door: BackgroundDoor::default(),
        };
        let run = |t: BackgroundTool| {
            let asked = asked.clone();
            async move {
                t.run_for(json!({"request": "x"}), &asked)
                    .await
                    .unwrap_err()
                    .to_string()
            }
        };
        assert!(run(none).await.contains("here yourself"));
        let (full, _) = door(None);
        assert!(
            run(BackgroundTool { door: full })
                .await
                .contains("too much")
        );
    }
}
