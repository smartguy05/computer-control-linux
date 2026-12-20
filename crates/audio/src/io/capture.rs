//! Microphone capture on a dedicated thread (cpal streams are not `Send`).

use super::resample::{f32_to_i16, resample, to_mono};
use super::source::{MicSource, MicStatus};
use cc_core::{CoreError, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;

/// A running microphone. Audio arrives as mono PCM16 chunks at the requested rate.
/// Recording stops when this is dropped.
pub struct Microphone {
    stop: Arc<AtomicBool>,
    #[allow(
        dead_code,
        reason = "red phase: Microphone::start_on does not run through the seam yet"
    )]
    status: MicStatus,
}

impl Drop for Microphone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Microphone {
    /// A handle that owns no device (tests).
    #[cfg(test)]
    pub(crate) fn dummy() -> Self {
        Self::dummy_with(MicStatus::default())
    }

    /// A handle that owns no device but reports `status` (tests).
    #[cfg(test)]
    pub(crate) fn dummy_with(status: MicStatus) -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            status,
        }
    }

    /// What the backend reported when the device opened.
    pub fn status(&self) -> MicStatus {
        todo!("Microphone::status")
    }

    /// Run `source` on the microphone's own thread: wait until it reports the device
    /// open (or its error), and stop it when the returned handle is dropped.
    #[allow(
        dead_code,
        reason = "red phase: Microphone::start_on does not run through the seam yet"
    )]
    pub(crate) fn start_with<S: MicSource>(
        source: S,
        device: &str,
        rate: u32,
    ) -> Result<(Self, mpsc::UnboundedReceiver<Vec<i16>>)> {
        let _ = (source, device, rate);
        todo!("Microphone::start_with")
    }

    /// Open the default input device.
    pub fn start(rate: u32) -> Result<(Self, mpsc::UnboundedReceiver<Vec<i16>>)> {
        Self::start_on("", rate)
    }

    /// Open the input device whose name contains `device` (empty = default).
    pub fn start_on(device: &str, rate: u32) -> Result<(Self, mpsc::UnboundedReceiver<Vec<i16>>)> {
        let device = device.to_string();
        let (tx, rx) = mpsc::unbounded_channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<()>>();
        let flag = stop.clone();
        std::thread::Builder::new()
            .name(cc_core::app::current().thread_name("mic"))
            .spawn(move || {
                let stream = match open(&device, rate, tx) {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));
                while !flag.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
                drop(stream);
            })
            .map_err(|e| CoreError::Audio(e.to_string()))?;
        ready_rx
            .recv()
            .map_err(|_| CoreError::Audio("microphone thread died".into()))??;
        Ok((
            Self {
                stop,
                status: MicStatus::default(),
            },
            rx,
        ))
    }
}

fn open(wanted: &str, rate: u32, tx: mpsc::UnboundedSender<Vec<i16>>) -> Result<cpal::Stream> {
    let device = super::device::find(true, wanted)?;
    let config = device
        .default_input_config()
        .map_err(|e| CoreError::Audio(e.to_string()))?;
    let channels = config.channels() as usize;
    let device_rate = config.sample_rate();
    let format = config.sample_format();
    let stream_config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, stream_config, channels, device_rate, rate, tx),
        SampleFormat::I16 => build::<i16>(&device, stream_config, channels, device_rate, rate, tx),
        SampleFormat::I32 => build::<i32>(&device, stream_config, channels, device_rate, rate, tx),
        SampleFormat::U16 => build::<u16>(&device, stream_config, channels, device_rate, rate, tx),
        other => Err(CoreError::Audio(format!(
            "unsupported microphone format {other:?}"
        ))),
    }?;
    stream.play().map_err(|e| CoreError::Audio(e.to_string()))?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    device_rate: u32,
    rate: u32,
    tx: mpsc::UnboundedSender<Vec<i16>>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                let floats: Vec<f32> = data.iter().map(|s| s.to_sample::<f32>()).collect();
                let mono = to_mono(&floats, channels);
                let _ = tx.send(f32_to_i16(&resample(&mono, device_rate, rate)));
            },
            |e| tracing::warn!("microphone: {e}"),
            None,
        )
        .map_err(|e| CoreError::Audio(e.to_string()))
}

#[cfg(test)]
#[allow(
    dead_code,
    reason = "red phase: Microphone::start_on does not run through the seam yet"
)]
mod tests {
    use super::super::source::{Chunks, Ready};
    use super::*;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// A backend that sends a few chunks, then waits for `stop` and records what it
    /// was asked for and that it stopped.
    struct Fake {
        fail: Option<&'static str>,
        status: MicStatus,
        chunks: Vec<Vec<i16>>,
        asked: Arc<Mutex<Option<(String, u32)>>>,
        stopped: Arc<AtomicBool>,
    }

    impl Fake {
        fn new(chunks: Vec<Vec<i16>>) -> Self {
            Self {
                fail: None,
                status: MicStatus::default(),
                chunks,
                asked: Arc::default(),
                stopped: Arc::default(),
            }
        }
    }

    impl MicSource for Fake {
        fn run(self, device: &str, rate: u32, chunks: Chunks, stop: &AtomicBool, ready: Ready) {
            *self.asked.lock().unwrap() = Some((device.to_string(), rate));
            if let Some(e) = self.fail {
                let _ = ready.send(Err(CoreError::Audio(e.into())));
                return;
            }
            let _ = ready.send(Ok(self.status));
            for c in self.chunks {
                let _ = chunks.send(c);
            }
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            self.stopped.store(true, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn a_backend_feeds_the_channel_with_what_it_was_asked_for() {
        let fake = Fake::new(vec![vec![1, 2, 3], vec![4]]);
        let asked = fake.asked.clone();
        let (mic, mut rx) = Microphone::start_with(fake, "C920", 16_000).unwrap();
        assert_eq!(rx.recv().await.unwrap(), vec![1, 2, 3]);
        assert_eq!(rx.recv().await.unwrap(), vec![4]);
        assert_eq!(
            asked.lock().unwrap().clone(),
            Some(("C920".to_string(), 16_000))
        );
        assert_eq!(mic.status(), MicStatus::default());
    }

    #[test]
    fn the_backend_status_is_kept() {
        let mut fake = Fake::new(vec![]);
        fake.status = MicStatus {
            os_echo_cancel: true,
        };
        let (mic, _rx) = Microphone::start_with(fake, "", 16_000).unwrap();
        assert!(mic.status().os_echo_cancel);
    }

    #[test]
    fn an_open_failure_is_returned() {
        let mut fake = Fake::new(vec![vec![1]]);
        fake.fail = Some("no microphone found");
        let err = Microphone::start_with(fake, "", 16_000)
            .err()
            .expect("open should fail")
            .to_string();
        assert!(err.contains("no microphone found"), "{err}");
    }

    #[test]
    fn dropping_the_microphone_stops_the_backend() {
        let fake = Fake::new(vec![]);
        let stopped = fake.stopped.clone();
        let (mic, _rx) = Microphone::start_with(fake, "", 16_000).unwrap();
        assert!(!stopped.load(Ordering::SeqCst));
        drop(mic);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !stopped.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(stopped.load(Ordering::SeqCst), "backend kept running");
    }

    #[test]
    fn a_handle_without_a_device_reports_no_os_echo_cancel() {
        assert!(!Microphone::dummy().status().os_echo_cancel);
        let on = MicStatus {
            os_echo_cancel: true,
        };
        assert_eq!(Microphone::dummy_with(on).status(), on);
    }
}
