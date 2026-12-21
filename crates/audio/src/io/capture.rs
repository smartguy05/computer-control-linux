//! Microphone capture on a dedicated thread (cpal streams are not `Send`).

use super::resample::{f32_to_i16, resample, to_mono};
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
        Self {
            stop: Arc::new(AtomicBool::new(false)),
        }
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
        Ok((Self { stop }, rx))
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
