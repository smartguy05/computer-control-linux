//! Which steps start a download or a copy. In the owner's run (2026-12-24) the
//! third starts one; the fourth, which looks at its progress, does not.

use cc_core::Action;
use cc_core::transfer::{Kind, Start, is_link, starts};

fn step(json: &str) -> Action {
    serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"))
}

fn click(message: &str) -> Action {
    step(
        &serde_json::json!({"action": "click", "x": 0.5, "y": 0.5, "message": message}).to_string(),
    )
}

fn typed(command: &str) -> Action {
    step(&serde_json::json!({"action": "type", "text": command}).to_string())
}

fn start(kind: Kind, folder: Option<&str>) -> Option<Start> {
    let folder = folder.map(str::to_string);
    Some(Start { kind, folder })
}

#[test]
fn a_click_that_downloads_or_saves_starts_a_download() {
    for message in [
        "Download the standard FreeBSD 15.2 AMD64 installer ISO in Chrome.",
        "Click the Download button",
        "Click Save",
        "Save the file",
        // A link named by its file: nothing says "download".
        "Click FreeBSD-15.2-RELEASE-amd64-disc1.iso",
        "Click the FreeBSD-15.2-RELEASE-amd64-disc1.iso link",
    ] {
        assert_eq!(
            starts(&click(message)),
            start(Kind::Download, None),
            "{message}"
        );
    }
    for json in [
        r#"{"action":"tool","name":"open","args":{"target":"https://download.freebsd.org/x/disc1.iso"}}"#,
        r#"{"action":"key","text":"ctrl+s","message":"Save the page"}"#,
        r#"{"action":"key","text":"return","message":"Run the download command"}"#,
        r#"{"action":"type","text":"wget https://download.freebsd.org/x/disc1.iso"}"#,
    ] {
        assert_eq!(starts(&step(json)), start(Kind::Download, None), "{json}");
    }
}

#[test]
fn looking_at_a_download_starts_none() {
    for message in [
        "Check the latest FreeBSD 15.2 installer images.",
        "Open the FreeBSD 15.2 installer downloads for 64-bit Intel and AMD computers.",
        "Show the FreeBSD ISO download progress in Chrome.",
        "Check whether the download has finished",
        "Open the Downloads folder",
        "Stop the background download task.",
        "Cancel the download",
        "Pause the download",
        "Close the download bar",
        "Click Search",
    ] {
        assert_eq!(starts(&click(message)), None, "{message}");
    }
    for json in [
        r#"{"action":"key","text":"ctrl+j","message":"Check the FreeBSD download progress."}"#,
        r#"{"action":"tool","name":"open","args":{"target":"https://www.freebsd.org/where/"}}"#,
        r#"{"action":"tool","name":"open","args":{"target":"~/Downloads"}}"#,
        r#"{"action":"look","message":"See if the download is done"}"#,
        r#"{"action":"done","message":"The FreeBSD 15.2 ISO is downloading in Chrome."}"#,
        r#"{"action":"type","text":"download free bsd iso"}"#,
    ] {
        assert_eq!(starts(&step(json)), None, "{json}");
    }
}

#[test]
fn a_typed_copy_names_its_folder() {
    for (command, folder) in [
        ("cp -r ~/Photos /media/ann/STICK", "/media/ann/STICK"),
        ("cp -r ~/Photos /media/ann/STICK\n", "/media/ann/STICK"),
        ("mv ~/film.mkv '/media/ann/My Stick'", "/media/ann/My Stick"),
        ("rsync -a ~/Photos/ ~/Backup/", "~/Backup/"),
        ("unzip ~/Downloads/a.zip -d ~/a", "~/a"),
        ("tar -xf ~/a.tar.gz -C ~/a", "~/a"),
    ] {
        assert_eq!(
            starts(&typed(command)),
            start(Kind::Copy, Some(folder)),
            "{command}"
        );
    }
    // Not a folder of this computer, or nothing that takes time to finish.
    for command in ["rsync -a ~/Photos/ ann@nas:/backup", "ls -l ~/Backup", "cp"] {
        assert_eq!(starts(&typed(command)), None, "{command}");
    }
}

/// In the address bar, before the Enter that opens it.
#[test]
fn a_typed_link_to_a_file_starts_a_download() {
    for (text, link) in [
        ("https://download.freebsd.org/x/disc1.iso", true),
        ("https://download.freebsd.org/x/disc1.iso\n", true),
        ("https://www.freebsd.org/where/", false),
        ("look at https://download.freebsd.org/x/disc1.iso", false),
        ("wget https://download.freebsd.org/x/disc1.iso", false),
    ] {
        assert_eq!(is_link(&typed(text)), link, "{text}");
        if link {
            assert_eq!(starts(&typed(text)), start(Kind::Download, None), "{text}");
        }
    }
}

/// What the code cannot tell the model says itself.
#[test]
fn a_step_can_say_that_it_starts_one() {
    let paste = step(
        r#"{"action":"key","text":"ctrl+v","message":"Paste the photos","saves_to":"~/Backup"}"#,
    );
    assert_eq!(starts(&paste), start(Kind::Copy, Some("~/Backup")));
    let save = step(
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Save the video there","saves_to":"~/Videos"}"#,
    );
    assert_eq!(starts(&save), start(Kind::Download, Some("~/Videos")));
    // An empty one says nothing, and a step that does nothing starts nothing.
    let empty = step(r#"{"action":"key","text":"ctrl+v","saves_to":" "}"#);
    assert_eq!(starts(&empty), None);
    for json in [
        r#"{"action":"done","message":"Copied.","saves_to":"~/Backup"}"#,
        r#"{"action":"look","saves_to":"~/Backup"}"#,
    ] {
        assert_eq!(starts(&step(json)), None, "{json}");
    }
}
