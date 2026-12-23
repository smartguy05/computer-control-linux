use super::*;

/// The owner's task, verbatim.
const TASK: &str = "Find the latest stable production release of FreeBSD on the official \
    freebsd.org website and download its 64-bit amd64 disc1 installation ISO (uncompressed .iso) \
    from the official FreeBSD download server to ~/Downloads. Do not overwrite an existing file or \
    install anything. Verify the completed ISO against the official SHA256 checksum and report the \
    filename and result.";

#[test]
fn a_name_is_the_first_clause_and_never_what_cannot_be_said() {
    for (text, want) in [
        (TASK, "Find the latest stable production release of FreeBSD"),
        ("Summarize the Linux news", "Summarize the Linux news"),
        ("call the dentist", "call the dentist"),
        ("Please water the plants.", "water the plants"),
        (
            "Download https://a.example/x.iso to ~/Downloads",
            "Download",
        ),
        (
            "Download the ISO from https://a.example/x.iso",
            "Download the ISO",
        ),
        (
            "Copy the report to /home/u/Documents/a.txt",
            "Copy the report",
        ),
        ("Check the build; then tell me", "Check the build"),
        ("Check the build (nightly) and mail it", "Check the build"),
        (
            "Compare flights, hotels and cars to Denver",
            "Compare flights, hotels and cars to Denver",
        ),
        ("Find cheap flights, then hotels", "Find cheap flights"),
        ("\n  \"Book a table\"\nfor two", "Book a table"),
        ("Verify 3b1f0a9c8d7e6f5a4b3c2d1e against the list", "Verify"),
        (
            "Call Dr. Smith about the test. Then rest",
            "Call Dr. Smith about the test",
        ),
        (
            "Call Dr. J. Lee tomorrow. Then rest",
            "Call Dr. J. Lee tomorrow",
        ),
        ("Pay bill No. 45", "Pay bill No. 45"),
        ("Drive up Mt. Evans. Take a coat", "Drive up Mt. Evans"),
        ("", ""),
    ] {
        assert_eq!(title(text, TITLE_WORDS), want, "{text}");
    }
}

#[test]
fn a_confirmation_never_passes_the_limit_and_keeps_its_time() {
    let when = "every Monday, Tuesday, Wednesday, Thursday, Friday and Saturday at 8:30 AM";
    for (before, name, after) in [
        ("Okay, I'll", TASK, "today at 7:06 PM"),
        ("Okay, I'll", "water the plants", when),
        ("Okay, cancelled:", TASK, ""),
        ("Okay, I'll", "tea", "tomorrow at 4 PM"),
    ] {
        if let Some(line) = naming(before, name, after) {
            assert!(line.split_whitespace().count() <= MAX_WORDS, "{line}");
            assert!(line.starts_with(before) && line.contains(after), "{line}");
        }
    }
    assert_eq!(
        naming("Okay, I'll", "download FreeBSD", "today at 7:06 PM").as_deref(),
        Some("Okay, I'll download FreeBSD today at 7:06 PM.")
    );
    // A name with its own full stops is whole.
    assert_eq!(
        naming(
            "Okay, I'll remind you tomorrow at 3 PM:",
            "Call Dr. J. Lee",
            ""
        )
        .as_deref(),
        Some("Okay, I'll remind you tomorrow at 3 PM: Call Dr. J. Lee.")
    );
    // No room for all of it, or it cannot be said: said without one.
    assert_eq!(naming("Okay, cancelled:", TASK, ""), None);
    assert_eq!(
        naming("Okay, I'll remind you", "call the dentist", when),
        None
    );
    assert_eq!(
        naming("Okay, I'll", "Download https://a.example/x", "now"),
        None
    );
    // One word is a name when it is all there is.
    assert_eq!(
        naming("Reminder:", "tea", "").as_deref(),
        Some("Reminder: tea.")
    );
}

#[test]
fn a_sentence_s_capital_goes_and_a_name_s_stays() {
    for (name, want) in [
        ("Summarize the news", "summarize the news"),
        ("FreeBSD download", "FreeBSD download"),
        ("NASA news", "NASA news"),
        ("I need tea", "I need tea"),
        ("", ""),
    ] {
        assert_eq!(lower_first(name), want);
    }
}

#[test]
fn links_paths_and_codes_are_said_by_their_kind() {
    for (text, want) in [
        ("I saved ~/Downloads/a.iso.", "I saved a file."),
        ("See https://a.example/x?y=1, please", "See a link, please"),
        ("Open the www.a.example page", "Open the link page"),
        ("It is at freebsd.org/where", "It is at a link"),
        ("I saved C:\\Users\\h\\a.txt", "I saved a file"),
        (
            "Got Fedora-Workstation-Live-x86_64-41-1.4.iso",
            "Got a file",
        ),
        (
            "The checksum is 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08.",
            "The checksum is a code.",
        ),
        // Ordinary words stay.
        (
            "On 12/22/2026 and/or later, freebsd.org has 14.3 for x86_64 at $212.50.",
            "On 12/22/2026 and/or later, freebsd.org has 14.3 for x86_64 at $212.50.",
        ),
        (
            "Call 18005550199 about fedora.iso",
            "Call 18005550199 about fedora.iso",
        ),
    ] {
        assert_eq!(speakable(text), want);
    }
}

#[test]
fn a_brief_line_is_one_bounded_sentence() {
    assert_eq!(brief("It is 2.3 GB. More here.", 15), "It is 2.3 GB.");
    assert_eq!(brief("Cheapest is $212", 15), "Cheapest is $212.");
    assert_eq!(brief("  ", 15), "");
    assert_eq!(
        brief("Remember Dr. Smith at 3 p.m. today. Bye.", 15),
        "Remember Dr. Smith at 3 p.m. today."
    );
    assert_eq!(brief("No. It is not.", 15), "No.");
    for whole in [
        "Your doctor is Samuel L. Jackson.",
        "Your birthday is Jan. 5.",
        "The office is at 12 Oak Ave. in Denver.",
        "The U.S. Embassy is closed.",
        "Bill No. 45 is paid.",
    ] {
        assert_eq!(brief(whole, 15), whole);
    }
    let long = brief(TASK, MAX_WORDS);
    assert!(long.split_whitespace().count() <= MAX_WORDS, "{long}");
    assert!(!long.ends_with("the."), "{long}");
    // At a comma when that keeps enough.
    assert_eq!(
        brief(
            "One two three four five six, seven eight nine ten eleven",
            8
        ),
        "One two three four five six."
    );
}

#[test]
fn the_question_in_a_text_is_found() {
    assert_eq!(
        question("I found two. Do you mean FreeBSD 14.3?\nOr not?"),
        Some("Do you mean FreeBSD 14.3?")
    );
    assert_eq!(question("I found two."), None);
    assert_eq!(
        sentences("One. Two?\n Three!  Four"),
        ["One.", "Two?", "Three!", "Four"]
    );
    assert_eq!(question(""), None);
}

#[test]
fn an_announcement_keeps_whole_sentences_that_fit() {
    assert_eq!(
        announcement("I'll add that to your notes file."),
        "I'll add that to your notes file."
    );
    assert_eq!(
        announcement("This may take a while. I'll tell you when it's done."),
        "This may take a while. I'll tell you when it's done."
    );
    let long = announcement(TASK);
    assert!(long.split_whitespace().count() <= ANNOUNCE_WORDS, "{long}");
    assert!(!long.contains("overwrite"), "{long}");
    assert_eq!(announcement("Checking it"), "Checking it.");
}
