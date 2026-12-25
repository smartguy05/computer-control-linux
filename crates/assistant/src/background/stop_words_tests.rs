//! What stops the background tasks by name
//! (`cc_core::workers::stops_the_background`).

fn is_stop_background(text: &str) -> bool {
    cc_core::workers::stops_the_background(text, &["download the free BSD ISO"])
}

/// His natural sentences (the owner's report, 2026-12-24), at any time while
/// a task runs; not what only holds such words.
#[test]
fn a_stop_that_names_the_background_task_is_heard_however_he_says_it() {
    let wrong = |texts: &[&'static str], want: bool| -> Vec<&'static str> {
        let all = texts.iter().copied();
        all.filter(|t| is_stop_background(t) != want).collect()
    };
    let missed = wrong(
        &[
            "Actually, stop the background task.",
            "Stop the background task",
            "cancel the background task please",
            "no wait, cancel the background task",
            "can you stop the background task please",
            "I want you to stop the background task",
            "stop that background task",
            "stop the background download",
            "stop what you're doing in the background",
            "stop doing that in the background",
            "abort the background task",
            "forget the background task",
            "never mind the background task",
            "hold on, stop the background task, I don't need it",
        ],
        true,
    );
    assert!(missed.is_empty(), "not caught: {missed:#?}");
    let caught = wrong(
        &[
            "stop the music",
            "stop the music in the background",
            "stop blurring the background",
            "cancel the meeting and start a background task",
            "don't stop the background task",
            "did you stop the background task?",
            "how do I stop the background task?",
            "what is the background task doing",
            "he said stop the background task",
            "tell Bob to stop the background task",
            "stop when the background task is done",
            "start a background task",
        ],
        false,
    );
    assert!(caught.is_empty(), "taken for the command: {caught:#?}");
}
