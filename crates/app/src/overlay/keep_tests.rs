//! When the overlay is connected, let go and tried again: a scripted extension
//! and tokio's paused clock, no bus.

use super::*;
use cc_assistant::{OverlayCaps, OverlaySink};
use cc_core::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

struct Nothing;

#[async_trait::async_trait]
impl OverlaySink for Nothing {
    async fn set_state(&self, _: &str) -> Result<()> {
        Ok(())
    }
    async fn caption(&self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    async fn highlight(&self, _: f64, _: f64, _: f64, _: f64, _: &str) -> Result<()> {
        Ok(())
    }
    async fn pointer(&self, _: f64, _: f64) -> Result<()> {
        Ok(())
    }
    async fn clear_annotations(&self) -> Result<()> {
        Ok(())
    }
    async fn review(&self, _: u64, _: &str, _: &str, _: u32) -> Result<()> {
        Ok(())
    }
    async fn ask(&self, _: u64, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    async fn dismiss(&self, _: u64) -> Result<()> {
        Ok(())
    }
    async fn show_entry(&self) -> Result<()> {
        Ok(())
    }
    async fn card(&self, _: u64, _: &str, _: &str, _: &[String]) -> Result<()> {
        Ok(())
    }
    async fn set_background(&self, _: u32) -> Result<()> {
        Ok(())
    }
    async fn annotate(&self, _: &str) -> Result<()> {
        Ok(())
    }
    async fn show_image(&self, _: u64, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    async fn set_privacy(&self, _: &str) -> Result<()> {
        Ok(())
    }
}

struct Rig {
    owners: UnboundedSender<bool>,
    link: OverlayLink,
    tries: Arc<AtomicU32>,
    task: tokio::task::JoinHandle<()>,
}

/// An extension that answers from the `answers`th try on.
fn rig(answers: u32) -> Rig {
    let (owners, rx) = unbounded_channel();
    let link = OverlayLink::default();
    let tries = Arc::new(AtomicU32::new(0));
    let count = tries.clone();
    let task = tokio::spawn(keep_connected(rx, link.clone(), move || {
        let n = count.fetch_add(1, Ordering::SeqCst) + 1;
        async move {
            let sink: Arc<dyn OverlaySink> = Arc::new(Nothing);
            (n >= answers).then(|| (sink, OverlayCaps::default()))
        }
    }));
    Rig {
        owners,
        link,
        tries,
        task,
    }
}

impl Rig {
    async fn told(&self, owned: bool) {
        self.owners.send(owned).expect("it still watches");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    fn tries(&self) -> u32 {
        self.tries.load(Ordering::SeqCst)
    }
    fn up(&self) -> bool {
        self.link.current().is_some()
    }
}

/// Locked for an hour: nothing is tried; unlocked: connected at once.
#[tokio::test(start_paused = true)]
async fn it_connects_as_the_extension_appears_and_never_before() {
    let r = rig(1);
    r.told(false).await;
    tokio::time::sleep(Duration::from_secs(3600)).await;
    assert_eq!((r.tries(), r.up()), (0, false));
    r.told(true).await;
    assert_eq!((r.tries(), r.up()), (1, true));
    tokio::time::sleep(Duration::from_secs(3600)).await;
    assert_eq!(r.tries(), 1, "once is enough");
}

#[tokio::test(start_paused = true)]
async fn it_lets_go_and_comes_back_with_the_extension() {
    let r = rig(1);
    r.told(true).await;
    r.told(false).await;
    assert!(!r.up());
    r.told(true).await;
    assert_eq!((r.tries(), r.up()), (2, true));
    // The shell started again: a new one, which shows nothing yet.
    r.told(true).await;
    assert_eq!((r.tries(), r.up()), (3, true));
}

#[tokio::test(start_paused = true)]
async fn one_that_does_not_answer_yet_is_tried_again_slowly() {
    let r = rig(3);
    r.told(true).await;
    assert_eq!((r.tries(), r.up()), (1, false));
    tokio::time::sleep(AGAIN * 2).await;
    assert_eq!((r.tries(), r.up()), (3, true));
    // It goes while it is tried: no more tries.
    let r = rig(100);
    r.told(true).await;
    r.told(false).await;
    let before = r.tries();
    tokio::time::sleep(AGAIN * 5).await;
    assert_eq!(r.tries(), before);
}

#[tokio::test(start_paused = true)]
async fn it_ends_with_the_bus() {
    let r = rig(1);
    drop(r.owners);
    r.task.await.unwrap();
}
