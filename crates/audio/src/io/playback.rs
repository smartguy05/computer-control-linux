//! Speaker output on a dedicated thread with a shared queue, so speech can be
//! interrupted (barge-in) by clearing the queue. How long an idle speaker takes
//! to start a line is logged (`voice timing: speaker start N ms`, [`StartClock`]).

use super::resample::{i16_to_f32, resample};
use super::start::StartClock;
use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the device thread and the callers share.
#[derive(Default)]
struct Queue {
    samples: VecDeque<f32>,
    start: StartClock,
    /// A start measured by the device callback, logged by the next caller (never
    /// from the callback itself).
    started: Option<Duration>,
}

type Shared = Arc<Mutex<Queue>>;

/// The default output device. Cheap to clone.
#[derive(Clone)]
pub struct Speaker {
    queue: Shared,
    rate: u32,
    stop: Arc<AtomicBool>,
}

impl Speaker {
    /// Open the default output device.
    pub fn open() -> Result<Self> {
        Self::open_on("")
    }

    /// Open the output device whose name contains `device` (empty = default).
    pub fn open_on(device: &str) -> Result<Self> {
        let device = device.to_string();
        let queue = Shared::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<u32>>();
        let (q, flag) = (queue.clone(), stop.clone());
        std::thread::Builder::new()
            .name(cc_core::app::current().thread_name("speaker"))
            .spawn(move || match open(&device, q) {
                Ok((stream, rate)) => {
                    let _ = ready_tx.send(Ok(rate));
                    while !flag.load(Ordering::SeqCst) {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    drop(stream);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            })
            .map_err(|e| CoreError::Audio(e.to_string()))?;
        let rate = ready_rx
            .recv()
            .map_err(|_| CoreError::Audio("speaker thread died".into()))??;
        Ok(Self { queue, rate, stop })
    }

    /// Queue a clip (resampled to the device rate).
    pub fn play(&self, clip: &AudioClip) {
        self.push(&clip.samples, clip.sample_rate);
    }

    /// Queue raw PCM16 at `rate` (used for streaming live audio).
    pub fn push(&self, pcm: &[i16], rate: u32) {
        let samples = resample(&i16_to_f32(pcm), rate, self.rate);
        let mut q = self.queue.lock().unwrap();
        let was_empty = q.samples.is_empty();
        q.start.queued(Instant::now(), was_empty);
        q.samples.extend(samples);
        log_start(&mut q);
    }

    /// Stop speaking immediately.
    pub fn interrupt(&self) {
        let mut q = self.queue.lock().unwrap();
        q.samples.clear();
        q.start.cleared();
    }

    pub fn is_playing(&self) -> bool {
        let mut q = self.queue.lock().unwrap();
        log_start(&mut q);
        !q.samples.is_empty()
    }

    /// Wait until the queue drains (or `interrupt` is called).
    pub async fn wait(&self) {
        while self.is_playing() {
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        }
    }

    /// Close the device thread.
    pub fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn log_start(q: &mut Queue) {
    if let Some(took) = q.started.take() {
        tracing::info!("voice timing: speaker start {} ms", took.as_millis());
    }
}

fn open(wanted: &str, queue: Shared) -> Result<(cpal::Stream, u32)> {
    let device = super::device::find(false, wanted)?;
    let config = device
        .default_output_config()
        .map_err(|e| CoreError::Audio(e.to_string()))?;
    let channels = config.channels() as usize;
    let rate = config.sample_rate();
    let format = config.sample_format();
    let sc: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, sc, channels, queue),
        SampleFormat::I16 => build::<i16>(&device, sc, channels, queue),
        SampleFormat::I32 => build::<i32>(&device, sc, channels, queue),
        SampleFormat::U16 => build::<u16>(&device, sc, channels, queue),
        other => Err(CoreError::Audio(format!(
            "unsupported speaker format {other:?}"
        ))),
    }?;
    stream.play().map_err(|e| CoreError::Audio(e.to_string()))?;
    Ok((stream, rate))
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    queue: Shared,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], _| {
                let mut q = queue.lock().unwrap();
                if !q.samples.is_empty()
                    && let Some(took) = q.start.played(Instant::now())
                {
                    q.started = Some(took);
                }
                for frame in out.chunks_mut(channels) {
                    let v = q.samples.pop_front().unwrap_or(0.0);
                    for s in frame {
                        *s = T::from_sample(v);
                    }
                }
            },
            |e| tracing::warn!("speaker: {e}"),
            None,
        )
        .map_err(|e| CoreError::Audio(e.to_string()))
}
