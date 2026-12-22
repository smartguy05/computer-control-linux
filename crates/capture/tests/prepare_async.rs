//! The screenshot's resize and JPEG encode run off the async runtime's workers
//! (`geometry::prepare_image_async`) with the same result as `prepare_image`.

use cc_capture::geometry;
use image::{DynamicImage, Rgb, RgbImage};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A busy picture (gradients, so the encoder has work), `w`×`h`.
fn picture(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
        Rgb([(x % 251) as u8, (y % 241) as u8, ((x * y) % 239) as u8])
    }))
}

#[tokio::test]
async fn the_result_is_the_same() {
    let img = picture(1920, 1080);
    let crop = Some((100, 50, 1600, 900));
    let sync = geometry::prepare_image(img.clone(), crop, 1568, 80).unwrap();
    let off = geometry::prepare_image_async(img, crop, 1568, 80)
        .await
        .unwrap();
    assert_eq!(off, sync);
}

#[tokio::test(flavor = "current_thread")]
async fn other_tasks_keep_running_meanwhile() {
    // One runtime thread: work done inline would stop the ticker until it ends.
    let ticks = Arc::new(AtomicUsize::new(0));
    let counter = ticks.clone();
    let ticker = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(2)).await;
            counter.fetch_add(1, Ordering::SeqCst);
        }
    });
    // Let the ticker start.
    tokio::time::sleep(Duration::from_millis(10)).await;
    let before = ticks.load(Ordering::SeqCst);
    let started = std::time::Instant::now();
    geometry::prepare_image_async(picture(3840, 2160), None, 1568, 80)
        .await
        .unwrap();
    let took = started.elapsed();
    let during = ticks.load(Ordering::SeqCst) - before;
    ticker.abort();
    // Work done inline would allow no tick at all. A few are proof enough: how
    // many depends on the system's timer (about 15 ms on Windows, not 2 ms).
    assert!(
        during >= 3,
        "{during} ticks in {took:?}: the encode held up the runtime"
    );
}

#[tokio::test]
async fn a_bad_crop_is_handled_as_before() {
    let img = picture(200, 100);
    let sync = geometry::prepare_image(img.clone(), Some((500, 500, 10, 10)), 1568, 80).unwrap();
    let off = geometry::prepare_image_async(img, Some((500, 500, 10, 10)), 1568, 80)
        .await
        .unwrap();
    assert_eq!(off, sync);
}
