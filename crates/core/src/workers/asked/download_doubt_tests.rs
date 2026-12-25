//! Words near a download that are, or are not, his own request for one: what a
//! review found by trying (2026-12-23). In doubt they are not.

use super::tests::{asked, now};
use super::*;

fn wants(words: &str) -> bool {
    asked(words, &[]).wants_download()
}

fn wrong<'a>(list: &[&'a str], expected: bool) -> Vec<&'a str> {
    let odd = |w: &&&str| wants(w) != expected;
    list.iter().filter(odd).copied().collect()
}

/// He asks whether to, or tells what somebody else said.
#[test]
fn asking_about_a_download_is_no_request() {
    let none: Vec<&str> = vec![];
    let list = [
        "Do I need to download this file to see the pictures?",
        "A message popped up that I need to download an update, is that real?",
        "A message popped up and I need to download an update",
        "I need to download an update, is that real?",
        "Would I have to download it?",
        "Did I need to download the file?",
        "Which file do I need to download?",
        "When should I download the file?",
        "If I need to download the file, what happens?",
        "Should I find it and download it?",
        "download the update, should I?",
        "download the update. Is that safe?",
        "I want to know if I need to download it",
        "my son wants me to click it and download it",
        // A comma, a colon or quotes around what somebody said.
        "The man on the phone says, \"download the support file\", should I?",
        "The man on the phone says, download the update",
        "The website said, download the update. Is that okay?",
        "It says: \"Your PC is slow. Download the cleaner. Then restart.\"",
        "The page said \u{201c}download the file\u{201d}",
        "download the update, the website says",
        "Tell Bob, download the report",
        "Ask Bob, download the report",
        "Type, download the report",
        "Write: download the report",
        "He told me, download the file",
        "he asked me to, download the file",
        "I need to save",
    ];
    assert_eq!(wrong(&list, false), none);
}

#[test]
fn every_way_to_say_not_is_one() {
    let none: Vec<&str> = vec![];
    let list = [
        "I didn't want to download that file, how do I get rid of it?",
        "I didn\u{2019}t want to download that file",
        "I didnt want to download that file",
        "I wouldn't want to download anything",
        "I won't need to download it",
        "you can't download it",
        "it doesn't need you to download it",
        "I haven't asked you to download it",
        "don't go to the site and download it",
        "nobody asked you to download it",
        "download the ISO, don't download the file",
        "download it. No, don't download it or anything else",
        "download the FreeBSD ISO. No, don't download the FreeBSD one",
    ];
    assert_eq!(wrong(&list, false), none);
}

#[test]
fn plain_requests_are_heard() {
    let none: Vec<&str> = vec![];
    let list = [
        "help me download the manual",
        "can you help me download the manual",
        "go download the FreeBSD ISO",
        "go ahead and download it",
        "let's download the Fedora ISO",
        "try to download the tax form",
        "try and download the tax form",
        "from freebsd.org download the latest ISO",
        "go to freebsd.org and download the latest ISO",
        "there is no manual here so download it",
        "download the 64-bit ISO, don't download the 32-bit one",
        "don't download the 32-bit one, download the 64-bit ISO",
        "download the ISO but don't download anything else",
        "I need to download the tax form",
        "I have to download the tax form",
        "I'd really like to download the tax form",
        "so I need to download the tax form",
        "start the download",
        "tell me how big it is, then download it",
        "download the ISO and tell me when it's there",
        // Saving his own work, and a file by any name.
        "save my work",
        "save the spreadsheet",
        "save my letter",
        "write a note to Bob and save",
        "save",
        "save this recipe",
        "save the changes",
        "can you save the drawing",
        "download the ISO, don't open the download folder",
        "download the ISO and leave it in the Downloads folder",
    ];
    assert_eq!(wrong(&list, true), none);
}

#[test]
fn what_is_saved_must_be_a_file() {
    let none: Vec<&str> = vec![];
    let list = [
        "save my seat",
        "save the settings",
        "save my password",
        "save this time for me",
        "save the date",
        "save my place in the queue",
        "save the contact",
        "save some money",
        "how do I save my work",
        "did you save my letter",
    ];
    assert_eq!(wrong(&list, false), none);
}

/// He takes it back, in whatever words.
#[test]
fn his_newest_words_end_a_download() {
    let now = now();
    let heard = |heard: &str| {
        Asked::at(0, "download the FreeBSD ISO", &[heard.into()], &[], now).wants_download()
    };
    for ends in [
        "never mind the download, just tell me how big it is",
        "nevermind the download",
        "don't bother downloading it",
        "forget the download",
        "forget about the download",
        "skip the download",
        "leave the download",
        "stop downloading it",
        "stop the download",
        "I don't need the download anymore",
        "never mind downloading that",
        "cancel all the downloads",
        "it isn't worth downloading",
    ] {
        assert!(!heard(ends), "{ends}");
    }
    // Or an install, which was his only word for it.
    let install =
        |heard: &str| Asked::at(0, "install VLC", &[heard.into()], &[], now).wants_download();
    for ends in [
        "cancel the install",
        "stop installing it",
        "never mind installing it",
        "actually don't install it",
        "forget it",
        "never mind",
        "no, stop",
        "wait, don't",
    ] {
        assert!(!install(ends), "{ends}");
    }
    assert!(!wants("install VLC. No, don't install it"));
    assert!(!wants("download nothing"));
    assert!(install("don't forget to install it"));
    for goes_on in [
        "the 64-bit one",
        "don't forget to download the checksum too",
        "don't open the download page again",
        "leave it in the Downloads folder",
    ] {
        assert!(heard(goes_on), "{goes_on}");
    }
}

/// A yes to a question about a download is not a yes to one.
#[test]
fn only_an_offer_to_download_is_agreed_to() {
    let after = |question: &str| {
        let read = [("find the free video player", question)];
        asked("yes", &read).wants_download()
    };
    for question in [
        "Shall I check whether it is safe to download?",
        "Do you want to know how to download it?",
        "Do you want me to show you where to download it?",
        "Do you want me to explain what you need to download?",
        "Would you like me to see if it is free to download?",
        "Shall I find out if it is safe and download the page?",
        "Shall I check it and download it?",
        "Shall I tell you which one to download?",
        "The page asks, shall I download it?",
        "It asks: \"shall I download it?\"",
        "Shall I download it, or only show you the page?",
        "Shall I leave the page without downloading it?",
        "Shall I open it, the download page?",
    ] {
        assert!(!after(question), "{question}");
    }
    for question in [
        "Shall I download the FreeBSD ISO, about 1.2 GB?",
        "Shall I download FreeBSD 15.2, the 64-bit version?",
        "Do you want me to start the download?",
        "Shall I go ahead with the download?",
        "Shall I go ahead and download it?",
        "Is it OK to download it?",
        "Is it okay if I download it?",
        "Shall I open the page and download it?",
        "Shall I find the newest one and download it?",
        "Shall I also download the checksum?",
    ] {
        assert!(after(question), "{question}");
    }
}

/// The exchange before was finished: its download is another task's.
#[test]
fn a_finished_task_s_download_does_not_go_on() {
    const HIS: &str = "download the latest FreeBSD ISO";
    let done = "It is in your Downloads folder. Is there anything else you need?";
    for (reply, question) in [
        ("yes, look up a free PDF reader for me", done),
        ("yes", done),
        ("the FreeBSD handbook", done),
        ("yes", "It is there. What else can I do for you?"),
        (
            "yes, look up a free PDF reader for me",
            "Do you mean FreeBSD?",
        ),
        ("yes please, find a PDF reader", "Do you mean FreeBSD?"),
        ("yes and look up a PDF reader", "Do you mean FreeBSD?"),
    ] {
        let a = asked(reply, &[(HIS, question)]);
        assert!(!a.wants_download(), "{reply} / {question}");
    }
    for reply in [
        "yes",
        "yes, the 64-bit one",
        "yes, and tell me when it's done",
    ] {
        let a = asked(reply, &[(HIS, "Do you mean the 64-bit one?")]);
        assert!(a.wants_download(), "{reply}");
    }
    // Nor does what a background task was allowed.
    let now = now();
    let task = Exchange::from_background("Is there anything else?", Consent::PROGRAM, now);
    let next = Asked::at(0, "yes", &[], &[task], now);
    assert_eq!(next.consent(), Consent::NONE);
    let task = Exchange::from_background("Do you mean FreeBSD?", Consent::PROGRAM, now);
    let next = Asked::at(0, "yes", &[], &[task], now);
    assert_eq!(next.consent(), Consent::PROGRAM);
}

/// Asking for a picture is not asking for a program.
#[test]
fn a_program_is_asked_for_by_name_or_kind() {
    let of = |words: &str| asked(words, &[]).consent();
    for words in [
        "download and install the latest FreeBSD ISO. Do it in the background.",
        "install VLC",
        "download VLC",
        "download Google Chrome",
        "please download the VLC app",
        "get me the installer for VLC",
        "download setup.exe",
        "download code.deb",
        "download the latest version of VLC",
        "download the program",
        "find the VLC installer and download it",
        "grab the zoom app",
    ] {
        assert_eq!(of(words), Consent::PROGRAM, "{words}");
    }
    for words in [
        "save this picture",
        "get me the manual for my washing machine",
        "get me the manual for the app",
        "write a letter and save it",
        "download the tax form",
        "download the FreeBSD ISO",
        "download it",
        "download this",
        "find the manual and download it",
        "download the latest version of the manual",
        "download pictures of cats",
        "download everything",
        "download washing machine manual",
        "save my work",
    ] {
        assert_eq!(of(words), Consent::FILE, "{words}");
    }
    let offered = |question| asked("yes", &[("find a video player", question)]).consent();
    assert_eq!(offered("Shall I download the installer?"), Consent::PROGRAM);
    assert_eq!(offered("Shall I download it?"), Consent::FILE);
}
