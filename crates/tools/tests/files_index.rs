//! `find_files` with the desktop's file index as an optional hook: words inside
//! files come from it when there is one; without one only names match, with no
//! error (as when `localsearch` is not installed).

use cc_core::testing::MockFileIndex;
use cc_core::traits::Tool;
use cc_tools::files::FindFiles;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

/// A home folder with a few files, and its canonical path.
fn home() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    for f in [
        "Documents/notes.txt",
        "Documents/Budget 2026.xlsx",
        ".ssh/kernel",
    ] {
        let p = dir.path().join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "the kernel is out").unwrap();
    }
    let root = dir.path().canonicalize().unwrap();
    (dir, root)
}

fn tool(home: &std::path::Path, index: Option<Arc<MockFileIndex>>) -> FindFiles {
    FindFiles {
        home: home.into(),
        index: index.map(|i| i as Arc<dyn cc_core::traits::FileIndex>),
    }
}

#[tokio::test]
async fn words_inside_files_come_from_the_index_but_stay_inside_home() {
    let (_dir, root) = home();
    let index = Arc::new(MockFileIndex::with_hits([
        root.join("Documents").join("notes.txt"),
        root.join(".ssh").join("kernel"),
        PathBuf::from("/etc/hostname"),
    ]));
    let out = tool(&root, Some(index.clone()))
        .run(json!({"query": "kernel", "contents": true}))
        .await
        .unwrap()
        .message;
    assert!(out.starts_with("1 file(s)"), "{out}");
    assert!(
        out.contains(
            &root
                .join("Documents")
                .join("notes.txt")
                .display()
                .to_string()
        )
    );
    assert!(!out.contains(".ssh") && !out.contains("/etc/"), "{out}");
    assert_eq!(index.queries(), [vec!["kernel".to_string()]]);
}

#[tokio::test]
async fn the_index_is_asked_when_no_name_matches() {
    let (_dir, root) = home();
    let index = Arc::new(MockFileIndex::with_hits([root
        .join("Documents")
        .join("notes.txt")]));
    let out = tool(&root, Some(index.clone()))
        .run(json!({"query": "kernel"}))
        .await
        .unwrap()
        .message;
    assert!(out.contains("notes.txt"), "{out}");
    assert_eq!(index.queries().len(), 1);
}

#[tokio::test]
async fn names_that_match_need_no_index() {
    let (_dir, root) = home();
    let index = Arc::new(MockFileIndex::with_hits([root
        .join("Documents")
        .join("notes.txt")]));
    let out = tool(&root, Some(index.clone()))
        .run(json!({"query": "budget"}))
        .await
        .unwrap()
        .message;
    assert!(
        out.contains("Budget 2026.xlsx") && !out.contains("notes.txt"),
        "{out}"
    );
    assert!(index.queries().is_empty());
}

#[tokio::test]
async fn without_an_index_only_names_match_and_it_is_no_error() {
    let (_dir, root) = home();
    let out = tool(&root, None)
        .run(json!({"query": "kernel", "contents": true}))
        .await
        .unwrap()
        .message;
    assert!(out.starts_with("No files matching `kernel`"), "{out}");
}

#[test]
fn a_new_find_files_has_no_index() {
    assert!(FindFiles::new().index.is_none());
}
