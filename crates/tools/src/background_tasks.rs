//! `background_tasks`: list the tasks that run in the background, and stop one
//! when the user asked for that. So the assistant he talks to never needs the
//! app's own pill, cards or panel for it (the owner's report, 2026-12-24).
//!
//! Stopping is only ever at HIS word ([`Asked::asks_to_stop`]): a page, a tool
//! or the model's own idea ends nothing. A task cannot stop another.

use async_trait::async_trait;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::workers::{Asked, BackgroundDoor, BackgroundTask};
use cc_core::{CoreError, Result};

pub use cc_core::workers::BACKGROUND_TASKS_TOOL;

/// Longest request shown in the list, in characters.
const MAX_SHOWN: usize = 200;

fn refuse(why: impl Into<String>) -> CoreError {
    CoreError::tool(BACKGROUND_TASKS_TOOL, why)
}

fn answer(message: String) -> ToolOutput {
    ToolOutput {
        message,
        ..ToolOutput::default()
    }
}

/// `task`'s request on one line.
fn shown(task: &BackgroundTask) -> String {
    let line = task.request.split_whitespace().collect::<Vec<_>>();
    line.join(" ").chars().take(MAX_SHOWN).collect()
}

/// The tasks, each with a number that stays its own while others come and end.
fn list(tasks: &[BackgroundTask]) -> String {
    if tasks.is_empty() {
        return "No background task is running.".into();
    }
    let line = |t: &BackgroundTask| {
        let state = if t.waits { "waiting" } else { "running" };
        format!("task {} ({state}): {}", t.worker, shown(t))
    };
    let lines: Vec<String> = tasks.iter().map(line).collect();
    lines.join("\n")
}

/// The task `args` names; the only one without a number.
fn pick(tasks: &[BackgroundTask], args: &serde_json::Value) -> Result<BackgroundTask> {
    let which = &args["task"];
    let found = match (tasks, which.as_u64()) {
        ([], _) => return Err(refuse("no background task is running")),
        ([only], None) if which.is_null() => Some(only),
        (_, Some(n)) => tasks.iter().find(|t| t.worker as u64 == n),
        _ => None,
    };
    found.cloned().ok_or_else(|| {
        refuse(format!(
            "no such task: say which one with its number from this list in \"task\"; ask the \
             user if you cannot tell:\n{}",
            list(tasks)
        ))
    })
}

/// The tool. Registered for the assistant he talks to, never for a background
/// task's agent.
///
/// Args: `{"action":"list"}` gives each task's number, the running one first;
/// `{"action":"stop","task":<number>}` ends that one (`task` may be left out
/// when there is only one). Neither ends the turn.
pub struct BackgroundTasksTool {
    pub door: BackgroundDoor,
}

#[async_trait]
impl Tool for BackgroundTasksTool {
    fn name(&self) -> &'static str {
        BACKGROUND_TASKS_TOOL
    }
    fn usage(&self) -> &'static str {
        r#"see the tasks running in the background, or stop one, only when the user asked to stop or cancel it in this request. args: {"action":"list"} gives each one its number, or {"action":"stop","task":<that number>}. Never use the pill, a card or the panel for it. It does not end your turn: afterwards tell the user in a few words what you stopped."#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        self.run_for(args, &Asked::default()).await
    }
    async fn run_for(&self, args: serde_json::Value, asked: &Asked) -> Result<ToolOutput> {
        if !self.door.sees_tasks() {
            return Err(refuse(
                "the background tasks cannot be seen or stopped from here; the running app may have some",
            ));
        }
        let tasks = self.door.tasks();
        match args["action"].as_str() {
            Some("list") => return Ok(answer(list(&tasks))),
            Some("stop") => {}
            _ => return Err(refuse("\"action\" is \"list\" or \"stop\"")),
        }
        let task = pick(&tasks, &args)?;
        let others: Vec<&str> = tasks
            .iter()
            .filter(|t| t.worker != task.worker)
            .map(|t| t.request.as_str())
            .collect();
        if !asked.asks_to_stop(&task.request, &others) {
            if asked.asks_to_stop(&task.request, &[]) {
                return Err(refuse(format!(
                    "the user's words fit another task as well or better, so it goes on; ask \
                     them which one they mean, by what it does:\n{}",
                    list(&tasks)
                )));
            }
            return Err(refuse(
                "the user did not ask to stop this task, so it goes on; if they may want that, \
                 tell them they can say \"stop the background task\"",
            ));
        }
        if !self.door.stop_task(task.worker) {
            return Err(refuse("that task has just ended by itself"));
        }
        Ok(answer(format!("Stopped: {}", shown(&task))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::event::WorkerId;
    use cc_core::workers::{BackgroundTask, HANDED_BASE};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    const ISO: &str = "download the free BSD ISO";
    const FLIGHT: &str = "find a flight to Denver";

    type Stopped = Arc<Mutex<Vec<WorkerId>>>;

    /// The tool with `requests` as the tasks (the first one runs), numbered
    /// from [`HANDED_BASE`], and what it stopped.
    fn tool(requests: &[&str]) -> (BackgroundTasksTool, Stopped) {
        let (door, stopped) = (BackgroundDoor::default(), Stopped::default());
        let tasks: Vec<BackgroundTask> = requests
            .iter()
            .enumerate()
            .map(|(i, request)| BackgroundTask {
                worker: HANDED_BASE + i,
                request: request.to_string(),
                waits: i > 0,
            })
            .collect();
        let s = stopped.clone();
        door.connect_tasks(
            Arc::new(move || tasks.clone()),
            Arc::new(move |worker| {
                s.lock().unwrap().push(worker);
                true
            }),
        );
        (BackgroundTasksTool { door }, stopped)
    }

    fn said(words: &str) -> Asked {
        Asked::new(0, words, &[], &[])
    }

    #[tokio::test]
    async fn anyone_he_talks_to_may_list_them() {
        let (t, stopped) = tool(&[ISO, FLIGHT]);
        let asked = said("what are you doing in the background?");
        let out = t.run_for(json!({"action": "list"}), &asked).await.unwrap();
        let lines: Vec<&str> = out.message.lines().collect();
        let line = |n: &str, request: &str, state: &str| {
            let of = |l: &&&str| l.contains(n) && l.contains(request) && l.contains(state);
            assert!(lines.iter().find(of).is_some(), "{n} {request}: {lines:?}");
        };
        line(&HANDED_BASE.to_string(), ISO, "running");
        line(&(HANDED_BASE + 1).to_string(), FLIGHT, "waiting");
        assert!(!out.finish);
        assert!(stopped.lock().unwrap().is_empty());
        let (none, _) = tool(&[]);
        let out = none.run_for(json!({"action": "list"}), &asked).await;
        assert!(
            out.unwrap()
                .message
                .to_lowercase()
                .contains("no background task")
        );
    }

    #[tokio::test]
    async fn his_word_stops_the_one_named() {
        let (t, stopped) = tool(&[ISO, FLIGHT]);
        let asked = said("cancel the flight search in the background");
        let args = json!({"action": "stop", "task": HANDED_BASE + 1});
        let out = t.run_for(args, &asked).await.unwrap();
        assert_eq!(*stopped.lock().unwrap(), [HANDED_BASE + 1]);
        assert!(out.message.contains(FLIGHT), "{}", out.message);
        assert!(!out.finish, "he may have asked for more");
        // The only one needs no number.
        let (t, stopped) = tool(&[ISO]);
        let asked = said("stop the background task");
        t.run_for(json!({"action": "stop"}), &asked).await.unwrap();
        assert_eq!(*stopped.lock().unwrap(), [HANDED_BASE]);
    }

    #[tokio::test]
    async fn without_his_word_nothing_is_stopped() {
        let (t, stopped) = tool(&[ISO]);
        for asked in [
            Asked::default(),
            said("open my email"),
            said("what is the background task doing?"),
            said("stop the music"),
            said("don't stop the download"),
            Asked::new(1, "stop the background task", &[], &[]),
            Asked::new(HANDED_BASE, "stop the background task", &[], &[]),
        ] {
            let args = json!({"action": "stop", "task": HANDED_BASE});
            assert!(t.run_for(args, &asked).await.is_err(), "{asked:?}");
        }
        assert!(
            t.run(json!({"action": "stop", "task": HANDED_BASE}))
                .await
                .is_err()
        );
        assert!(stopped.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_task_it_cannot_tell_is_not_guessed() {
        let (t, stopped) = tool(&[ISO, FLIGHT]);
        let asked = said("stop the background task");
        for args in [
            json!({"action": "stop"}),
            json!({"action": "stop", "task": 0}),
            json!({"action": "stop", "task": 1}),
            json!({"action": "stop", "task": HANDED_BASE + 2}),
            json!({"action": "stop", "task": "the first"}),
            json!({"action": "pause", "task": HANDED_BASE}),
            json!({}),
        ] {
            assert!(t.run_for(args.clone(), &asked).await.is_err(), "{args}");
        }
        assert!(stopped.lock().unwrap().is_empty());
        let (none, _) = tool(&[]);
        let e = none.run_for(json!({"action": "stop"}), &asked).await;
        assert!(e.is_err(), "there is none to stop");
    }

    /// The model's wrong number, or one of a list that has changed since.
    #[tokio::test]
    async fn a_wrong_number_stops_no_other_task() {
        let (t, stopped) = tool(&[ISO, FLIGHT]);
        let asked = said("stop the download");
        let args = json!({"action": "stop", "task": HANDED_BASE + 1});
        assert!(t.run_for(args, &asked).await.is_err());
        // Two fit: he is asked which.
        let args = json!({"action": "stop", "task": HANDED_BASE});
        let which = said("stop the background task");
        let e = t.run_for(args.clone(), &which).await.unwrap_err();
        assert!(e.to_string().contains("which one"), "{e}");
        assert!(stopped.lock().unwrap().is_empty());
        t.run_for(args, &asked).await.unwrap();
        assert_eq!(*stopped.lock().unwrap(), [HANDED_BASE]);
        // The ISO's number, when only the flight search is left.
        let door = BackgroundDoor::default();
        let left = BackgroundTask {
            worker: HANDED_BASE + 1,
            request: FLIGHT.into(),
            waits: false,
        };
        door.connect_tasks(
            Arc::new(move || vec![left.clone()]),
            Arc::new(|_| panic!("nothing is stopped")),
        );
        let t = BackgroundTasksTool { door };
        for args in [
            json!({"action": "stop", "task": HANDED_BASE}),
            json!({"action": "stop", "task": 1}),
            json!({"action": "stop"}),
        ] {
            assert!(t.run_for(args.clone(), &asked).await.is_err(), "{args}");
        }
    }

    /// `ask` in a terminal cannot see the running app's tasks.
    #[tokio::test]
    async fn tasks_it_cannot_see_are_not_said_to_be_none() {
        let door = BackgroundDoor::default();
        let t = BackgroundTasksTool { door };
        for action in ["list", "stop"] {
            let asked = said("stop the background task");
            let e = t.run_for(json!({"action": action}), &asked).await;
            let e = e.unwrap_err().to_string();
            assert!(e.contains("cannot be seen"), "{e}");
            assert!(!e.to_lowercase().contains("no background task"), "{e}");
        }
    }

    #[test]
    fn the_model_is_told_that_only_he_stops_one() {
        let (t, _) = tool(&[]);
        assert_eq!(t.name(), "background_tasks");
        let usage = t.usage().to_lowercase();
        for part in [
            r#""action":"list""#,
            r#""action":"stop""#,
            "only when the user",
        ] {
            assert!(usage.contains(part), "no {part}: {usage}");
        }
    }
}
