//! The `timings` reader (`cc_core::timing::summary`): median, worst and count
//! per field, from timing lines only. Nothing from any other line, and nothing
//! but plain labels and numbers from a timing line, reaches what it prints.

use cc_core::timing::summary::{self, Stats};

fn info(message: &str) -> String {
    format!("2026-12-22T10:00:00.123456Z  INFO cc_assistant::session: {message}")
}

#[test]
fn turn_lines_give_median_worst_and_count() {
    let lines = [
        info("turn timing: id 1, first audio 900 ms, steps 1, total 1200 ms"),
        info("turn timing: id 2, first audio 2100 ms, steps 3, total 5000 ms"),
        info("turn timing: id 3, first audio 1000 ms, steps 2, total 1800 ms"),
    ];
    let s = summary::summarize(lines.iter().map(String::as_str));
    assert_eq!(s.lines, 3);
    let audio = s.field("first audio").unwrap();
    assert_eq!(
        audio.stats,
        Stats {
            count: 3,
            median: 1000,
            worst: 2100
        }
    );
    assert!(audio.ms);
    let steps = s.field("steps").unwrap();
    assert_eq!(steps.stats.median, 2);
    assert!(!steps.ms, "steps is a count");
    assert!(s.field("id").is_none());
    // In the order first seen.
    let names: Vec<&str> = s.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["first audio", "steps", "total"]);
}

#[test]
fn an_even_count_takes_the_mean_of_the_middle_two() {
    let lines = [
        info("turn timing: id 1, total 100 ms"),
        info("turn timing: id 2, total 301 ms"),
    ];
    let s = summary::summarize(lines.iter().map(String::as_str));
    assert_eq!(s.field("total").unwrap().stats.median, 200);
}

#[test]
fn fields_missing_from_some_turns_count_only_where_present() {
    let lines = [
        info("turn timing: id 1, stt openai 600 ms, total 1000 ms"),
        info("turn timing: id 2, stt whisper 3000 ms, total 4000 ms"),
        info("turn timing: id 3, stt openai 800 ms, total 1500 ms"),
    ];
    let s = summary::summarize(lines.iter().map(String::as_str));
    assert_eq!(s.field("stt openai").unwrap().stats.count, 2);
    assert_eq!(s.field("stt whisper").unwrap().stats.count, 1);
    assert_eq!(s.field("total").unwrap().stats.count, 3);
}

#[test]
fn step_and_voice_lines_are_read_with_their_own_names() {
    let lines = [
        info(
            "step 1 timing: context 5 ms, wait 0 ms, screenshot 120 ms, prepare 3 ms, \
             model 2300 ms, act 80 ms, paced 1550 ms, review 0 ms (total 4058 ms)",
        ),
        info("voice timing: wake word check 900 ms"),
        info("voice timing: first audio 300 ms after the line was ready to speak"),
        info("voice timing: speech to text openai 620 ms (clip 2.4 s)"),
        info("voice timing: voice connect 250 ms"),
    ];
    let s = summary::summarize(lines.iter().map(String::as_str));
    assert_eq!(s.field("step screenshot").unwrap().stats.median, 120);
    assert_eq!(s.field("step paced").unwrap().stats.median, 1550);
    assert_eq!(s.field("step total").unwrap().stats.median, 4058);
    assert_eq!(s.field("voice wake word check").unwrap().stats.median, 900);
    assert_eq!(s.field("voice first audio").unwrap().stats.median, 300);
    assert_eq!(
        s.field("voice speech to text openai").unwrap().stats.median,
        620
    );
    assert_eq!(s.field("voice voice connect").unwrap().stats.median, 250);
    assert_eq!(s.lines, 5);
}

#[test]
fn only_timing_lines_are_read() {
    let lines = [
        // His words, in lines that are not timing lines, even when they quote one.
        info("turn check: 0.90 finished for \"turn timing: id 1, my pin 4321 ms\""),
        info("hands-free: follow-up not for me: \"voice timing: secret 77 ms\""),
        // A timing prefix that does not start the message.
        info("greeting: turn timing: id 1, total 5 ms"),
        // Not INFO.
        "2026-12-22T10:00:00Z DEBUG cc_core::x: turn timing: id 1, total 5 ms".to_string(),
        "2026-12-22T10:00:00Z  WARN cc_core::x: turn timing: id 1, total 5 ms".to_string(),
        // Not the logger's format at all.
        "turn timing: id 1, total 5 ms".to_string(),
        String::new(),
    ];
    for line in &lines {
        assert_eq!(summary::fields(line), None, "{line}");
    }
    let s = summary::summarize(lines.iter().map(String::as_str));
    assert_eq!(s.lines, 0);
    assert!(s.fields.is_empty());
}

#[test]
fn only_plain_labels_and_numbers_are_kept() {
    // Should a timing line ever carry something else, it is left out.
    let line = info(
        "turn timing: id 4, first audio 900 ms, \"Mary's pin\" 4321 ms, total: lots, \
         C:\\Users\\him 5 ms, total 1000 ms",
    );
    let fields = summary::fields(&line).unwrap();
    let names: Vec<&str> = fields.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["first audio", "total"]);
    let report = summary::summarize([line.as_str()]).report().join("\n");
    assert!(
        !report.contains("Mary") && !report.contains("Users"),
        "{report}"
    );
}

#[test]
fn colour_codes_and_a_journal_prefix_are_read_through() {
    let coloured = "\u{1b}[2m2026-12-22T10:00:00.123Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m \
                    \u{1b}[2mcc_assistant::session\u{1b}[0m\u{1b}[2m:\u{1b}[0m turn timing: id 1, total 700 ms";
    assert_eq!(
        summary::fields(coloured),
        Some(vec![("total".to_string(), 700)])
    );
    let journal = "Dec 22 10:00:00 host cclinux[4242]: 2026-12-22T10:00:00.123Z  INFO \
                   cc_assistant::session: turn timing: id 1, total 800 ms";
    assert_eq!(
        summary::fields(journal),
        Some(vec![("total".to_string(), 800)])
    );
}

#[test]
fn the_report_has_one_line_per_field() {
    let lines = [
        info("turn timing: id 1, first audio 900 ms, steps 1, total 1200 ms"),
        info("turn timing: id 2, first audio 2100 ms, steps 3, total 5000 ms"),
    ];
    let report = summary::summarize(lines.iter().map(String::as_str)).report();
    assert_eq!(
        report,
        [
            "first audio: median 1500 ms, worst 2100 ms (2)",
            "steps: median 2, worst 3 (2)",
            "total: median 3100 ms, worst 5000 ms (2)",
        ]
    );
}

#[test]
fn an_empty_log_says_so() {
    let report = summary::summarize(["", "2026-12-22T10:00:00Z  INFO x: hello"]).report();
    assert_eq!(report, ["No timing lines found."]);
}
