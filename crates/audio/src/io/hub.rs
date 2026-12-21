//! One long-lived microphone shared by everything that listens (wake word, command
//! recording, live voice). Opening and closing the mic per utterance makes Bluetooth
//! headsets flip into "call" mode and back (and announce it), so the mic stays open.

use super::capture::Microphone;
use super::source::MicStatus;
use cc_core::Result;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

type Subscribers = Arc<Mutex<Vec<mpsc::UnboundedSender<Vec<i16>>>>>;

/// Fans one microphone out to any number of subscribers. Cheap to clone; the mic
/// closes when the last clone is dropped.
#[derive(Clone)]
pub struct MicHub {
    subscribers: Subscribers,
    rate: u32,
    _mic: Arc<Microphone>,
}

impl MicHub {
    /// Open the input device whose name contains `device` (empty = default).
    pub fn start(device: &str, rate: u32) -> Result<Self> {
        let (mic, chunks) = Microphone::start_on(device, rate)?;
        Ok(Self::from_chunks(chunks, rate, Arc::new(mic)))
    }

    fn from_chunks(
        mut chunks: mpsc::UnboundedReceiver<Vec<i16>>,
        rate: u32,
        mic: Arc<Microphone>,
    ) -> Self {
        let subscribers: Subscribers = Arc::default();
        let subs = subscribers.clone();
        tokio::spawn(async move {
            while let Some(chunk) = chunks.recv().await {
                subs.lock()
                    .unwrap()
                    .retain(|tx| tx.send(chunk.clone()).is_ok());
            }
        });
        Self {
            subscribers,
            rate,
            _mic: mic,
        }
    }

    /// Audio from now on, mono PCM16 at [`MicHub::rate`]. Drop the receiver to stop.
    pub fn subscribe(&self) -> mpsc::UnboundedReceiver<Vec<i16>> {
        let (tx, rx) = mpsc::unbounded_channel();
        self.subscribers.lock().unwrap().push(tx);
        rx
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// What the microphone backend reported when it opened.
    pub fn status(&self) -> MicStatus {
        self._mic.status()
    }

    /// True if the operating system cancels the default speaker's playback from
    /// the microphone (only ever on Windows). When false, the app must keep to the
    /// keyword-only fallback while it talks (spec §4.4). With a configured output
    /// device, ask [`MicHub::os_echo_cancel_for`] instead.
    pub fn os_echo_cancel(&self) -> bool {
        self.status().os_echo_cancel
    }

    /// True if the OS cancels the playback of a `Speaker` opened on
    /// `output_device` (empty = the default); see [`MicStatus::os_echo_cancel_for`].
    pub fn os_echo_cancel_for(&self, output_device: &str) -> bool {
        self.status().os_echo_cancel_for(output_device)
    }

    #[cfg(test)]
    fn fake(rate: u32) -> (Self, mpsc::UnboundedSender<Vec<i16>>) {
        Self::fake_with(rate, MicStatus::default())
    }

    #[cfg(test)]
    fn fake_with(rate: u32, status: MicStatus) -> (Self, mpsc::UnboundedSender<Vec<i16>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (
            Self::from_chunks(rx, rate, Arc::new(Microphone::dummy_with(status))),
            tx,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn every_subscriber_gets_audio_and_dropped_ones_are_pruned() {
        let (hub, mic) = MicHub::fake(16_000);
        let mut a = hub.subscribe();
        let b = hub.subscribe();
        drop(b);
        mic.send(vec![1, 2]).unwrap();
        assert_eq!(a.recv().await.unwrap(), vec![1, 2]);
        let mut c = hub.subscribe();
        mic.send(vec![3]).unwrap();
        assert_eq!(a.recv().await.unwrap(), vec![3]);
        assert_eq!(c.recv().await.unwrap(), vec![3]);
        assert_eq!(hub.subscribers.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn reports_the_microphone_status() {
        let (hub, _mic) = MicHub::fake(16_000);
        assert!(!hub.os_echo_cancel());
        assert_eq!(hub.status(), MicStatus::default());
        let on = MicStatus {
            os_echo_cancel: true,
        };
        let (hub, _mic) = MicHub::fake_with(16_000, on);
        assert!(hub.os_echo_cancel());
        assert_eq!(hub.clone().status(), on);
    }

    #[tokio::test]
    async fn os_echo_cancel_is_only_claimed_for_the_default_speaker() {
        let on = MicStatus {
            os_echo_cancel: true,
        };
        let (hub, _mic) = MicHub::fake_with(16_000, on);
        assert!(hub.os_echo_cancel_for(""));
        assert!(!hub.os_echo_cancel_for("USB Speaker"));
        let (hub, _mic) = MicHub::fake(16_000);
        assert!(!hub.os_echo_cancel_for(""));
    }
}
