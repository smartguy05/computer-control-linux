//! cc-audio may use `unsafe` in exactly one file, which is Windows-only, and every
//! block there says why it is sound. The Linux build has none.

use std::path::{Path, PathBuf};

const ALLOWED: &str = "src/io/wasapi/sys.rs";

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn unsafe_appears_only_in_the_windows_sys_module() {
    let mut files = Vec::new();
    for dir in ["src", "examples", "tests"] {
        sources(&root().join(dir), &mut files);
    }
    for file in files {
        let rel = file
            .strip_prefix(root())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == ALLOWED || rel == "tests/unsafe_scope.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            assert!(
                !code.contains("unsafe") && !code.contains("allow(unsafe_code)"),
                "{rel}:{}: unsafe outside {ALLOWED}",
                n + 1
            );
        }
    }
}

#[test]
fn the_sys_module_is_windows_only() {
    let wasapi = std::fs::read_to_string(root().join("src/io/wasapi/mod.rs"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(wasapi.contains("#[cfg(windows)]\nmod sys;"), "{wasapi}");
}

#[test]
fn every_unsafe_block_has_a_safety_comment() {
    let text = std::fs::read_to_string(root().join(ALLOWED)).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    for (n, line) in lines.iter().enumerate() {
        if !line.contains("unsafe {") || line.trim_start().starts_with("//") {
            continue;
        }
        // The nearest comment above (skipping the statement's own lines) is a SAFETY one.
        let above = lines[..n]
            .iter()
            .rev()
            .find(|l| l.trim_start().starts_with("//"))
            .unwrap_or(&"");
        let comment_block: Vec<&&str> = lines[..n]
            .iter()
            .rev()
            .skip_while(|l| !l.trim_start().starts_with("//"))
            .take_while(|l| l.trim_start().starts_with("//"))
            .collect();
        assert!(
            comment_block.iter().any(|l| l.contains("SAFETY:")),
            "{ALLOWED}:{}: unsafe block without a SAFETY comment (nearest: {above})",
            n + 1
        );
    }
}
