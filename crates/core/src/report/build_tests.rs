//! The report builder: title, labels, what the body holds, redaction of planted
//! secrets and hidden apps, and the size limit.

use super::build::*;
use super::trouble::{Reason, Trouble};
use crate::config::Config;
use jiff::Timestamp;
use jiff::tz::{TimeZone, offset};

const KEY: &str = "sk-ant-api03-Zx9Qw8Er7Ty6Ui5Op4As3Df2Gh1Jk0Lz";
const GH_TOKEN: &str = "ghp_A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8";
const CARD: &str = "4111 1111 1111 1111";
const ID: &str = "123-45-6789";
const TYPED: &str = "hunter2-my-password";

fn time() -> jiff::ZonedDateTime {
    Timestamp::from_second(1_800_000_000)
        .unwrap()
        .to_zoned_datetime(TimeZone::fixed(offset(1)))
}

fn facts() -> Facts {
    Facts {
        reporter: "Grandpa".into(),
        email: "grandpa@example.com".into(),
        machine: "living-room-pc".into(),
        app: "cclinux".into(),
        version: "0.1.0".into(),
        os: "linux".into(),
        time: time(),
        reason: Reason::SameFailure(Trouble::StepLimit),
        note: String::new(),
        turns: vec![
            TurnFacts {
                said: "open my email and find the letter from the bank".into(),
                ok: false,
                failure: Some("(Couldn't finish: it used all 20 steps.)".into()),
                steps: vec!["open_app Thunderbird".into(), "click Inbox".into()],
            },
            TurnFacts {
                said: "what time is it".into(),
                ok: true,
                failure: None,
                steps: vec![],
            },
        ],
        provider: "anthropic".into(),
        model: "some-model".into(),
        flags: vec![("voice.mode".into(), "pipeline".into())],
        log: Some(vec![
            "INFO started".into(),
            "WARN the model was slow".into(),
        ]),
        hidden: vec![],
    }
}

#[test]
fn the_title_names_the_reporter_the_reason_and_the_request() {
    let r = build(&facts());
    let reason = Reason::SameFailure(Trouble::StepLimit).short();
    assert!(
        r.title
            .starts_with(&format!("[Grandpa] {reason}: open my email")),
        "{}",
        r.title
    );
    assert!(r.title.chars().count() <= 100, "{}", r.title);
    // Cut at a word, not in the middle of one.
    let mut long = facts();
    long.turns[0].said = "please open the website of the bank and look for the statement \
                          from last month and then print it twice"
        .into();
    long.turns.truncate(1);
    let t = build(&long).title;
    assert!(t.chars().count() <= 100, "{t}");
    let last = t.trim_end_matches('…').split_whitespace().last().unwrap();
    assert!(
        long.turns[0].said.split_whitespace().any(|w| w == last),
        "{t}"
    );
}

#[test]
fn labels_carry_the_reporter_the_marker_and_the_version() {
    let r = build(&facts());
    assert_eq!(r.labels, ["reporter: Grandpa", AUTO_LABEL, "v0.1.0"]);
    assert_eq!(r.reporter_label(), Some("reporter: Grandpa"));
    assert_eq!(reporter_label("Grandpa"), "reporter: Grandpa");
    let issue = r.issue();
    assert_eq!(
        (issue.title, issue.labels),
        (r.title.clone(), r.labels.clone())
    );
}

#[test]
fn without_a_reporter_name_the_machine_name_is_used() {
    let mut f = facts();
    f.reporter = String::new();
    let r = build(&f);
    assert!(r.title.starts_with("[living-room-pc] "), "{}", r.title);
    assert!(r.labels.contains(&"reporter: living-room-pc".to_string()));
}

#[test]
fn the_body_holds_what_the_helper_needs() {
    let r = build(&facts());
    for part in [
        "Grandpa",
        "grandpa@example.com",
        "living-room-pc",
        "cclinux",
        "0.1.0",
        "linux",
        "+01",
        &Reason::SameFailure(Trouble::StepLimit).plain(),
        "open my email and find the letter from the bank",
        "what time is it",
        "it used all 20 steps",
        "open_app Thunderbird",
        "click Inbox",
        "anthropic",
        "some-model",
        "voice.mode",
        "WARN the model was slow",
    ] {
        assert!(r.body.contains(part), "missing {part:?}:\n{}", r.body);
    }
    let mut f = facts();
    f.email = String::new();
    f.log = None;
    let r = build(&f);
    assert!(r.body.to_lowercase().contains("no log"), "{}", r.body);
}

#[test]
fn a_picture_is_linked_or_its_absence_explained() {
    let r = build(&facts());
    let link = "https://github.com/helper/files/blob/main/reports/x.jpg";
    let with = r.with_picture(Some(link), "reports/x.jpg");
    assert!(
        with.body.contains(&format!("]({link})")),
        "a plain link to the blob page:\n{}",
        with.body
    );
    assert!(
        !with.body.contains("!["),
        "not an image (the blob page is no image):\n{}",
        with.body
    );
    assert!(with.body.contains("`reports/x.jpg`"), "{}", with.body);
    assert!(
        with.body.contains(r.body.lines().next().unwrap()),
        "the rest is kept"
    );
    assert_eq!((&with.title, &with.labels), (&r.title, &r.labels));
    let without = r.with_picture(None, "reports/x.jpg");
    assert!(
        without.body.to_lowercase().contains("picture"),
        "{}",
        without.body
    );
    assert!(!without.body.contains("https://github.com/helper/files"));
}

#[test]
fn a_picture_link_never_carries_a_token() {
    let r = build(&facts());
    let with = r.with_picture(
        Some("https://github.com/helper/files/blob/main/reports/x.jpg?token=AABBCC#frag"),
        "reports/x.jpg",
    );
    assert!(!with.body.contains("AABBCC"), "{}", with.body);
    assert!(!with.body.contains('?'), "{}", with.body);
    assert!(
        with.body
            .contains("(https://github.com/helper/files/blob/main/reports/x.jpg)"),
        "{}",
        with.body
    );
}

#[test]
fn planted_secrets_and_hidden_apps_never_survive() {
    let mut f = facts();
    f.note = format!("my key is {KEY} and card {CARD}");
    f.turns[0].said = format!("pay with {CARD} and my id {ID}");
    f.turns[0].failure = Some(format!(
        "(Couldn't finish: tool `x` failed: bad token {GH_TOKEN}.) Last steps: \
         {{\"action\":\"type\",\"text\":\"{TYPED}\",\"x\":0.123}} -> ok"
    ));
    f.turns[0]
        .steps
        .push(format!("open https://bank.example/?t={KEY}"));
    f.turns[1].said = "switch to Signal and read the chat with Mum".into();
    f.hidden = vec!["Signal".into(), "KeePassXC".into()];
    f.log = Some(vec![
        format!("DEBUG Authorization: Bearer {GH_TOKEN}"),
        format!("INFO typed {CARD}"),
        "INFO focused window: Signal - Chat with Mum".into(),
        "INFO KeePassXC unlocked".into(),
        format!("INFO id {ID}"),
    ]);
    let r = build(&f);
    let all = format!("{}\n{}\n{}", r.title, r.body, r.labels.join("\n"));
    for secret in [
        KEY,
        GH_TOKEN,
        CARD,
        ID,
        TYPED,
        "0.123",
        "Signal",
        "KeePassXC",
    ] {
        assert!(!all.contains(secret), "{secret:?} survived:\n{all}");
    }
    assert!(
        !all.contains("Chat with Mum"),
        "a hidden app's title:\n{all}"
    );
    assert!(r.body.contains("it used all 20 steps") || r.body.contains("failed"));
}

#[test]
fn the_body_stays_under_the_limit_and_says_what_was_cut() {
    let mut f = facts();
    f.log = Some(
        (0..5_000)
            .map(|i| format!("INFO line {i} {}", "x".repeat(200)))
            .collect(),
    );
    f.turns[0].said = "word ".repeat(5_000);
    let r = build(&f);
    assert!(r.body.chars().count() <= MAX_BODY, "{}", r.body.len());
    assert!(r.body.contains("line 4999"), "the log's tail is kept");
    assert!(!r.body.contains("line 0 "), "the head is cut");
    assert!(r.body.to_lowercase().contains("cut"), "says so");
    assert!(r.body.contains(&f.reason.plain()));
}

#[test]
fn only_the_last_log_lines_go_in() {
    let mut f = facts();
    f.log = Some((0..300).map(|i| format!("INFO line {i};")).collect());
    let r = build(&f);
    assert!(r.body.contains("line 299;"));
    assert!(r.body.contains(&format!("line {};", 300 - LOG_LINES)));
    assert!(!r.body.contains(&format!("line {};", 300 - LOG_LINES - 1)));
}

#[test]
fn flags_show_settings_and_never_secrets() {
    let mut cfg = Config::default();
    cfg.report.reporter_email = "grandpa@example.com".into();
    cfg.model.endpoint = format!("https://proxy.example/?key={KEY}");
    let flags = flags(&cfg);
    let keys: Vec<&str> = flags.iter().map(|(k, _)| k.as_str()).collect();
    for k in [
        "model.provider",
        "voice.mode",
        "control.approve_by",
        "control.allow_actions",
    ] {
        assert!(keys.contains(&k), "{k} in {keys:?}");
    }
    let text = format!("{flags:?}");
    assert!(!text.contains(KEY), "{text}");
    assert!(!text.contains("grandpa@example.com"), "{text}");
}

#[test]
fn file_paths_and_addresses_never_name_the_user_or_the_file() {
    let mut f = facts();
    f.turns[0].said = "open my will".into();
    f.turns[0].steps = vec![
        "open /home/harold/Documents/Last Will - Harold Smith.pdf".into(),
        r"open C:\Users\Harold\Documents\Taxes 2025.xlsx".into(),
        "open Harold Smith - medical.docx".into(),
        "open https://bank.example.com/acct/987654?session=abc123".into(),
    ];
    f.turns[0].failure = Some(
        "(Couldn't finish: tool `open` failed: could not open \
         /home/harold/Documents/Last Will - Harold Smith.pdf: No such file.) Last steps: …"
            .into(),
    );
    f.turns[1].failure = Some(
        r"(Couldn't finish: tool `open` failed: C:\Users\Harold\Taxes.xlsx is locked.)".into(),
    );
    f.turns[1].ok = false;
    let r = build(&f);
    let all = format!("{}\n{}", r.title, r.body);
    for private in [
        "harold",
        "Harold",
        "Last Will",
        "Smith",
        "Taxes",
        "medical",
        "acct",
        "987654",
        "abc123",
    ] {
        assert!(!all.contains(private), "{private:?} survived:\n{all}");
    }
    for kept in [
        "open ~/…/*.pdf",
        r"open ~\…\*.xlsx",
        "open *.docx",
        "open https://bank.example.com/…",
        "could not open ~/…/*.pdf: No such file",
    ] {
        assert!(all.contains(kept), "missing {kept:?}:\n{all}");
    }
}

#[test]
fn more_path_and_address_shapes_never_survive() {
    let failures = [
        r"cannot open \\?\C:\Users\Harold\Documents\SECRETA Will.pdf",
        r"cannot open \Users\Harold\SECRETB.pdf",
        r"cannot open %USERPROFILE%\Documents\SECRETC.pdf",
        "cannot open Documents/SECRETD Smith.pdf",
        "could not load bank.example/login?session=SECRETI",
    ];
    let mut f = facts();
    f.turns = failures
        .iter()
        .map(|why| TurnFacts {
            said: "go to www.bank.example/reset?token=SECRETH".into(),
            ok: false,
            failure: Some(format!("(Couldn't finish: {why}.)")),
            steps: vec![
                "open https://www.google.com?q=harold SECRETG cancer".into(),
                "open www.google.com/search?q=SECRETG".into(),
            ],
        })
        .collect();
    let r = build(&f);
    let all = format!("{}\n{}", r.title, r.body);
    assert!(!all.contains("SECRET"), "{all}");
    assert!(!all.contains("cancer"), "{all}");
    assert!(all.contains("www.bank.example/…"), "{all}");
    assert!(all.contains("open https://www.google.com/…"), "{all}");
}

/// A turn that ended on the model's reply carries that reply (or its
/// refusal) in its error: the report says only what kind of error it was.
#[test]
fn the_models_own_words_never_reach_the_failure_text() {
    let failures = [
        r#"could not read the model reply: expected `,` at line 1 column 80 in {"action":"done","message":"Your note says SECRETMODEL your PIN is 0412"}"#,
        "invalid action from model: click needs x and y, not \"SECRETMODEL 0412\"",
        "model request failed: the model declined: I can't help with Harold's bank SECRETMODEL",
        "model request failed: HTTP 400: {\"error\":{\"message\":\"SECRETMODEL 0412\"}}",
    ];
    let mut f = facts();
    f.turns = failures
        .iter()
        .map(|why| TurnFacts {
            said: "open it".into(),
            ok: false,
            failure: Some(format!("(Couldn't finish: {why}.)")),
            steps: vec![],
        })
        .collect();
    let r = build(&f);
    for private in ["SECRETMODEL", "0412", "Harold", "PIN"] {
        assert!(
            !r.body.contains(private),
            "{private:?} survived:\n{}",
            r.body
        );
    }
    for kept in [
        "failed: the model's reply could not be read",
        "failed: the model gave an action that is not valid",
        "failed: the model declined",
        "failed: the model request failed (HTTP 400)",
    ] {
        assert!(r.body.contains(kept), "missing {kept:?}:\n{}", r.body);
    }
    // Other failures keep their words (cleaned).
    let mut f = facts();
    f.turns[0].failure = Some("(Couldn't finish: desktop: the screen could not be read.)".into());
    assert!(
        build(&f)
            .body
            .contains("failed: desktop: the screen could not be read")
    );
}
