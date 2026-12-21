//! Reads frames from the RemoteDesktop session's ScreenCast streams over PipeWire.
//!
//! This replaces the Screenshot portal, which on GNOME flashes the screen and plays
//! the shutter sound every time. PipeWire objects are not `Send`, so they live on one
//! dedicated thread. Frames are copied out only when a screenshot is wanted (plus a
//! slow refresh), so an idle desktop costs next to nothing.

use cc_capture::frame::{Frame, PixelFormat};
use cc_core::{CoreError, Result};
use pipewire as pw;
use pw::spa;
use pw::spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::pod::{Pod, Value, object, property, serialize::PodSerializer};
use pw::spa::utils::{Fraction, Rectangle, SpaTypes};
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::fresh::{Pick, ended_error, pick, stream_ended};

/// Copy a frame at least this often even when nobody asked, so a first screenshot
/// after a quiet period is never older than this.
const REFRESH: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Shared {
    /// Latest frame and its sequence number, per PipeWire node.
    frames: Mutex<HashMap<u32, (u64, Frame)>>,
    /// Bumped by `grab` to ask every stream for a fresh copy.
    wanted: AtomicU64,
    seq: AtomicU64,
    /// GNOME ended the stream or the session (seen after the screen locked): the
    /// frames held are stale, often black, and no new ones will come.
    ended: AtomicBool,
}

/// Which PipeWire daemon to read from.
enum Remote {
    /// The portal's restricted remote (OpenPipeWireRemote).
    Fd(OwnedFd),
    /// The user's own daemon: Mutter's private ScreenCast API (the back desk)
    /// publishes its nodes there.
    Default,
}

/// Messages to the PipeWire thread.
enum Cmd {
    Quit,
}

/// A running capture. Dropping it stops the PipeWire thread.
pub struct ScreenCapture {
    shared: Arc<Shared>,
    cmd: Option<pw::channel::Sender<Cmd>>,
    thread: Option<std::thread::JoinHandle<()>>,
    nodes: Vec<u32>,
}

fn err(what: &str, e: impl std::fmt::Display) -> CoreError {
    CoreError::Desktop(format!("{what}: {e}"))
}

fn pixel_format(f: VideoFormat) -> Option<PixelFormat> {
    Some(match f {
        VideoFormat::BGRx | VideoFormat::BGRA => PixelFormat::Bgrx,
        VideoFormat::RGBx | VideoFormat::RGBA => PixelFormat::Rgbx,
        VideoFormat::xRGB => PixelFormat::Xrgb,
        VideoFormat::xBGR => PixelFormat::Xbgr,
        _ => return None,
    })
}

/// The formats we can read: 32-bit RGB in any byte order, in shared memory.
fn format_param() -> Vec<u8> {
    let obj = object! {
        SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        property!(FormatProperties::MediaType, Id, MediaType::Video),
        property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        property!(
            FormatProperties::VideoFormat,
            Choice, Enum, Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx, VideoFormat::RGBx, VideoFormat::xRGB,
            VideoFormat::xBGR, VideoFormat::BGRA, VideoFormat::RGBA,
        ),
        property!(
            FormatProperties::VideoSize,
            Choice, Range, Rectangle,
            Rectangle { width: 1920, height: 1080 },
            Rectangle { width: 1, height: 1 },
            Rectangle { width: 16384, height: 16384 }
        ),
        property!(
            FormatProperties::VideoFramerate,
            Choice, Range, Fraction,
            Fraction { num: 10, denom: 1 },
            Fraction { num: 0, denom: 1 },
            Fraction { num: 60, denom: 1 }
        ),
    };
    PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &Value::Object(obj))
        .map(|(c, _)| c.into_inner())
        .unwrap_or_default()
}

struct StreamState {
    node: u32,
    info: Option<(u32, u32, PixelFormat)>,
    seen_want: u64,
    last_copy: Option<Instant>,
    shared: Arc<Shared>,
}

impl StreamState {
    fn on_format(&mut self, param: &Pod) {
        let mut info = VideoInfoRaw::new();
        if info.parse(param).is_err() {
            return;
        }
        let size = info.size();
        tracing::debug!(
            "screen cast node {}: {:?} {}x{}",
            self.node,
            info.format(),
            size.width,
            size.height
        );
        self.info = pixel_format(info.format()).map(|f| (size.width, size.height, f));
        if self.info.is_none() {
            tracing::warn!("screen cast: unsupported pixel format {:?}", info.format());
        }
    }

    fn should_copy(&self) -> bool {
        let wanted = self.shared.wanted.load(Ordering::SeqCst);
        wanted > self.seen_want || self.last_copy.is_none_or(|t| t.elapsed() >= REFRESH)
    }

    fn on_frame(&mut self, stream: &pw::stream::Stream) {
        let Some(mut buffer) = stream.dequeue_buffer() else {
            return;
        };
        let Some((width, height, format)) = self.info else {
            return;
        };
        if !self.should_copy() {
            return;
        }
        let datas = buffer.datas_mut();
        let Some(d) = datas.first_mut() else { return };
        let (offset, size, stride) = {
            let c = d.chunk();
            (c.offset() as usize, c.size() as usize, c.stride())
        };
        tracing::trace!(
            "screen cast node {}: buffer {:?} offset {offset} size {size} stride {stride} mapped {}",
            self.node,
            d.type_(),
            d.data().map_or(0, |b| b.len())
        );
        let Some(bytes) = d.data() else {
            return; // DMA-BUF without mapping: we never offer modifiers, so unexpected.
        };
        if size == 0 || offset + size > bytes.len() {
            return;
        }
        let stride = if stride > 0 {
            stride as usize
        } else {
            width as usize * 4
        };
        let frame = Frame {
            width,
            height,
            stride,
            format,
            data: bytes[offset..offset + size].to_vec(),
        };
        let seq = self.shared.seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.shared
            .frames
            .lock()
            .unwrap()
            .insert(self.node, (seq, frame));
        self.seen_want = self.shared.wanted.load(Ordering::SeqCst);
        self.last_copy = Some(Instant::now());
    }
}

fn run(
    remote: Remote,
    nodes: Vec<u32>,
    shared: Arc<Shared>,
    cmd: pw::channel::Receiver<Cmd>,
) -> std::result::Result<(), pw::Error> {
    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = match remote {
        Remote::Fd(fd) => context.connect_fd_rc(fd, None)?,
        Remote::Default => context.connect_rc(None)?,
    };
    let param = format_param();
    let mut keep = Vec::new();
    for node in nodes {
        let props = pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        };
        let stream = pw::stream::StreamRc::new(core.clone(), "cclinux-screen", props)?;
        let state = StreamState {
            node,
            info: None,
            seen_want: 0,
            last_copy: None,
            shared: shared.clone(),
        };
        let listener = stream
            .add_local_listener_with_user_data(state)
            .param_changed(|_, state, id, param| {
                if id == spa::param::ParamType::Format.as_raw()
                    && let Some(param) = param
                {
                    state.on_format(param);
                }
            })
            .state_changed(|_, state, old, new| {
                tracing::debug!("screen cast node {}: {old:?} -> {new:?}", state.node);
                if stream_ended(&old, &new) {
                    tracing::info!("screen cast node {}: stream ended ({new:?})", state.node);
                    state.shared.ended.store(true, Ordering::SeqCst);
                }
            })
            .process(|stream, state| state.on_frame(stream))
            .register()?;
        let Some(pod) = Pod::from_bytes(&param) else {
            return Err(pw::Error::CreationFailed);
        };
        let mut params = [pod];
        stream.connect(
            spa::utils::Direction::Input,
            Some(node),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )?;
        keep.push((stream, listener));
    }
    let ml = mainloop.clone();
    let _cmd = cmd.attach(mainloop.loop_(), move |c| match c {
        Cmd::Quit => ml.quit(),
    });
    mainloop.run();
    drop(keep);
    Ok(())
}

impl ScreenCapture {
    /// Start reading `nodes` from the PipeWire remote `fd` (from OpenPipeWireRemote).
    pub fn start(fd: OwnedFd, nodes: Vec<u32>) -> Result<Self> {
        Self::spawn(Remote::Fd(fd), nodes)
    }

    /// Start reading `nodes` from the user's own PipeWire daemon.
    pub fn start_default(nodes: Vec<u32>) -> Result<Self> {
        Self::spawn(Remote::Default, nodes)
    }

    fn spawn(remote: Remote, nodes: Vec<u32>) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let (quit_tx, quit_rx) = pw::channel::channel::<Cmd>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<std::result::Result<(), String>>();
        let (s, n) = (shared.clone(), nodes.clone());
        let thread = std::thread::Builder::new()
            .name("cclinux-screencast".into())
            .spawn(move || {
                pw::init();
                // `run` only returns early on a setup error; report it either way.
                let ready = ready_tx.clone();
                let result = run(remote, n, s, quit_rx);
                let _ = ready.send(result.map_err(|e| e.to_string()));
            })
            .map_err(|e| err("screen cast thread", e))?;
        // Setup errors arrive at once; success means the loop is running (no message).
        match ready_rx.recv_timeout(Duration::from_millis(300)) {
            Ok(Err(e)) => return Err(err("screen cast", e)),
            Ok(Ok(())) => return Err(err("screen cast", "stream loop ended")),
            Err(_) => {}
        }
        Ok(Self {
            shared,
            cmd: Some(quit_tx),
            thread: Some(thread),
            nodes,
        })
    }

    /// Marks this capture ended when called (the portal session was closed);
    /// it can outlive the capture.
    pub fn ender(&self) -> impl Fn() + Send + Sync + 'static {
        let shared = self.shared.clone();
        move || shared.ended.store(true, Ordering::SeqCst)
    }

    /// Whether GNOME ended the stream or session; such a capture is replaced.
    pub fn is_ended(&self) -> bool {
        self.shared.ended.load(Ordering::SeqCst)
    }

    /// Fresh frames for every node, in the order given at start. Waits briefly for
    /// new frames; GNOME only sends one when the screen changes, so a still screen
    /// returns the last frame.
    pub async fn grab(&self) -> Result<Vec<Frame>> {
        let before = self.shared.seq.load(Ordering::SeqCst);
        self.shared.wanted.fetch_add(1, Ordering::SeqCst);
        let fresh_by = Instant::now() + Duration::from_millis(200);
        // GNOME sends a monitor's frame only when something on it is redrawn, so a
        // monitor that has been still since the stream started has none yet. Don't
        // hold the request up for it: the caller asks the shell to repaint, or falls
        // back to the portal.
        let give_up = Instant::now() + Duration::from_millis(1200);
        loop {
            {
                let frames = self.shared.frames.lock().unwrap();
                match pick(
                    &frames,
                    &self.nodes,
                    before,
                    Instant::now() >= fresh_by,
                    self.is_ended(),
                ) {
                    Pick::Ready(f) => return Ok(f),
                    Pick::Ended => return Err(ended_error()),
                    Pick::Wait => {}
                }
            }
            if Instant::now() >= give_up {
                return Err(err("screen cast", "no frames received"));
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        if let Some(q) = self.cmd.take() {
            let _ = q.send(Cmd::Quit);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
