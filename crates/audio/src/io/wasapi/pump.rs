//! The WASAPI microphone's read loop, apart from COM so its tests run on Linux.
//!
//! The engine signals an event when packets are ready, but an endpoint that is
//! removed or invalidated (a USB or Bluetooth mic unplugged) stops signalling it.
//! So the loop drains after every wait, timed out or not: on a dead device the
//! drain's `GetNextPacketSize` fails with AUDCLNT_E_DEVICE_INVALIDATED, and the loop
//! returns that error. The caller logs it and ends the thread, which closes the
//! chunk channel so listeners see the microphone is gone.

use super::format::packet_pcm16;
use crate::io::source::Chunks;
use cc_core::Result;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long one wait for the engine's event may take before `stop` is checked.
const WAIT_MS: u32 = 100;

/// A capture stream as the loop sees it.
pub(crate) trait Packets {
    /// Wait up to `ms` for the engine's event; true if it was signalled.
    fn wait(&self, ms: u32) -> bool;
    /// Hand every waiting packet to `f` as (bytes, frames, flags).
    fn drain(&self, f: impl FnMut(&[u8], usize, u32)) -> Result<()>;
}

/// Read packets into `chunks` until `stop` is set (Ok) or the device fails (Err).
pub(crate) fn pump(packets: &impl Packets, chunks: &Chunks, stop: &AtomicBool) -> Result<()> {
    while !stop.load(Ordering::SeqCst) {
        // A timeout still drains: it is how an invalidated device is noticed.
        let _signalled = packets.wait(WAIT_MS);
        packets.drain(|bytes, frames, flags| {
            let chunk = packet_pcm16(bytes, frames, flags);
            if !chunk.is_empty() {
                let _ = chunks.send(chunk);
            }
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::CoreError;
    use std::cell::{Cell, RefCell};
    use tokio::sync::mpsc;

    /// What one drain hands over: the packets' bytes, or the device's failure.
    type Drain = Result<Vec<Vec<u8>>>;

    /// Plays back a script of (signalled, drain outcome) steps, then sets `stop`.
    struct Script<'a> {
        steps: RefCell<Vec<(bool, Drain)>>,
        current: RefCell<Option<Drain>>,
        stop: &'a AtomicBool,
        drains: Cell<usize>,
    }

    impl<'a> Script<'a> {
        fn new(mut steps: Vec<(bool, Drain)>, stop: &'a AtomicBool) -> Self {
            steps.reverse();
            Self {
                steps: RefCell::new(steps),
                current: RefCell::new(None),
                stop,
                drains: Cell::new(0),
            }
        }
    }

    impl Packets for Script<'_> {
        fn wait(&self, _ms: u32) -> bool {
            match self.steps.borrow_mut().pop() {
                Some((signalled, outcome)) => {
                    *self.current.borrow_mut() = Some(outcome);
                    signalled
                }
                None => {
                    self.stop.store(true, Ordering::SeqCst);
                    *self.current.borrow_mut() = Some(Ok(vec![]));
                    false
                }
            }
        }

        fn drain(&self, mut f: impl FnMut(&[u8], usize, u32)) -> Result<()> {
            self.drains.set(self.drains.get() + 1);
            for packet in self.current.borrow_mut().take().unwrap()? {
                f(&packet, packet.len() / 2, 0);
            }
            Ok(())
        }
    }

    fn gone() -> CoreError {
        CoreError::Audio("GetNextPacketSize failed: 0x88890004".into())
    }

    #[test]
    fn signalled_packets_become_chunks_until_stop() {
        let stop = AtomicBool::new(false);
        let script = Script::new(vec![(true, Ok(vec![vec![1, 0, 2, 0]]))], &stop);
        let (tx, mut rx) = mpsc::unbounded_channel();
        pump(&script, &tx, &stop).unwrap();
        assert_eq!(rx.try_recv().unwrap(), vec![1, 2]);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_device_that_stops_signalling_is_still_noticed() {
        let stop = AtomicBool::new(false);
        let script = Script::new(vec![(false, Ok(vec![])), (false, Err(gone()))], &stop);
        let (tx, _rx) = mpsc::unbounded_channel();
        let err = pump(&script, &tx, &stop).expect_err("an invalidated device must end the loop");
        assert!(err.to_string().contains("0x88890004"), "{err}");
        assert_eq!(script.drains.get(), 2, "timeouts must drain too");
    }

    #[test]
    fn a_set_stop_ends_the_loop_without_reading() {
        let stop = AtomicBool::new(true);
        let script = Script::new(vec![(true, Err(gone()))], &stop);
        let (tx, _rx) = mpsc::unbounded_channel();
        pump(&script, &tx, &stop).unwrap();
        assert_eq!(script.drains.get(), 0);
    }
}
