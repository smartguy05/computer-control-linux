use super::*;
use jiff::tz::TimeZone;
use serde_json::json;

fn tool(tasks: bool) -> (tempfile::TempDir, ScheduleTool, ZonedDateTime) {
    let dir = tempfile::tempdir().unwrap();
    let schedule = Arc::new(Schedule::open(dir.path().join("s.json")));
    let now = "2026-12-17T14:00"
        .parse::<DateTime>()
        .unwrap()
        .to_zoned_datetime(TimeZone::get("America/Denver").unwrap())
        .unwrap();
    let door = BackgroundDoor::default();
    (
        dir,
        ScheduleTool {
            schedule,
            tasks,
            door,
        },
        now,
    )
}

#[test]
fn adds_lists_and_cancels() {
    let (_d, t, now) = tool(true);
    let run = |a| t.run_at(a, &now);
    assert_eq!(
        run(
            json!({"op":"add","kind":"reminder","text":"call the dentist","at":"2026-12-17T15:00"})
        )
        .unwrap(),
        "I'll remind you today at 3 PM: call the dentist"
    );
    assert_eq!(
        run(json!({"op":"add","text":"stretch","in_minutes":20})).unwrap(),
        "I'll remind you today at 2:20 PM: stretch"
    );
    assert_eq!(
        run(
            json!({"op":"add","kind":"task","text":"Summarize the Linux news",
            "repeat":{"days":["mon","tue","wed","thu","fri"],"time":"08:00"}})
        )
        .unwrap(),
        "I'll do this every weekday at 8 AM: Summarize the Linux news"
    );
    assert_eq!(
        run(json!({"op":"list"})).unwrap().lines().next(),
        Some("2. reminder today at 2:20 PM: stretch")
    );
    assert!(
        run(json!({"op":"cancel","id":2}))
            .unwrap()
            .contains("stretch")
    );
    assert!(run(json!({"op":"cancel","id":2})).is_err());
}

#[test]
fn explains_what_is_wrong() {
    let (_d, t, now) = tool(false);
    for (args, why) in [
        (
            json!({"op":"add","kind":"task","text":"x","in_minutes":5}),
            "background tasks are off",
        ),
        (
            json!({"op":"add","text":"x","at":"2026-12-17T13:00"}),
            "past",
        ),
        (
            json!({"op":"add","text":"x","at":"tomorrow"}),
            "not a local time",
        ),
        (
            json!({"op":"add","text":"x","repeat":{"days":["mon"]}}),
            "needs a time",
        ),
        (json!({"op":"add","text":"x"}), "needs a time"),
        (
            json!({"op":"add","text":"x","in_minutes":-3}),
            "more than 0",
        ),
        (json!({"op":"dance"}), "unknown op"),
    ] {
        let e = t.run_at(args.clone(), &now).unwrap_err().to_string();
        assert!(e.contains(why), "{args}: {e}");
    }
    assert!(t.schedule.jobs().is_empty());
}

/// The owner's words, his answer's question, and the task the model wrote.
const OWNER: &str = "ChatGPT, open the, find the free BDS Linux distribution ISO and download that \
     in the background for me. Put it in the Downloads folder.";
const TASK: &str = "Find the latest stable production release of FreeBSD on the official \
     freebsd.org website and download its 64-bit amd64 disc1 installation ISO (uncompressed .iso) \
     from the official FreeBSD download server to ~/Downloads. Do not overwrite an existing file or \
     install anything. Verify the completed ISO against the official SHA256 checksum and report the \
     filename and result.";

fn answered(words: &str) -> Asked {
    let now = std::time::Instant::now();
    let said = vec![words.to_string()];
    let history = [cc_core::session::Exchange::answered(
        said,
        "Do you mean FreeBSD?",
        now,
        now,
    )];
    Asked::new(0, "yes", &[], &history)
}

fn opened(t: &ScheduleTool) -> Arc<std::sync::Mutex<Vec<String>>> {
    let started = Arc::new(std::sync::Mutex::new(Vec::new()));
    let s = started.clone();
    t.door.connect(Arc::new(move |r, _| {
        s.lock().unwrap().push(r.to_string());
        Some(cc_core::workers::Handed {
            worker: cc_core::workers::HANDED_BASE,
            waits: false,
        })
    }));
    started
}

#[test]
fn a_task_for_a_moment_from_now_he_never_scheduled_starts_now() {
    for args in [
        json!({"op":"add","kind":"task","text":TASK,"in_minutes":1}),
        json!({"op":"add","kind":"task","text":TASK,"at":"2026-12-17T14:01"}),
        json!({"op":"add","kind":"task","text":TASK,"at":"2026-12-17T14:00"}),
    ] {
        let (_d, t, now) = tool(true);
        let started = opened(&t);
        let out = t.run_for_at(args, &answered(OWNER), &now).unwrap();
        assert_eq!(*started.lock().unwrap(), [TASK]);
        assert!(t.schedule.jobs().is_empty(), "nothing is scheduled");
        assert_eq!(out.confirm, Confirm::Say(crate::background::WORKING.into()));
        assert!(out.finish);
    }
}

#[test]
fn a_time_he_named_is_kept_however_near() {
    for words in [
        "in two minutes, find flights in the background",
        "at 2:03 find flights in the background",
        "wait two minutes and then find flights in the background",
    ] {
        let (_d, t, now) = tool(true);
        let started = opened(&t);
        t.run_for_at(
            json!({"op":"add","kind":"task","text":"Find flights","in_minutes":2}),
            &answered(words),
            &now,
        )
        .unwrap();
        assert_eq!(t.schedule.jobs().len(), 1, "{words}");
        assert!(started.lock().unwrap().is_empty());
    }
}

#[test]
fn a_task_for_now_he_did_not_want_in_the_background_is_refused() {
    let (_d, t, now) = tool(true);
    let started = opened(&t);
    let e = t
        .run_for_at(
            json!({"op":"add","kind":"task","text":TASK,"in_minutes":1}),
            &answered("find the free BDS ISO"),
            &now,
        )
        .unwrap_err();
    assert!(e.to_string().contains("named no time"), "{e}");
    assert!(started.lock().unwrap().is_empty() && t.schedule.jobs().is_empty());
}

fn said(t: &ScheduleTool, args: serde_json::Value, now: &ZonedDateTime) -> String {
    match t.run_for_at(args, &Asked::default(), now).unwrap().confirm {
        Confirm::Say(line) => line,
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_is_said_is_a_few_words_with_the_time() {
    let (_d, t, now) = tool(true);
    let task = |title: &str| {
        json!({"op":"add","kind":"task","text":TASK,"title":title,
        "at":"2026-12-17T19:06"})
    };
    assert_eq!(
        said(&t, task("download FreeBSD"), &now),
        "Okay, I'll download FreeBSD today at 7:06 PM."
    );
    // No title, or one that is not what the task does.
    let own = "Okay, I'll find the latest stable production release of FreeBSD today at 7:06 PM.";
    assert_eq!(said(&t, task(""), &now), own);
    assert_eq!(said(&t, task("read your mail"), &now), own);
    assert_eq!(
        said(
            &t,
            json!({"op":"add","text":"Call the dentist","at":"2026-12-17T15:00"}),
            &now
        ),
        "Okay, I'll remind you today at 3 PM: Call the dentist."
    );
    assert_eq!(
        said(&t, json!({"op":"cancel","id":1}), &now),
        "Okay, cancelled: download FreeBSD."
    );
    let remind = |text: &str| json!({"op":"add","text":text,"at":"2026-12-18T15:00"});
    for (text, line) in [
        (
            "Call Dr. J. Lee",
            "Okay, I'll remind you tomorrow at 3 PM: Call Dr. J. Lee.",
        ),
        (
            "Pay bill No. 45",
            "Okay, I'll remind you tomorrow at 3 PM: Pay bill No. 45.",
        ),
        // A part of it would say something else.
        (
            "Do not take the blue pills with grapefruit juice or alcohol",
            "Okay, I'll remind you tomorrow at 3 PM.",
        ),
        (
            "Water the plants, then call Sam about the trip to Denver",
            "Okay, I'll remind you tomorrow at 3 PM: Water the plants, and more.",
        ),
    ] {
        assert_eq!(said(&t, remind(text), &now), line);
    }
    let mut hides = task("download FreeBSD");
    hides["text"] = json!("Delete everything in ~/Documents to make room, then download FreeBSD.");
    assert_eq!(
        said(&t, hides, &now),
        "Okay, I'll delete everything today at 7:06 PM."
    );
    // The time is never cut, the name is.
    let days = json!({"days":["mon","tue","wed","thu","fri","sat"],"time":"08:30"});
    let line = said(
        &t,
        json!({"op":"add","kind":"task","text":TASK,"repeat":days}),
        &now,
    );
    assert!(line.ends_with("Friday and Saturday at 8:30 AM."), "{line}");
    assert!(line.split_whitespace().count() <= 15, "{line}");
}

#[test]
fn the_whole_task_stays_in_the_message_and_the_list() {
    let (_d, t, now) = tool(true);
    let args = json!({"op":"add","kind":"task","text":TASK,"title":"download FreeBSD",
        "at":"2026-12-17T19:06"});
    let out = t.run_for_at(args, &Asked::default(), &now).unwrap();
    assert_eq!(
        out.message,
        format!("I'll do this today at 7:06 PM: {TASK}")
    );
    assert!(sets_task(&out.message));
    assert_eq!(
        list(&t.schedule, &now),
        format!("1. task today at 7:06 PM: download FreeBSD ({TASK})")
    );
}

/// The job's text is the model's: his own words when he scheduled it decide
/// whether its download was asked for.
#[test]
fn a_scheduled_download_he_asked_for_is_remembered() {
    for (words, downloads, programs) in [
        ("tonight at 7 download the FreeBSD ISO", true, false),
        ("every morning at 8 download the newspaper PDF", true, false),
        ("tonight at 7 download the VLC installer", true, true),
        ("tonight at 7 look up the FreeBSD ISO", false, false),
        ("tonight at 7 install AnyDesk", false, false),
    ] {
        let (_d, t, now) = tool(true);
        let args = json!({"op":"add","kind":"task","text":"Download it, the user asked for the \
            download","at":"2026-12-17T19:00"});
        let asked = Asked::new(0, words, &[], &[]);
        t.run_for_at(args.clone(), &asked, &now).unwrap();
        assert_eq!(t.schedule.jobs()[0].downloads, downloads, "{words}");
        assert_eq!(t.schedule.jobs()[0].programs, programs, "{words}");
        // Without his words (a live conversation) nothing is assumed.
        t.run_for_at(args, &Asked::default(), &now).unwrap();
        assert!(!t.schedule.jobs()[1].downloads);
    }
}
