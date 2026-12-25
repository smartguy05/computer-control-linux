//! Speaker output on a dedicated thread with a shared queue, so speech can be
//! interrupted (barge-in) by clearing the queue. How long an idle speaker takes
//! to start a line is logged (`voice timing: speaker start N ms`, [`StartClock`]).
//! When its last sound really leaves the device is kept too ([`Speaker::sounding`],
//! `sounding.rs`): a listener must not take the end of a line for the user.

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
    /// When the last real sample handed to the device leaves the speaker.
    sounding_until: Option<Instant>,
    /// Held still: the device plays silence and the queue waits
    /// ([`Speaker::pause`]).
    paused: bool,
}

impl Queue {
    /// The next sample for the device: none while paused or empty (the
    /// device then plays silence), and a paused queue keeps its samples.
    fn next(&mut self) -> Option<f32> {
        if self.paused {
            return None;
        }
        self.samples.pop_front()
    }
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

    /// A speaker without a device: nothing takes what is queued, so nothing is
    /// heard. For tests of what is said and when, with clips that are empty.
    #[doc(hidden)]
    pub fn silent() -> Self {
        Self {
            queue: Shared::default(),
            rate: 16_000,
            stop: Arc::default(),
        }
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

    /// Hold the queue still (`true`): silence comes out and what is queued
    /// waits, until `pause(false)` lets it go on from where it held. An
    /// [`interrupt`](Self::interrupt) meanwhile still clears it.
    pub fn pause(&self, on: bool) {
        self.queue.lock().unwrap().paused = on;
    }

    /// Samples are still queued (the device has not taken them all yet).
    pub fn is_playing(&self) -> bool {
        let mut q = self.queue.lock().unwrap();
        log_start(&mut q);
        !q.samples.is_empty()
    }

    /// Sound is still coming out: samples are queued, or the device still
    /// plays the ones it took (its latency, `sounding.rs`). Stays true for
    /// that moment after [`interrupt`](Self::interrupt) too.
    pub fn sounding(&self) -> bool {
        let mut q = self.queue.lock().unwrap();
        log_start(&mut q);
        !q.samples.is_empty() || super::sounding::still(q.sounding_until, Instant::now())
    }

    /// When the last sound handed to the device leaves the speaker (`None`
    /// before anything played).
    pub fn sounding_until(&self) -> Option<Instant> {
        self.queue.lock().unwrap().sounding_until
    }

    /// Wait until the queue drains (or `interrupt` is called) and the last
    /// sound has left the speaker.
    pub async fn wait(&self) {
        while self.sounding() {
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
        SampleFormat::F32 => build::<f32>(&device, sc, channels, rate, queue),
        SampleFormat::I16 => build::<i16>(&device, sc, channels, rate, queue),
        SampleFormat::I32 => build::<i32>(&device, sc, channels, rate, queue),
        SampleFormat::U16 => build::<u16>(&device, sc, channels, rate, queue),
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
    rate: u32,
    queue: Shared,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                let now = Instant::now();
                let mut q = queue.lock().unwrap();
                if !q.samples.is_empty()
                    && !q.paused
                    && let Some(took) = q.start.played(now)
                {
                    q.started = Some(took);
                }
                let mut real = 0;
                for frame in out.chunks_mut(channels) {
                    let v = match q.next() {
                        Some(v) => {
                            real += 1;
                            v
                        }
                        None => 0.0,
                    };
                    for s in frame {
                        *s = T::from_sample(v);
                    }
                }
                if real > 0 {
                    let stamp = info.timestamp();
                    let latency = stamp.playback.duration_since(stamp.callback);
                    q.sounding_until = Some(super::sounding::ends(now, latency, real, rate));
                }
            },
            |e| tracing::warn!("speaker: {e}"),
            None,
        )
        .map_err(|e| CoreError::Audio(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_queue_plays_silence_and_goes_on_where_it_held() {
        let mut q = Queue::default();
        q.samples.extend([0.1, 0.2, 0.3]);
        assert_eq!(q.next(), Some(0.1));
        q.paused = true;
        assert_eq!(q.next(), None, "silence while paused");
        assert_eq!(q.next(), None);
        assert_eq!(q.samples.len(), 2, "nothing is lost");
        q.paused = false;
        assert_eq!(q.next(), Some(0.2), "it goes on where it held");
    }
}
