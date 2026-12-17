use super::*;
use crate::testing::MockEmbedder;
use crate::traits::TurnContext;

fn memory(dir: &Path, cfg: MemoryConfig) -> Arc<Memory> {
    Arc::new(
        Memory::open(dir, &cfg)
            .with_embedder(|| Ok(Arc::new(MockEmbedder::default()) as Arc<dyn Embedder>)),
    )
}

fn add(m: &Memory, kind: Kind, name: &str, text: &str) -> Entry {
    m.save(NewEntry {
        kind,
        name: name.into(),
        text: text.into(),
        replaces: None,
    })
    .unwrap()
}

fn small() -> MemoryConfig {
    MemoryConfig {
        learn: true,
        core_chars: 30,
        match_chars: 200,
        ..MemoryConfig::default()
    }
}

#[tokio::test]
async fn a_dinner_request_finds_the_vegetarian_past_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    add(&m, Kind::Fact, "", "Is vegetarian");
    add(
        &m,
        Kind::Fact,
        "",
        "Has a bike with a blue frame and a bell",
    );
    add(&m, Kind::Preference, "", "Prefers metric units");
    let p = m.render("somewhere for dinner").await;
    assert!(p.core.contains("Prefers metric units"), "{}", p.core);
    assert!(!p.core.contains("vegetarian"));
    assert!(p.core.contains("1 more facts") || p.core.contains("more facts are stored"));
    assert!(p.matches.contains("vegetarian"), "{}", p.matches);
    assert!(!p.matches.contains("bike"));
    // The system part must not depend on the request: it is cached by providers.
    let other = m.render("scroll down").await;
    assert_eq!(other.core, p.core);
    assert_eq!(other.matches, "");
}

#[tokio::test]
async fn routines_are_named_always_and_spelled_out_when_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    add(
        &m,
        Kind::Routine,
        "start my workday",
        "open Slack and the calendar",
    );
    let p = m.render("start my workday").await;
    assert!(p.core.contains("start my workday"));
    assert!(!p.core.contains("Slack"));
    assert!(p.matches.contains("open Slack and the calendar"));
}

#[tokio::test]
async fn used_files_are_matched_and_both_parts_are_capped() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    for i in 0..40 {
        add(&m, Kind::Fact, "", &format!("Spends money on thing {i}"));
    }
    m.record(UsedKind::File, "~/Documents/Budget 2026.xlsx");
    let p = m.render("open my budget").await;
    let bullets = |s: &str| -> usize {
        s.lines()
            .filter(|l| l.starts_with("- "))
            .map(|l| l.len() + 1)
            .sum()
    };
    assert!(bullets(&p.core) <= 30, "{}", p.core);
    assert!(bullets(&p.matches) <= 200, "{}", p.matches);
    assert!(
        p.matches
            .contains("often opened file: ~/Documents/Budget 2026.xlsx"),
        "{}",
        p.matches
    );
}

#[test]
fn saving_replaces_instead_of_repeating() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    let a = add(&m, Kind::Fact, "", "Drives a Subaru");
    add(&m, Kind::Fact, "", "drives a subaru");
    assert_eq!(m.entries().len(), 1, "same text");
    let b = m
        .save(NewEntry {
            text: "Drives a Volvo\nsince May".into(),
            replaces: Some(a.id),
            ..NewEntry::default()
        })
        .unwrap();
    assert_eq!((b.id, b.text.as_str()), (a.id, "Drives a Volvo since May"));
    add(&m, Kind::Routine, "Work", "open Slack");
    add(&m, Kind::Routine, "work", "open Slack and mail");
    assert_eq!(m.entries().len(), 2);
    assert_eq!(m.forget(&[a.id]).unwrap().len(), 1);
    assert!(m.forget(&[99]).unwrap().is_empty());
    m.clear().unwrap();
    assert!(m.entries().is_empty());
}

#[test]
fn secrets_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    let new = NewEntry {
        text: "The wifi password is hunter2".into(),
        ..NewEntry::default()
    };
    assert!(m.save(new).is_err());
    assert!(!m.path().exists());
}

#[test]
fn notices_what_is_worth_learning() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    assert!(m.worth_learning("from now on, short answers"));
    assert!(m.worth_learning("I can't stand this font"), "by meaning");
    assert!(!m.worth_learning("scroll down a bit"));
}

#[test]
fn recall_searches_or_lists() {
    let dir = tempfile::tempdir().unwrap();
    let m = memory(dir.path(), small());
    assert_eq!(m.recall("car"), "Nothing is remembered about that.");
    add(&m, Kind::Fact, "", "Drives a Subaru");
    m.record(UsedKind::App, "Firefox");
    assert_eq!(m.recall("what car"), "- Drives a Subaru\n");
    assert!(m.recall("").contains("often used app: Firefox"));
}

#[test]
fn works_without_a_model() {
    let dir = tempfile::tempdir().unwrap();
    let m = Memory::open(dir.path(), &small())
        .with_embedder(|| Err(CoreError::Model("no model files".into())));
    add(&m, Kind::Fact, "", "Drives a Subaru");
    assert_eq!(m.search("my subaru", 3).len(), 1);
    assert!(m.worth_learning("remember that I drive a Subaru"));
    assert!(!m.worth_learning("I can't stand this font"));
}
