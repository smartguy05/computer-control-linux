//! When a copy, a move or unpacking is over ("Same with transferring files and
//! similar actions"): many files, one end.

mod transfer_common;

use cc_core::transfer::{How, Kind, State};
use transfer_common::*;

fn copy() -> Run {
    Run::new(Kind::Copy, &[])
}

#[test]
fn a_copy_of_many_files_has_one_end_with_all_of_them() {
    let mut run = copy();
    let names: Vec<String> = (0..40).map(|n| format!("Trip/{n:02}.jpg")).collect();
    let mut secs = 0.2;
    for name in &names {
        run.on(secs, created(name, 0))
            .on(secs + 0.5, closed(name, 4 * MB))
            .goes_on(secs + 0.5);
        secs += 2.0;
    }
    // Longer than `appear`: they belong together by following each other.
    let last = secs - 1.5;
    run.goes_on(last + 2.0);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    run.ends(last + 3.5, How::Finished, &names, 0);
}

/// `cp` of one big file keeps it open: still is not the same as done.
#[test]
fn a_file_still_open_is_not_done_however_still_it_is() {
    let mut run = copy();
    run.on(0.2, created("film.mkv", 0))
        .on(5.0, grew("film.mkv", 100 * MB))
        .goes_on(120.0)
        .on(121.0, closed("film.mkv", 900 * MB))
        .goes_on(123.0);
    run.ends(124.5, How::Finished, &["film.mkv"], 0);
}

/// rsync writes under a hidden name and renames.
#[test]
fn rsync_is_done_under_the_final_name() {
    let mut run = copy();
    run.on(0.2, created(".film.mkv.Ab12Cd", 0))
        .on(9.0, closed(".film.mkv.Ab12Cd", 9 * MB))
        .on(9.0, renamed(".film.mkv.Ab12Cd", "film.mkv", 9 * MB));
    run.ends(12.5, How::Finished, &["film.mkv"], 0);
}

/// An empty file can be all there is to it.
#[test]
fn an_empty_file_of_a_copy_is_whole_once_closed() {
    let mut run = copy();
    run.on(0.2, created("a.txt", 0))
        .on(0.2, closed("a.txt", 0))
        .on(0.3, created("b.txt", 0))
        .on(0.4, closed("b.txt", 5));
    run.ends(3.9, How::Finished, &["a.txt", "b.txt"], 0);
}

#[test]
fn what_comes_after_the_end_is_another_operation() {
    let mut run = copy();
    run.on(0.2, created("a.txt", 5)).on(0.2, closed("a.txt", 5));
    run.ends(3.5, How::Finished, &["a.txt"], 0);
    run.on(100.0, created("b.txt", 5));
    assert_eq!(run.over(101.0).files, [at("a.txt")]);
}

/// One that somebody was writing anyway, or writes much later.
#[test]
fn a_file_that_was_there_is_not_copied() {
    for (before, at) in [(-1, 1.0), (-60, 30.0)] {
        let mut run = Run::new(Kind::Copy, &[seen("notes.txt", 5, before)]);
        run.on(at, grew("notes.txt", 9))
            .on(at + 0.1, closed("notes.txt", 9));
        assert_eq!(run.state(at + 1.0), State::Waiting, "{before} {at}");
        run.ends(90.5, How::Nothing, &[], 0);
    }
}

/// "Copy it to my backup folder again": the old copy is written over, which
/// makes no new file.
#[test]
fn a_copy_over_an_old_one_is_followed() {
    let there = [seen("film.mkv", 900 * MB, -90_000), seen("a.txt", 5, -60)];
    let mut run = Run::new(Kind::Copy, &there);
    run.on(1.0, grew("film.mkv", 200 * MB))
        .goes_on(60.0)
        .on(120.0, closed("film.mkv", 900 * MB))
        // As long as before.
        .on(121.0, closed("a.txt", 5));
    run.ends(124.5, How::Finished, &["film.mkv", "a.txt"], 0);
}

/// Written over before the watch had begun: known when the command names it.
#[test]
fn a_quick_copy_over_a_named_file_counts() {
    let mut there = seen("a.txt", 5, -90_000);
    there.changed += std::time::Duration::from_secs(90_000);
    let mut run = Run::typed(Kind::Copy, true, std::slice::from_ref(&there));
    run.ends(3.5, How::Finished, &["a.txt"], 0);
    let mut run = Run::typed(Kind::Copy, false, &[there]);
    run.ends(90.5, How::Nothing, &[], 0);
}

#[test]
fn a_copy_that_was_cancelled_or_stopped_says_so() {
    let mut run = copy();
    run.on(0.2, created("a.txt", 0))
        .on(0.3, closed("a.txt", 5))
        .on(0.4, created("film.mkv", 0))
        .on(3.0, grew("film.mkv", MB))
        .on(9.0, removed("film.mkv"));
    run.ends(12.5, How::Vanished, &["a.txt"], 1);

    // The stick was pulled out.
    let mut run = copy();
    run.on(0.2, created("film.mkv", 0))
        .on(9.0, grew("film.mkv", MB))
        .goes_on(300.0);
    run.ends(309.5, How::Stalled, &[], 1);
}

/// Deleting a file that was copied is no failure of the copy.
#[test]
fn a_finished_file_may_go() {
    let mut run = copy();
    run.on(0.2, created("a.txt", 0))
        .on(0.3, closed("a.txt", 5))
        .on(0.4, created("b.txt", 0))
        .on(0.5, closed("b.txt", 5))
        .on(1.0, removed("a.txt"));
    run.ends(4.5, How::Finished, &["b.txt"], 0);
}
