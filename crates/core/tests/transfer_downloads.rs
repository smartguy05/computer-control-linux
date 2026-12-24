//! When a download is over, by what the browsers do to its files (the owner,
//! 2026-12-24: "it would be awesome if it could just be notified when the
//! download was complete").

mod transfer_common;

use cc_core::transfer::{FULL_BELOW, How, Kind, State};
use transfer_common::*;

fn download() -> Run {
    Run::new(Kind::Download, &[])
}

const ISO: &str = "FreeBSD-15.2-RELEASE-amd64-disc1.iso";

/// Chrome: a hidden name, a number, the name with `.crdownload`, the name.
#[test]
fn chrome_renames_its_partial_file_to_the_final_name() {
    let mut run = download();
    let named = format!("{ISO}.crdownload");
    run.on(0.4, created(".com.google.Chrome.x1Yz2Q", 0))
        .on(
            0.5,
            renamed(
                ".com.google.Chrome.x1Yz2Q",
                "Unconfirmed 7301.crdownload",
                0,
            ),
        )
        .goes_on(0.6)
        .on(0.9, renamed("Unconfirmed 7301.crdownload", &named, MB))
        .on(10.0, grew(&named, 300 * MB))
        .goes_on(20.0)
        .on(26.0, grew(&named, 1281 * MB))
        .on(26.5, closed(&named, 1281 * MB))
        .goes_on(26.6)
        .on(27.0, renamed(&named, ISO, 1281 * MB));
    run.ends(30.5, How::Finished, &[ISO], 0);
}

/// A partial file that its writer closed is not a finished one: Chrome checks
/// it first, or asks whether to keep it.
#[test]
fn a_closed_partial_file_is_not_finished() {
    let mut run = download();
    run.on(0.5, created("Unconfirmed 1.crdownload", 0))
        .on(5.0, closed("Unconfirmed 1.crdownload", 9 * MB))
        .goes_on(60.0);
}

/// Firefox: an empty file with the final name holds its place beside the
/// `.part`, which is renamed over it.
#[test]
fn firefox_puts_an_empty_file_beside_its_partial_one() {
    let mut run = download();
    run.on(0.3, created("mint.iso", 0))
        .on(0.3, closed("mint.iso", 0))
        .goes_on(0.4)
        .on(0.4, created("k3J9xQ.mint.iso.part", 0))
        .on(8.0, grew("k3J9xQ.mint.iso.part", 80 * MB))
        // The empty one has long been still: it is no finished file.
        .goes_on(30.0)
        .on(40.0, closed("k3J9xQ.mint.iso.part", 900 * MB))
        .on(40.0, renamed("k3J9xQ.mint.iso.part", "mint.iso", 900 * MB));
    run.ends(43.5, How::Finished, &["mint.iso"], 0);
}

/// The other partial names, each to its final one.
#[test]
fn every_known_partial_name_counts() {
    for partial in [
        "x.iso.part",
        "x.iso.crdownload",
        "x.iso.download",
        "x.iso.partial",
        "x.iso.opdownload",
        "x.iso.tmp",
        "X.ISO.CRDOWNLOAD",
    ] {
        let mut run = download();
        run.on(0.5, created(partial, 0))
            .on(9.0, grew(partial, MB))
            .goes_on(60.0)
            .on(61.0, renamed(partial, "x.iso", 2 * MB));
        run.ends(64.5, How::Finished, &["x.iso"], 0);
    }
}

/// wget and curl write under the final name: closed, and still for a moment.
#[test]
fn a_file_under_its_final_name_is_done_once_closed_and_still() {
    let mut run = download();
    run.on(0.5, created("x.iso", 0))
        .on(30.0, grew("x.iso", 500 * MB))
        .goes_on(45.0)
        .on(60.0, closed("x.iso", 900 * MB))
        .goes_on(61.0)
        // Opened again and written on: the wait starts again.
        .on(62.0, grew("x.iso", 910 * MB))
        .goes_on(66.0)
        .on(70.0, closed("x.iso", 950 * MB))
        .goes_on(72.0);
    run.ends(73.5, How::Finished, &["x.iso"], 0);
}

#[test]
fn a_different_final_name_is_the_one_told() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(9.0, renamed("x.iso.crdownload", "x (1).iso", MB));
    run.ends(12.5, How::Finished, &["x (1).iso"], 0);
}

/// Over a file he had: that is where it is now.
#[test]
fn a_download_may_replace_a_file_that_was_there() {
    let mut run = Run::new(Kind::Download, &[seen("x.iso", MB, -90_000)]);
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(9.0, renamed("x.iso.crdownload", "x.iso", 2 * MB));
    run.ends(12.5, How::Finished, &["x.iso"], 0);
}

/// His Downloads folder had an `Unconfirmed 499026.crdownload` of two days
/// before. Neither it nor another download already going is this step's.
#[test]
fn a_partial_file_from_before_the_step_is_not_its_download() {
    let old = "Unconfirmed 499026.crdownload";
    for event in [
        grew(old, 6 * MB),
        closed(old, 6 * MB),
        renamed(old, "win.iso", 6 * MB),
        removed(old),
    ] {
        let mut run = Run::new(Kind::Download, &[seen(old, 5 * MB, -2)]);
        run.on(1.0, event.clone());
        assert_eq!(run.state(2.0), State::Waiting, "{event:?}");
        run.ends(5.5, How::Nothing, &[], 0);
    }
}

/// The browser was quicker than the watch: made after the step, there already.
#[test]
fn a_partial_file_made_since_the_step_is_its_download() {
    let mut run = Run::new(Kind::Download, &[seen("x.iso.crdownload", 0, 0)]);
    run.goes_on(1.0)
        .on(9.0, renamed("x.iso.crdownload", "x.iso", MB));
    run.ends(12.5, How::Finished, &["x.iso"], 0);

    // So quick that all of it is there.
    let mut run = Run::new(Kind::Download, &[seen("small.pdf", MB, 0)]);
    run.ends(3.5, How::Finished, &["small.pdf"], 0);
}

#[test]
fn a_step_that_downloads_nothing_holds_nothing_up() {
    let mut run = download();
    assert_eq!(run.state(1.0), State::Waiting);
    assert!(run.tracker.next_check().is_some(), "it is looked at again");
    run.ends(5.5, How::Nothing, &[], 0);
}

/// What he fetches himself later is not the task's.
#[test]
fn a_file_that_comes_later_is_somebody_elses() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(20.0, created("his.zip.crdownload", 0))
        .on(30.0, renamed("x.iso.crdownload", "x.iso", MB));
    run.ends(33.5, How::Finished, &["x.iso"], 0);
}

#[test]
fn two_downloads_at_once_have_one_end() {
    let mut run = download();
    run.on(0.5, created("a.iso.crdownload", 0));
    let now = run.instant();
    run.on(8.0, grew("a.iso.crdownload", MB));
    run.tracker.another(now + std::time::Duration::from_secs(8));
    run.on(9.0, created("b.pdf.crdownload", 0))
        .on(10.0, renamed("b.pdf.crdownload", "b.pdf", MB))
        .goes_on(20.0)
        .on(60.0, renamed("a.iso.crdownload", "a.iso", 2 * MB))
        .goes_on(61.0);
    run.ends(63.5, How::Finished, &["b.pdf", "a.iso"], 0);
}

#[test]
fn one_of_two_that_stopped_is_not_hidden_by_the_other() {
    let mut run = download();
    run.on(0.5, created("a.iso.crdownload", 0))
        .on(0.6, created("b.pdf.crdownload", 0))
        .on(5.0, removed("a.iso.crdownload"))
        .goes_on(10.0)
        .on(20.0, renamed("b.pdf.crdownload", "b.pdf", MB));
    run.ends(23.5, How::Vanished, &["b.pdf"], 1);
}

#[test]
fn a_partial_file_that_goes_away_stopped_partway() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(9.0, grew("x.iso.crdownload", MB))
        .on(10.0, removed("x.iso.crdownload"))
        // Its finished file may come under its name a moment later.
        .goes_on(10.5);
    run.ends(13.5, How::Vanished, &[], 1);

    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(10.0, removed("x.iso.crdownload"))
        .on(10.4, created("x.iso", MB))
        .on(10.4, closed("x.iso", MB));
    run.ends(13.9, How::Finished, &["x.iso"], 0);
}

/// Firefox's cancel takes the empty file along.
#[test]
fn a_cancelled_firefox_download_leaves_nothing() {
    let mut run = download();
    run.on(0.3, created("mint.iso", 0))
        .on(0.4, created("k.mint.iso.part", 0))
        .on(9.0, removed("k.mint.iso.part"))
        .on(9.0, removed("mint.iso"));
    run.ends(12.5, How::Vanished, &[], 1);
}

#[test]
fn five_minutes_without_a_change_is_a_stall() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(10.0, grew("x.iso.crdownload", MB))
        .goes_on(309.0)
        // Slow is not stopped.
        .on(309.5, grew("x.iso.crdownload", MB + 1))
        .goes_on(609.0);
    run.ends(610.0, How::Stalled, &[], 1);
}

/// The same size again is no change.
#[test]
fn an_event_without_growth_does_not_put_off_the_stall() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(10.0, grew("x.iso.crdownload", MB))
        .on(200.0, grew("x.iso.crdownload", MB))
        .on(300.0, closed("x.iso.crdownload", MB));
    run.ends(310.5, How::Stalled, &[], 1);
}

#[test]
fn nothing_is_waited_for_for_ever() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0));
    let cap = 6.0 * 60.0 * 60.0;
    let mut secs = 60.0;
    while secs < cap {
        run.on(secs, grew("x.iso.crdownload", secs as u64 * MB));
        run.goes_on(secs);
        secs += 60.0;
    }
    run.ends(cap + 1.0, How::TooLong, &[], 1);
}

#[test]
fn a_full_disk_is_said_to_be_one() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(9.0, grew("x.iso.crdownload", MB))
        .on(10.0, removed("x.iso.crdownload"));
    run.free = Some(FULL_BELOW - 1);
    run.ends(13.5, How::DiskFull, &[], 1);

    // It is told once it stopped, not while it still goes on.
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(9.0, grew("x.iso.crdownload", MB));
    run.free = Some(FULL_BELOW - 1);
    run.goes_on(9.1);
    run.ends(309.5, How::DiskFull, &[], 1);

    // A finished file is one, however little room it left.
    let mut run = download();
    run.on(0.5, created("x.iso", 0))
        .on(9.0, closed("x.iso", MB));
    run.free = Some(0);
    run.ends(12.5, How::Finished, &["x.iso"], 0);
}

/// The timer is set for the next thing that can be due, not for every second.
#[test]
fn it_is_looked_at_only_when_something_may_be_due() {
    let mut run = download();
    run.on(0.5, created("x.iso.crdownload", 0))
        .on(10.0, grew("x.iso.crdownload", MB))
        .goes_on(10.0);
    let next = run.tracker.next_check().expect("the stall may come");
    let wait = next - run.instant();
    assert!(wait.as_secs() >= 60, "again in {wait:?}");
    assert!(wait.as_secs() <= 300, "again in {wait:?}");
}
