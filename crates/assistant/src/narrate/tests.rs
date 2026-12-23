//! The narrator's lines for tools, multi-step tasks and background work.

use super::*;
use cc_core::workers::BACKGROUND_BASE;
use serde_json::json;

#[test]
fn scheduling_is_confirmed_and_scheduled_tasks_start_quietly() {
    let whole = "I'll do this today at 3 PM: find the ISO at https://a.example, then verify it";
    let out = |confirm| AgentEvent::ToolOutput {
        worker: 0,
        name: "schedule".into(),
        message: whole.into(),
        files: vec![],
        confirm,
    };
    let line = "Okay, I'll find the ISO today at 3 PM.";
    assert_eq!(
        confirmation(&out(Confirm::Say(line.into()))).as_deref(),
        Some(line)
    );
    // The message itself is never spoken (this asserted that it was before).
    assert!(confirmation(&out(Confirm::Model)).is_none());
    let name = "Okay, I'll remind you today at 3 PM: Call Dr. J. Lee.";
    assert_eq!(
        confirmation(&out(Confirm::Say(name.into()))).as_deref(),
        Some(name)
    );
    // Whatever a tool gives, one short sentence is said.
    let long = confirmation(&out(Confirm::Say(whole.repeat(3)))).unwrap();
    assert!(long.split_whitespace().count() <= MAX_WORDS, "{long}");
    assert!(!long.contains("https"), "{long}");
    let started = |worker| AgentEvent::Started {
        worker,
        prompt: "x".into(),
    };
    let mut n = Narrator::default();
    assert!(n.line(&started(BACKGROUND_BASE)).is_some());
    assert!(n.line(&started(cc_core::workers::SCHEDULED_BASE)).is_none());
    // The tool that started it said so, perhaps while another one ran.
    assert!(n.line(&started(cc_core::workers::HANDED_BASE)).is_none());
}

#[test]
fn a_say_before_a_tool_the_app_confirms_is_not_spoken() {
    for (name, args) in [
        ("background", json!({"request": "x"})),
        ("schedule", json!({"op": "add"})),
        ("schedule", json!({"op": "cancel", "id": 1})),
    ] {
        let mut n = Narrator::default();
        n.line(&start(0));
        let step = with_say(tool(0, name, args), "I'll download FreeBSD.");
        assert!(n.line(&step).is_none(), "{name}");
    }
    let list = with_say(tool(0, "schedule", json!({"op": "list"})), "Looking.");
    assert_eq!(Narrator::default().line(&list).as_deref(), Some("Looking."));
}

#[test]
fn what_the_app_confirmed_needs_no_other_word() {
    {
        let confirm = Confirm::Say("Okay.".into());
        let mut n = Narrator::default();
        n.line(&start(0));
        assert!(n.line(&tool(0, "schedule", json!({"op": "add"}))).is_none());
        let out = AgentEvent::ToolOutput {
            worker: 0,
            name: "schedule".into(),
            message: "m".into(),
            files: vec![],
            confirm,
        };
        assert!(n.line(&out).is_none());
        assert!(n.line(&reply("")).is_none(), "no \"say it another way\"");
    }
}

#[test]
fn a_long_say_is_cut() {
    let say = "I'm going to look for the latest stable production release on the official site and \
               then download it from https://a.example/x.iso to ~/Downloads and verify its checksum. \
               After that I will report.";
    for e in [
        with_say(tool(0, "web_search", json!({})), say),
        step(ActionKind::Click, Some(say)),
    ] {
        let line = Narrator::default().line(&e).unwrap();
        assert!(line.split_whitespace().count() <= 20, "{line}");
        assert!(!line.contains("https") && !line.contains('~'), "{line}");
    }
}

fn tool(worker: WorkerId, name: &str, args: serde_json::Value) -> AgentEvent {
    AgentEvent::Planned {
        worker,
        action: Action {
            action: ActionKind::Tool,
            name: Some(name.into()),
            args: Some(args),
            ..Action::default()
        },
        at: None,
        plan: cc_core::StepPlan::Runs,
    }
}

fn step(kind: ActionKind, say: Option<&str>) -> AgentEvent {
    AgentEvent::Planned {
        worker: 0,
        action: Action {
            action: kind,
            say: say.map(Into::into),
            ..Action::default()
        },
        at: None,
        plan: cc_core::StepPlan::Runs,
    }
}

fn with_say(mut e: AgentEvent, say: &str) -> AgentEvent {
    if let AgentEvent::Planned { action, .. } = &mut e {
        action.say = Some(say.into());
    }
    e
}

fn start(worker: WorkerId) -> AgentEvent {
    AgentEvent::Started {
        worker,
        prompt: "x".into(),
    }
}

fn reply(text: &str) -> AgentEvent {
    AgentEvent::Reply {
        worker: 0,
        text: text.into(),
    }
}

#[test]
fn web_search_says_what_it_looks_up() {
    let mut n = Narrator::default();
    let line = n.line(&tool(0, "web_search", json!({"query": "linux news today"})));
    assert_eq!(
        line.as_deref(),
        Some("Searching the web for linux news today.")
    );
}

#[test]
fn the_models_own_words_replace_the_fallback() {
    let mut n = Narrator::default();
    let search = with_say(
        tool(0, "web_search", json!({"query": "weather tomorrow"})),
        "Checking tomorrow's weather.",
    );
    assert_eq!(
        n.line(&search).as_deref(),
        Some("Checking tomorrow's weather.")
    );
    // The same tool again this turn: nothing, not even the fallback.
    assert!(
        n.line(&tool(0, "web_search", json!({"query": "b"})))
            .is_none()
    );
}

#[test]
fn long_queries_are_cut_short() {
    let q = "one two three four five six seven eight nine ten eleven twelve";
    let line = Narrator::default()
        .line(&tool(0, "web_search", json!({ "query": q })))
        .unwrap();
    assert!(
        line.ends_with("ten….") && !line.contains("eleven"),
        "{line}"
    );
}

#[test]
fn invisible_tools_are_narrated_visible_ones_are_not() {
    let mut n = Narrator::default();
    assert!(n.line(&tool(0, "find_files", json!({}))).is_some());
    assert!(n.line(&tool(0, "draft_email", json!({}))).is_some());
    assert!(n.line(&tool(0, "some_new_tool", json!({}))).is_some());
    assert!(
        n.line(&tool(0, "open_app", json!({"name": "files"})))
            .is_none()
    );
    assert!(n.line(&tool(0, "calculator", json!({}))).is_none());
    assert!(n.line(&step(ActionKind::Click, None)).is_none());
}

#[test]
fn each_tool_speaks_once_per_turn() {
    let mut n = Narrator::default();
    let search = tool(0, "web_search", json!({"query": "a"}));
    assert!(n.line(&search).is_some());
    assert!(n.line(&search).is_none());
    // Another worker is a separate conversation.
    assert!(
        n.line(&tool(1, "web_search", json!({"query": "a"})))
            .is_some()
    );
    n.line(&AgentEvent::Finished { worker: 0 });
    assert!(n.line(&search).is_some());
}

#[test]
fn a_multi_step_task_announces_once_and_wraps_up() {
    let mut n = Narrator::default();
    n.line(&start(0));
    let first = step(ActionKind::Click, Some("I'll add that to your notes file."));
    assert_eq!(
        n.line(&first).as_deref(),
        Some("I'll add that to your notes file.")
    );
    // Later steps' lines are dropped: one summary, not a running commentary.
    assert!(
        n.line(&step(ActionKind::Type, Some("Typing it in.")))
            .is_none()
    );
    assert!(n.line(&step(ActionKind::Key, None)).is_none());
    // The model forgot its wrap-up: "All done." fills in.
    assert_eq!(n.line(&reply("")).as_deref(), Some("All done."));
}

#[test]
fn an_empty_answer_is_never_silence() {
    // Regression (2026-12-21): a correction answered with `done ""` said nothing.
    let mut n = Narrator::default();
    n.line(&start(0));
    assert!(n.line(&reply("")).unwrap().contains("say it another way"));
}

#[test]
fn a_wrap_up_from_the_model_is_not_doubled() {
    let mut n = Narrator::default();
    n.line(&start(0));
    n.line(&step(ActionKind::Click, Some("I'll save that for you.")));
    assert!(n.line(&reply("All done, it's saved.")).is_none());
}

#[test]
fn a_single_visible_step_stays_silent() {
    let mut n = Narrator::default();
    n.line(&start(0));
    assert!(n.line(&step(ActionKind::Key, None)).is_none());
    assert!(n.line(&reply("")).is_none());
}

#[test]
fn a_lookup_alone_needs_no_wrap_up() {
    let mut n = Narrator::default();
    n.line(&start(0));
    n.line(&tool(0, "web_search", json!({"query": "a"})));
    assert!(n.line(&reply("")).is_none());
}

#[test]
fn background_tasks_announce_the_start_and_failures_only() {
    let mut n = Narrator::default();
    let worker = BACKGROUND_BASE + 1;
    assert!(n.line(&start(worker)).unwrap().contains("background"));
    assert!(
        n.line(&tool(worker, "web_search", json!({"query": "x"})))
            .is_none()
    );
    let failed = AgentEvent::Error {
        worker,
        message: "model: request timed out after 60 s. Retry later".into(),
    };
    // One short plain sentence (B2): the error's own words are technical
    // ("model: request timed out"); they are in the panel.
    assert_eq!(n.line(&failed).as_deref(), Some(BACKGROUND_FAILED));
    let stopped = AgentEvent::Error {
        worker,
        message: CoreError::Cancelled.to_string(),
    };
    assert!(n.line(&stopped).is_none());
    assert!(n.line(&start(0)).is_none());
}

fn refused(mut e: AgentEvent) -> AgentEvent {
    if let AgentEvent::Planned { plan, .. } = &mut e {
        *plan = cc_core::StepPlan::Refused;
    }
    e
}

#[test]
fn a_refused_step_is_never_announced() {
    // The screen cannot be seen (or a secret would be typed): the step will not
    // run, so "Opening your email." must not be said as if it did.
    let mut n = Narrator::with_steps();
    n.line(&start(0));
    let click = refused(step(ActionKind::Click, Some("Opening your email.")));
    assert!(n.line(&click).is_none());
    let open = refused(with_say(
        tool(0, "open_app", json!({"name": "Mail"})),
        "Opening Mail.",
    ));
    assert!(n.line(&open).is_none());
    let search = refused(tool(0, "web_search", json!({"query": "a"})));
    assert!(n.line(&search).is_none());
    // Nothing ran: an empty answer still asks to say it another way.
    assert!(n.line(&reply("")).unwrap().contains("say it another way"));
    // A step that runs after them still has its say.
    let next = step(ActionKind::Click, Some("I'll open it."));
    assert_eq!(n.line(&next).as_deref(), Some("I'll open it."));
}

#[test]
fn a_background_start_is_said_by_default_and_under_the_eyes_free_profile() {
    // The session speaks the narrator's line when `voice.narrate` and
    // `background.announce` are on (`session::events`): both are, in the
    // default config and under the profile.
    for cfg in [
        cc_core::config::Config::default(),
        cc_core::config::parse("profile = \"eyes_free\"").unwrap(),
    ] {
        assert!(cfg.voice.narrate && cfg.background.announce);
        let mut n = if cfg.voice.narrate_steps {
            Narrator::with_steps()
        } else {
            Narrator::default()
        };
        let started = AgentEvent::Started {
            worker: BACKGROUND_BASE,
            prompt: "download the iso".into(),
        };
        let line = n.line(&started).unwrap();
        assert_eq!(line, "Okay, I'm working on that in the background.");
        assert!(!line.contains("iso"), "never his words");
    }
}
