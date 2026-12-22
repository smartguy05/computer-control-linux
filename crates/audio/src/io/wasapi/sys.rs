//! The only `unsafe` in cc-audio: thin, safe wrappers over the COM calls the WASAPI
//! microphone needs (spike C4, `spikes/audio/src/wasapi.rs`). Everything here runs
//! on the microphone's own thread; none of these types are `Send`.
//!
//! Each wrapper keeps the COM rules in one place: interfaces are released by their
//! `Drop`, strings from `GetId` are freed with `CoTaskMemFree`, the event handle is
//! closed by [`Capture`]'s `Drop`, and a capture buffer is always released before
//! the next one is asked for.
#![allow(unsafe_code)]
#![warn(clippy::undocumented_unsafe_blocks)]

use super::duck::Ducking;
use super::echo::EchoCancel;
use super::format::{BUFFER_HNS, STREAM_FLAGS, WaveFormat};
use super::pump::Packets;
use cc_core::{CoreError, Result};
use std::marker::PhantomData;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, PROPERTYKEY, RPC_E_CHANGED_MODE, WAIT_OBJECT_0,
};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMOPTIONS_NONE, AudioCategory_Communications,
    AudioClientProperties, DEVICE_STATE_ACTIVE, ERole, IAcousticEchoCancellationControl,
    IAudioCaptureClient, IAudioClient2, IAudioSessionControl, IAudioSessionControl2, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eCapture, eCommunications, eConsole,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{GUID, HSTRING, PCWSTR};

/// `PKEY_Device_FriendlyName` (functiondiscoverykeys_devpkey.h), defined here so the
/// `windows` crate's FunctionDiscovery feature is not needed for one constant.
const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

/// A COM call's failure as a `CoreError`, with its HRESULT.
fn audio_err(what: &str, e: &windows::core::Error) -> CoreError {
    CoreError::Audio(format!(
        "{what} failed: 0x{:08X} {}",
        e.code().0 as u32,
        e.message().trim()
    ))
}

/// COM initialised (multithreaded) on this thread for as long as it lives. Not
/// `Send` or `Sync`, so its `Drop` runs on the thread whose apartment it opened.
pub(crate) struct Com {
    owned: bool,
    _this_thread: PhantomData<*const ()>,
}

impl Com {
    fn new(owned: bool) -> Self {
        Self {
            owned,
            _this_thread: PhantomData,
        }
    }

    pub(crate) fn init() -> Result<Self> {
        // SAFETY: called with no reserved pointer; balanced by `CoUninitialize` in
        // `Drop` only when this call succeeded (S_OK or S_FALSE), as COM requires.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self::new(true))
        } else if hr == RPC_E_CHANGED_MODE {
            // The thread is already in an apartment: usable, but not ours to close.
            Ok(Self::new(false))
        } else {
            Err(audio_err("CoInitializeEx", &hr.into()))
        }
    }
}

/// Compile-time proof that [`Com`] is not `Send`: if it were, both impls below
/// would apply and the call would be ambiguous, so the crate would not build.
const _: fn() = || {
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T: ?Sized> AmbiguousIfSend<()> for T {}
    impl<T: ?Sized + Send> AmbiguousIfSend<u8> for T {}
    <Com as AmbiguousIfSend<_>>::check();
};

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: matches the successful `CoInitializeEx` in `init` on this thread
            // (the `PhantomData<*const ()>` makes the type `!Send`, checked at compile
            // time above, so it is dropped where it was made).
            unsafe { CoUninitialize() };
        }
    }
}

/// An audio endpoint and its friendly name ("Microphone (USB Audio)").
pub(crate) struct Endpoint {
    pub(crate) name: String,
    device: IMMDevice,
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    // SAFETY: a plain in-process activation of the system device enumerator; COM is
    // initialised on this thread by the caller's `Com`.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .map_err(|e| audio_err("creating the audio device enumerator", &e))
}

fn friendly_name(device: &IMMDevice) -> String {
    // SAFETY: `device` is a live endpoint; the property store and the PROPVARIANT
    // are owned values that release themselves when dropped.
    let name = unsafe {
        device
            .OpenPropertyStore(STGM_READ)
            .and_then(|store| store.GetValue(&FRIENDLY_NAME))
    };
    name.map(|v| v.to_string())
        .unwrap_or_else(|_| "(unnamed)".into())
}

fn id(device: &IMMDevice) -> Result<String> {
    // SAFETY: `GetId` returns a string allocated with CoTaskMemAlloc. It is read
    // once while valid, then freed exactly once with `CoTaskMemFree`.
    unsafe {
        let p = device
            .GetId()
            .map_err(|e| audio_err("IMMDevice::GetId", &e))?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        s.map_err(|e| CoreError::Audio(format!("endpoint id is not UTF-16: {e}")))
    }
}

fn default_endpoint(flow_capture: bool, role: ERole) -> Result<IMMDevice> {
    let flow = if flow_capture { eCapture } else { eRender };
    // SAFETY: plain call on a live enumerator; the result is an owned interface.
    unsafe { enumerator()?.GetDefaultAudioEndpoint(flow, role) }
        .map_err(|e| audio_err("GetDefaultAudioEndpoint", &e))
}

/// Every active capture endpoint, in the system's order.
pub(crate) fn capture_endpoints() -> Result<Vec<Endpoint>> {
    let list = enumerator()?;
    // SAFETY: plain calls on live interfaces; `Item` is only asked for indexes below
    // `GetCount`, and each result is an owned interface.
    unsafe {
        let all = list
            .EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)
            .map_err(|e| audio_err("EnumAudioEndpoints", &e))?;
        let n = all.GetCount().map_err(|e| audio_err("GetCount", &e))?;
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            let device = all.Item(i).map_err(|e| audio_err("Item", &e))?;
            out.push(Endpoint {
                name: friendly_name(&device),
                device,
            });
        }
        Ok(out)
    }
}

/// The default capture endpoint for calls (communications role), or for everything
/// else (console role) if there is no communications default.
pub(crate) fn default_capture() -> Result<Endpoint> {
    let device = default_endpoint(true, eCommunications)
        .or_else(|_| default_endpoint(true, eConsole))
        .map_err(|_| CoreError::Audio("no microphone found".into()))?;
    Ok(Endpoint {
        name: friendly_name(&device),
        device,
    })
}

/// The id of the default speaker (console role): the one `Speaker` plays on when
/// `voice.output_device` is empty, and the echo canceller's reference.
pub(crate) fn default_render_id() -> Result<String> {
    id(&default_endpoint(false, eConsole)?)
}

/// A started-or-not shared-mode capture stream in the Communications category.
pub(crate) struct Capture {
    client: IAudioClient2,
    capture: IAudioCaptureClient,
    event: HANDLE,
    /// Bytes per frame of the format the stream was opened in.
    block_align: usize,
}

impl Capture {
    /// Open `endpoint` for event-driven capture in `format`, converted by the engine.
    pub(crate) fn open(endpoint: &Endpoint, format: &WaveFormat) -> Result<Self> {
        let wave = WAVEFORMATEX {
            wFormatTag: format.tag,
            nChannels: format.channels,
            nSamplesPerSec: format.samples_per_sec,
            nAvgBytesPerSec: format.avg_bytes_per_sec,
            nBlockAlign: format.block_align,
            wBitsPerSample: format.bits_per_sample,
            cbSize: 0,
        };
        let props = AudioClientProperties {
            cbSize: std::mem::size_of::<AudioClientProperties>() as u32,
            bIsOffload: false.into(),
            eCategory: AudioCategory_Communications,
            Options: AUDCLNT_STREAMOPTIONS_NONE,
        };
        // SAFETY: `props` and `wave` are fully initialised locals that outlive the
        // calls reading them; the interfaces come from a live endpoint.
        let client: IAudioClient2 = unsafe {
            let client: IAudioClient2 = endpoint
                .device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| audio_err("activating the microphone", &e))?;
            client
                .SetClientProperties(&props)
                .map_err(|e| audio_err("setting the Communications category", &e))?;
            client
                .Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    STREAM_FLAGS,
                    BUFFER_HNS,
                    0,
                    &wave,
                    None,
                )
                .map_err(|e| audio_err("opening the microphone stream", &e))?;
            client
        };
        // SAFETY: the client is initialised, so `GetService` may be asked for its
        // capture client; the event is a new unnamed auto-reset event closed in `Drop`.
        unsafe {
            let capture: IAudioCaptureClient = client
                .GetService()
                .map_err(|e| audio_err("IAudioClient::GetService(capture)", &e))?;
            let event = CreateEventW(None, false, false, PCWSTR::null())
                .map_err(|e| audio_err("CreateEventW", &e))?;
            let this = Self {
                client,
                capture,
                event,
                block_align: usize::from(format.block_align),
            };
            this.client
                .SetEventHandle(this.event)
                .map_err(|e| audio_err("SetEventHandle", &e))?;
            Ok(this)
        }
    }

    /// Ask for the OS echo canceller and point it at `render_id` (the default
    /// speaker; `None` lets the system choose). Never fails: see [`EchoCancel`].
    pub(crate) fn echo_cancel(&self, render_id: Option<&str>) -> EchoCancel {
        // SAFETY: plain `GetService` on an initialised client; the result is owned.
        let control: windows::core::Result<IAcousticEchoCancellationControl> =
            unsafe { self.client.GetService() };
        let service = control.as_ref().map(|_| ()).map_err(|e| e.code().0);
        EchoCancel::probe(service, || {
            let Ok(control) = &control else {
                return Ok(());
            };
            let id = render_id.map(HSTRING::from);
            let ptr = id.as_ref().map_or(PCWSTR::null(), |h| PCWSTR(h.as_ptr()));
            // SAFETY: `ptr` is null or points into `id`, a NUL-terminated HSTRING
            // that lives until after the call returns.
            unsafe { control.SetEchoCancellationRenderEndpoint(ptr) }.map_err(|e| e.code().0)
        })
    }

    /// Opt this Communications stream's session out of Windows' default
    /// ducking (`SetDuckingPreference(TRUE)`), before [`start`](Self::start):
    /// the preference takes effect when the stream starts. Never fails: see
    /// [`Ducking`]. Unverified on real hardware.
    pub(crate) fn keep_other_sounds(&self) -> Ducking {
        Ducking::decide(true, || {
            // SAFETY: plain `GetService` on an initialised client; the result is
            // owned and released by its `Drop`.
            let control: IAudioSessionControl =
                unsafe { self.client.GetService() }.map_err(|e| e.code().0)?;
            let control: IAudioSessionControl2 = windows::core::Interface::cast(&control)
                .map_err(|e: windows::core::Error| e.code().0)?;
            // SAFETY: plain call on a live session control.
            unsafe { control.SetDuckingPreference(true) }.map_err(|e| e.code().0)
        })
    }

    pub(crate) fn start(&self) -> Result<()> {
        // SAFETY: plain call on an initialised client.
        unsafe { self.client.Start() }.map_err(|e| audio_err("starting the microphone", &e))
    }
}

impl Packets for Capture {
    /// Wait up to `ms` for the engine to signal that packets are ready.
    fn wait(&self, ms: u32) -> bool {
        // SAFETY: `event` is a valid handle owned by `self` until `Drop`.
        unsafe { WaitForSingleObject(self.event, ms) == WAIT_OBJECT_0 }
    }

    /// Hand every waiting packet to `f` as (bytes, frames, flags), then release it.
    /// Fails (AUDCLNT_E_DEVICE_INVALIDATED) once the endpoint is gone.
    fn drain(&self, mut f: impl FnMut(&[u8], usize, u32)) -> Result<()> {
        loop {
            // SAFETY: plain call on a live capture client.
            let next = unsafe { self.capture.GetNextPacketSize() }
                .map_err(|e| audio_err("GetNextPacketSize", &e))?;
            if next == 0 {
                return Ok(());
            }
            let mut data = std::ptr::null_mut();
            let (mut frames, mut flags) = (0u32, 0u32);
            // SAFETY: the out-pointers are valid locals. On success `data` points to
            // `frames * block_align` bytes owned by the engine until `ReleaseBuffer`,
            // which is called below before the next `GetBuffer`. The slice is not
            // kept past that call; a null `data` (silent packets may have none)
            // gives an empty slice.
            unsafe {
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .map_err(|e| audio_err("GetBuffer", &e))?;
                let len = frames as usize * self.block_align;
                let bytes: &[u8] = if data.is_null() {
                    &[]
                } else {
                    std::slice::from_raw_parts(data, len)
                };
                f(bytes, frames as usize, flags);
                self.capture
                    .ReleaseBuffer(frames)
                    .map_err(|e| audio_err("ReleaseBuffer", &e))?;
            }
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // SAFETY: stopping a stream that may not be running is harmless; the event
        // was made by `open`, is owned only by `self` and is closed exactly once.
        unsafe {
            let _ = self.client.Stop();
            let _ = CloseHandle(self.event);
        }
    }
}
