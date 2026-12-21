//! The cpal microphone backend (everywhere but Windows): cpal calls back on its own
//! thread with the device's format, which is mixed to mono, resampled to the
//! requested rate and sent as PCM16.

use super::resample::{f32_to_i16, resample, to_mono};
use super::source::{Chunks, MicSource, MicStatus, Ready};
use cc_core::{CoreError, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;

/// The cpal backend: open the stream, report it open, then keep it alive until
/// `stop` (cpal calls back on its own thread with the device's format).
pub(crate) struct Cpal;

impl MicSource for Cpal {
    fn run(self, device: &str, rate: u32, chunks: Chunks, stop: &AtomicBool, ready: Ready) {
        let stream = match open(device, rate, chunks) {
            Ok(s) => s,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let _ = ready.send(Ok(MicStatus::default()));
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        drop(stream);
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
