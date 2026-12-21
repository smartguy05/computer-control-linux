//! Paths and web addresses cut down: Linux and Windows shapes, planted names.

use super::*;

/// What must never survive: the user's name and the file's name.
const PRIVATE: &[&str] = &[
    "harold",
    "Harold",
    "Last Will",
    "Smith",
    "Taxes",
    "acct",
    "token",
];

fn assert_private(out: &str) {
    for p in PRIVATE {
        assert!(!out.contains(p), "{p:?} survived: {out}");
    }
}

#[test]
fn linux_paths_keep_the_home_and_the_extension() {
    for (text, want) in [
        (
            "/home/harold/Documents/Last Will - Harold Smith.pdf",
            "~/…/*.pdf",
        ),
        ("/home/harold", "~"),
        ("/home/harold/", "~"),
        ("~/Documents/Taxes 2025.xlsx", "~/…/*.xlsx"),
        ("/var/home/harold/Taxes", "~/…"),
        ("/Users/harold/Desktop/Smith.key", "~/…/*.key"),
        ("/media/harold/USB/Last Will.docx", "/…/*.docx"),
        ("/usr/share/applications/firefox.desktop", "/…/*.desktop"),
        ("file:///home/harold/Last%20Will.pdf", "file://~/…/*.pdf"),
    ] {
        let out = without_paths(text);
        assert_eq!(out, want, "{text:?}");
        assert_private(&out);
    }
}

#[test]
fn windows_paths_keep_the_home_and_the_extension() {
    for (text, want) in [
        (
            r"C:\Users\Harold\Documents\Last Will - Harold Smith.pdf",
            r"~\…\*.pdf",
        ),
        (r"C:\Users\Harold", "~"),
        (r"c:/users/harold/Taxes/2025.xlsx", "~/…/*.xlsx"),
        (r"D:\Taxes\Smith.pdf", r"D:\…\*.pdf"),
        (r"\\nas\harold\Last Will.pdf", r"\\…\*.pdf"),
        (r"~\Documents\Smith.txt", r"~\…\*.txt"),
        // As `{:?}` writes it in a log.
        (r#""C:\\Users\\Harold\\Last Will.pdf""#, r#""~\…\*.pdf""#),
        (
            "file:///C:/Users/Harold/Last%20Will.pdf",
            "file://~/…/*.pdf",
        ),
    ] {
        let out = without_paths(text);
        assert_eq!(out, want, "{text:?}");
        assert_private(&out);
    }
}

#[test]
fn a_path_inside_a_message_is_cut_and_the_message_kept() {
    let out = without_paths(
        "tool `open` failed: could not open /home/harold/Documents/Last Will - Harold Smith.pdf: \
         No such file or directory (os error 2)",
    );
    assert_eq!(
        out,
        "tool `open` failed: could not open ~/…/*.pdf: No such file or directory (os error 2)"
    );
    let out = without_paths(
        r"failed to read C:\Users\Harold\AppData\Roaming\Smith's notes.txt. Try again",
    );
    assert!(out.starts_with(r"failed to read ~\…\*.txt"), "{out}");
    assert_private(&out);
    let out = without_paths("open '/home/harold/Harold's will.odt' now");
    assert_eq!(
        out, "open '~/…/*.odt' now",
        "the quote that opened it ends it"
    );
    let out = without_paths("saved (/home/harold/Smith.pdf) and done");
    assert_eq!(out, "saved (~/…/*.pdf) and done");
}

#[test]
fn web_addresses_keep_their_scheme_and_host() {
    for (text, want) in [
        (
            "https://bank.example.com/acct/12345?token=abc#top",
            "https://bank.example.com/…",
        ),
        ("https://www.bbc.co.uk", "https://www.bbc.co.uk"),
        ("https://www.bbc.co.uk/", "https://www.bbc.co.uk"),
        (
            "http://harold:secret@router.local/admin",
            "http://router.local/…",
        ),
        (
            "see https://mail.example/inbox/token-123, then stop",
            "see https://mail.example/…, then stop",
        ),
        (
            "(https://docs.example/d/acct/edit)",
            "(https://docs.example/…)",
        ),
    ] {
        let out = without_paths(text);
        assert_eq!(out, want, "{text:?}");
        assert_private(&out);
    }
}

#[test]
fn ordinary_words_are_left_alone() {
    for text in [
        "open my will",
        "and/or 12/25 at 10:30",
        "openai / gpt-4o",
        "linux (x86_64)",
        "cc_assistant::voice::turn: step 1 timing: model 20 ms",
        "~5 minutes",
        "it's 3:45 now",
        "",
    ] {
        assert_eq!(without_paths(text), text, "{text:?}");
    }
}

#[test]
fn cutting_twice_changes_nothing() {
    for text in [
        "/home/harold/Last Will.pdf",
        r"C:\Users\Harold\Smith.pdf",
        "https://bank.example/acct",
        "/media/harold/x",
    ] {
        let once = without_paths(text);
        assert_eq!(without_paths(&once), once, "{text:?}");
    }
}

#[test]
fn open_targets_keep_at_most_their_extension() {
    for (target, want) in [
        (
            "/home/harold/Documents/Last Will - Harold Smith.pdf",
            "~/…/*.pdf",
        ),
        (r"C:\Users\Harold\Documents\Taxes.xlsx", r"~\…\*.xlsx"),
        ("Last Will - Harold Smith.pdf", "*.pdf"),
        ("Documents/Taxes 2025.xlsx", "*.xlsx"),
        ("Harold Smith notes", A_FILE),
        (
            "https://bank.example.com/acct/1?token=x",
            "https://bank.example.com/…",
        ),
        ("https://www.bbc.co.uk", "https://www.bbc.co.uk"),
        ("ms-settings:display", "ms-settings:…"),
        ("mailto:harold@example.com", "mailto:…"),
    ] {
        let out = open_target(target);
        assert_eq!(out, want, "{target:?}");
        assert_private(&out);
    }
}

/// Windows shapes beyond a drive and a share: verbatim, rooted without a
/// drive, environment variables; and a path that starts at a folder.
#[test]
fn more_path_shapes_are_cut() {
    for (text, want) in [
        (
            r"cannot open \\?\C:\Users\Harold\Documents\SECRETA Will.pdf",
            r"cannot open ~\…\*.pdf",
        ),
        (r"\\.\C:\Taxes\SECRETA.xlsx", r"C:\…\*.xlsx"),
        (r"\\?\UNC\nas\harold\SECRETA.pdf", r"\\…\*.pdf"),
        (r"\Users\Harold\SECRETB.pdf", r"~\…\*.pdf"),
        (r"\Taxes\SECRETB.pdf", r"\…\*.pdf"),
        (r"%USERPROFILE%\Documents\SECRETC.pdf", r"~\…\*.pdf"),
        (r"%APPDATA%\Smith\SECRETC.json", r"…\*.json"),
        ("$HOME/Documents/SECRETC.pdf", "~/…/*.pdf"),
        (r"$env:USERPROFILE\Documents\SECRETC.pdf", r"~\…\*.pdf"),
        ("${HOME}/SECRETC.pdf", "~/…/*.pdf"),
        ("Documents/SECRETD Smith.pdf", "…/*.pdf"),
        (r"Documents\SECRETD Smith.pdf", r"…\*.pdf"),
        ("cannot read Desktop/SECRETD", "cannot read …"),
        ("reports/2026/SECRETD", "…"),
    ] {
        let out = without_paths(text);
        assert_eq!(out, want, "{text:?}");
        assert!(!out.contains("SECRET"), "{text:?} → {out}");
        assert_private(&out);
    }
}

/// An address without a scheme is still an address.
#[test]
fn web_addresses_without_a_scheme_keep_their_host() {
    for (text, want) in [
        (
            "go to www.bank.example/reset?token=SECRETH",
            "go to www.bank.example/…",
        ),
        (
            "could not load bank.example/login?session=SECRETI",
            "could not load bank.example/…",
        ),
        ("www.bbc.co.uk", "www.bbc.co.uk"),
        ("mail.example.com?u=SECRETJ", "mail.example.com/…"),
    ] {
        let out = without_paths(text);
        assert_eq!(out, want, "{text:?}");
        assert!(!out.contains("SECRET"), "{text:?} → {out}");
    }
    for text in ["api.openai.com timed out", "version 1.2.3", "e.g. this"] {
        assert_eq!(without_paths(text), text, "{text:?}");
    }
}

/// An address opened keeps only its scheme and host, whatever follows it
/// (a query with spaces in it).
#[test]
fn an_opened_address_keeps_nothing_after_its_host() {
    for (target, want) in [
        (
            "https://www.google.com?q=harold smith cancer",
            "https://www.google.com/…",
        ),
        (
            "https://www.google.com/search?q=harold SECRET cancer",
            "https://www.google.com/…",
        ),
        ("www.google.com/search?q=harold smith", "www.google.com/…"),
    ] {
        let out = open_target(target);
        assert_eq!(out, want, "{target:?}");
        assert_private(&out);
        assert!(!out.contains("cancer"), "{out}");
    }
}

#[test]
fn a_path_with_spaces_does_not_swallow_the_address_after_it_or_leave_its_query() {
    let out = without_paths(
        "would not open at /home/harold/Documents/Last Will.pdf and https://mail.example.com/inbox?token=abc123 today",
    );
    for gone in ["harold", "Last Will", "inbox", "token", "abc123"] {
        assert!(!out.contains(gone), "{gone:?} survived in {out:?}");
    }
    assert!(out.contains("https://mail.example.com"), "{out}");
    assert!(out.contains("today"), "{out}");
    // A query glued to a path goes with it.
    let out = without_paths(r"see C:\Users\Harold\file.html?secret=xyz now");
    assert!(
        !out.contains("secret") && !out.contains("xyz") && out.contains("now"),
        "{out}"
    );
}
