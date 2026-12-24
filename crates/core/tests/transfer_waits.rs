//! A step that waits to run (for his yes, for its announcement), and what is
//! known before the end.

mod transfer_common;

use cc_core::transfer::{How, Kind, State};
use transfer_common::*;

fn waiting() -> Run {
    let mut run = Run::new(Kind::Download, &[]);
    run.tracker.hold();
    run
}

#[test]
fn a_step_that_waits_is_not_given_up() {
    let mut run = waiting();
    assert_eq!(run.state(60.0), State::Waiting);
    assert_eq!(run.tracker.next_check(), None, "nothing is due meanwhile");
    let now = run.instant();
    run.tracker.ran(now);
    run.on(62.0, created("x.iso.crdownload", 0))
        .on(70.0, renamed("x.iso.crdownload", "x.iso", MB));
    run.ends(73.5, How::Finished, &["x.iso"], 0);
}

/// It ran, and its file was quicker than the word that it ran.
#[test]
fn a_file_that_comes_before_the_step_is_known_to_have_run_counts() {
    let mut run = waiting();
    run.on(30.0, created("x.pdf", 0))
        .on(30.1, closed("x.pdf", MB));
    run.goes_on(40.0);
    let now = run.instant();
    run.tracker.ran(now);
    run.ends(40.1, How::Finished, &["x.pdf"], 0);
}

#[test]
fn a_step_he_said_no_to_started_nothing() {
    let mut run = waiting();
    assert_eq!(run.state(20.0), State::Waiting);
    let now = run.instant();
    run.tracker.did_not_run(now);
    run.on(20.1, created("his.zip.crdownload", 0));
    run.ends(20.2, How::Nothing, &[], 0);
}

#[test]
fn all_whole_is_known_before_it_is_over() {
    let mut run = Run::new(Kind::Download, &[]);
    assert!(!run.tracker.is_whole());
    run.on(0.5, created("x.iso.crdownload", 0));
    assert!(!run.tracker.is_whole());
    run.on(9.0, renamed("x.iso.crdownload", "x.iso", MB));
    assert!(run.tracker.is_whole() && run.tracker.owns(&at("x.iso")));
    run.goes_on(9.5);
}

/// Another download already going when the step comes is written all the time;
/// when it was made tells it from the step's.
#[test]
fn one_made_just_before_the_step_is_not_its() {
    let mut run = Run::new(Kind::Download, &[seen("his.iso.crdownload", 5 * MB, -1)]);
    run.on(0.4, grew("his.iso.crdownload", 6 * MB))
        .on(0.5, created("x.pdf", 0))
        .on(0.6, closed("x.pdf", MB));
    run.ends(3.7, How::Finished, &["x.pdf"], 0);
}
