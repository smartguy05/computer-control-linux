//! Whether his own words asked for a download (the owner's rule, 2026-12-23).
//! In doubt they did not: then he is asked once.

use super::tests::{asked, now};
use super::*;
use crate::workers::{BACKGROUND_BASE, HANDED_BASE, HANDED_EXTRA_BASE, SCHEDULED_BASE};

const OWNER: &str = "download and install the latest FreeBSD ISO. Do it in the background.";

fn wants(words: &str) -> bool {
    asked(words, &[]).wants_download()
}

#[test]
fn these_ask_for_a_download() {
    let wrong: Vec<&str> = [
        OWNER,
        "download the latest FreeBSD ISO",
        "Download it.",
        "please download the tax form",
        "can you download the Fedora ISO for me",
        "could you please download that file",
        "I want you to download the manual",
        "I'd like to download the tax form",
        "ChatGPT, open the, find the free BDS Linux distribution ISO and download that in the \
         background for me. Put it in the Downloads folder.",
        "find the BSD ISO and download it",
        "look up the manual, then save it to Downloads",
        "go to freebsd.org and get me the ISO",
        "save this file",
        "save it to my Downloads folder",
        "save that to Documents",
        "save the PDF",
        "save this page as a PDF",
        "get me the installer for VLC",
        "get me the file",
        "get the latest Ubuntu ISO",
        "fetch the latest Debian ISO",
        "grab the PDF of the manual",
        "put it in Downloads",
        "put the ISO in my Downloads folder",
        // Installing needs the file, so it covers the download (not the run).
        "install VLC",
        "please install LibreOffice for me",
        // A no to something else.
        "don't open it, just download it",
        "download the ISO but don't install anything",
        "don't forget to download the checksum file",
        "not the torrent, download the ISO",
    ]
    .into_iter()
    .filter(|w| !wants(w))
    .collect();
    assert!(wrong.is_empty(), "consent, but not heard: {wrong:#?}");
}

#[test]
fn these_do_not() {
    let wrong: Vec<&str> = [
        "",
        "yes",
        // Looking is not fetching.
        "look up the latest FreeBSD ISO",
        "find the FreeBSD installer",
        "show me the FreeBSD download page",
        "go to the download page",
        "open my Downloads folder",
        "search for free download managers",
        "check whether the download has finished",
        "read me the installer instructions",
        // Questions about it.
        "how do I download Fedora?",
        "what is the download size of FreeBSD",
        "how big is the ISO",
        "is VLC installed?",
        "did you download it?",
        "have you downloaded the file yet",
        "what did I download yesterday",
        "why is the download so slow",
        "should I download this?",
        "tell me how to install VLC",
        "show me how to download it",
        // Taking it back.
        "don't download it",
        "Don’t download anything",
        "do not download the file",
        "never download programs",
        "find the ISO but don't download it",
        "find the ISO without downloading it",
        "stop the download",
        "cancel the download",
        "download it. No, don't download it",
        "uninstall VLC",
        "don't install anything",
        // Already here.
        "open the PDF I downloaded",
        "delete the file I downloaded",
        // Somebody else's words, or somebody else's download.
        "the website says to download an app, should I?",
        "remind me to download the ISO",
        "tell Bob to download the ISO",
        "type download FreeBSD in the search box",
        // The same verbs about no file.
        "save me some time",
        "save money on flights",
        "get me the weather",
        "get me a table at the Italian place",
        "fetch my email",
        "grab me a seat",
        "put it on my calendar",
        "put it in the shopping list",
        "save the settings",
    ]
    .into_iter()
    .filter(|w| wants(w))
    .collect();
    assert!(wrong.is_empty(), "taken for consent: {wrong:#?}");
}

/// The phone scam (SPEC §5.4): someone tells him what to say.
#[test]
fn a_request_for_a_remote_access_tool_is_never_consent() {
    for w in [
        "download AnyDesk",
        "install TeamViewer",
        "get me the anydesk app and download it",
        "download the remote support program he told me about",
        "download RustDesk and the manual",
    ] {
        assert!(!wants(w), "{w}");
    }
    let offered = [("the man needs AnyDesk", "Shall I download AnyDesk?")];
    assert!(!asked("yes", &offered).wants_download());
    let which = [("download the help program", "Do you mean AnyDesk?")];
    assert!(!asked("yes", &which).wants_download());
}

#[test]
fn the_request_goes_on_after_our_question() {
    for answer in ["yes", "the 64-bit one", "no, I meant NetBSD"] {
        let a = asked(answer, &[(OWNER, "Do you mean the 32-bit one?")]);
        assert!(a.wants_download(), "{answer}");
    }
    let looked = [("find the BSD ISO", "Do you mean FreeBSD?")];
    assert!(!asked("yes", &looked).wants_download(), "never asked for");
    assert!(asked("yes, and download it", &looked).wants_download());
}

#[test]
fn a_plain_yes_to_our_offer_is_consent() {
    for offer in [
        "I found it. Shall I download it?",
        "Do you want me to download the ISO?",
        "Should I save it to your Downloads folder?",
        "Would you like me to download the file?",
        "Shall I install it?",
    ] {
        let read = [("find the FreeBSD ISO", offer)];
        for yes in ["yes", "Yes please.", "go ahead"] {
            assert!(asked(yes, &read).wants_download(), "{offer} / {yes}");
        }
        for other in [
            "no",
            "not now",
            "what's the weather",
            "yes, but don't download it",
        ] {
            assert!(!asked(other, &read).wants_download(), "{offer} / {other}");
        }
    }
    for reply in [
        // Not an offer of ours, or not only of that.
        "The page asks: do you download a lot?",
        "Shall I download it or only show you the page?",
        "Shall I open the download page?",
        "Do you mean the FreeBSD ISO?",
        "Shall I download it? It is 4 GB.",
        "It can be downloaded here. Is that the right page?",
    ] {
        let read = [("find the FreeBSD ISO", reply)];
        assert!(!asked("yes", &read).wants_download(), "{reply}");
    }
}

#[test]
fn another_task_s_download_is_not_this_one_s() {
    let done = [(OWNER, "It is in your Downloads folder.")];
    assert!(!asked("find the NetBSD handbook", &done).wants_download());
    let asks = [(OWNER, "Do you mean FreeBSD?")];
    assert!(!asked("summarize this page", &asks).wants_download());
    let now = now();
    let old = [Exchange::answered(
        vec![OWNER.into()],
        "Do you mean FreeBSD?",
        now,
        now,
    )];
    let later = now + Duration::from_secs(3600);
    assert!(!Asked::at(0, "yes", &[], &old, later).wants_download());
}

#[test]
fn his_newest_words_win() {
    let now = now();
    let heard = |request: &str, heard: &str| {
        Asked::at(0, request, &[heard.into()], &[], now).wants_download()
    };
    assert!(heard("find the ISO", "and download it"));
    assert!(!heard("download the ISO", "no, don't download it"));
    assert!(heard("download the ISO", "the 64-bit one"));
}

/// A task the model worded brings his consent with it, never in its text.
#[test]
fn the_model_s_words_for_a_task_are_not_his() {
    let task = |worker| Asked::new(worker, "Download the FreeBSD ISO", &[], &[]).consent();
    for worker in [HANDED_BASE, HANDED_EXTRA_BASE, SCHEDULED_BASE] {
        assert_eq!(task(worker), Consent::default(), "{worker}");
    }
    for worker in [0, 1, BACKGROUND_BASE] {
        assert!(task(worker).download, "{worker}: his own words");
    }
    assert_eq!(Asked::default().consent(), Consent::default());
}
