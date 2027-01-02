//! `IMFMediaEngine`: it reads, decodes on the GPU and plays the sound. Each video has its own thread, which makes
//! and uses all its objects, and copies each new frame to a texture that the window's Direct3D 12 device opens.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use veka_render_wgpu::gpu_views::{GpuBackend, GpuFrame, GpuRedraw};
use veka_render_wgpu::{HostFormat, HostTextureUse};
use veka_ui::{VideoEvent, VideoEvents};
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, HMODULE, LUID, RECT, S_OK};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_FLAG, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_QUERY_DESC, D3D11_QUERY_EVENT,
    D3D11_RESOURCE_MISC_SHARED, D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Query, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_SHARED_RESOURCE_READ, IDXGIAdapter, IDXGIFactory4, IDXGIResource1,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{BSTR, Interface, PCWSTR, Result, implement};

use super::{LINGER, LOOK, TELL};

/// Filled in turn: the one on screen is never written.
const TEXTURES: usize = 3;
/// A seek that says nothing for so long is over.
const LOST: Duration = Duration::from_secs(10);

/// The GPU of the windows, known once one drew a video: the textures are shared with it.
static ADAPTER: AtomicU64 = AtomicU64::new(0);

/// A shared texture, by its handle.
struct Shared(HANDLE);

// SAFETY: a handle of the process, used by any of its threads.
unsafe impl Send for Shared {}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: made by `CreateSharedHandle`, closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The textures the thread fills.
struct Ring {
    /// Tells these textures from those before, of another size.
    id: u64,
    size: (u32, u32),
    shared: Vec<Shared>,
    /// The one that holds the last frame.
    last: usize,
}

fn locked(ring: &Mutex<Option<Ring>>) -> MutexGuard<'_, Option<Ring>> {
    ring.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The same textures, opened on the device of a window.
struct Opened {
    device: wgpu::Device,
    id: u64,
    textures: Vec<wgpu::Texture>,
}

#[derive(Clone, Default)]
pub(super) struct Frames {
    ring: Arc<Mutex<Option<Ring>>>,
    opened: Rc<RefCell<Option<Opened>>>,
}

impl Frames {
    pub fn last(&self, view: &GpuFrame) -> std::result::Result<Option<super::Ready>, String> {
        if view.native.backend != GpuBackend::D3d12 {
            return Err("Videos need Direct3D 12 on this computer.".into());
        }
        ADAPTER.store(view.native.adapter_id, Ordering::Release);
        let ring = locked(&self.ring);
        let Some(ring) = &*ring else {
            return Ok(None);
        };
        let mut opened = self.opened.borrow_mut();
        if opened
            .as_ref()
            .is_none_or(|o| o.id != ring.id || o.device != view.gpu.device)
        {
            let textures = ring.shared.iter().map(|h| {
                // SAFETY: a texture of this size and format, shared by the thread of the video.
                unsafe {
                    view.gpu.texture_from_native(
                        h.0.0 as usize as u64,
                        ring.size.0,
                        ring.size.1,
                        HostFormat::Bgra8Unorm,
                        HostTextureUse::Sampled,
                    )
                }
            });
            let textures = textures.collect::<std::result::Result<Vec<_>, _>>();
            *opened = Some(Opened {
                device: view.gpu.device.clone(),
                id: ring.id,
                textures: textures.map_err(|e| format!("The window cannot show the video ({e})."))?,
            });
        }
        // The engine turns the frames itself.
        Ok(opened.as_ref().map(|o| (o.textures[ring.last].clone(), 0)))
    }
}

enum Message {
    Play,
    Pause,
    Seek(f64, u64),
    Rate(f64),
    Volume(f64),
    Event(MF_MEDIA_ENGINE_EVENT),
    Close,
}

pub(super) struct Player(Sender<Message>);

impl Player {
    pub fn open(
        url: &str,
        local: Option<PathBuf>,
        frames: Frames,
        redraw: GpuRedraw,
        events: VideoEvents,
    ) -> Self {
        let (send, receive) = channel();
        // The engine takes a path as it is.
        let source = local.map_or_else(|| url.to_owned(), |p| p.to_string_lossy().into_owned());
        let (own, ring, failed) = (send.clone(), frames.ring, events.clone());
        let started = std::thread::Builder::new()
            .name("veka-video".into())
            .spawn(move || {
                // SAFETY: this thread makes all the objects it uses, and lets them go before the end of COM.
                unsafe {
                    let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                    if let Err(e) = run(&source, own, &receive, &ring, redraw, &events) {
                        events.send(VideoEvent::Failed(format!(
                            "Windows could not open the video ({}).",
                            e.message()
                        )));
                    }
                    if com {
                        CoUninitialize();
                    }
                }
            });
        if started.is_err() {
            failed.send(VideoEvent::Failed("The system is out of resources.".into()));
        }
        Self(send)
    }

    fn tell(&self, m: Message) {
        // The thread ends by itself when the video cannot be opened.
        let _ = self.0.send(m);
    }

    pub fn play(&self) {
        self.tell(Message::Play);
    }

    pub fn pause(&self) {
        self.tell(Message::Pause);
    }

    pub fn seek(&self, seconds: f64, id: u64) {
        self.tell(Message::Seek(seconds, id));
    }

    pub fn set_rate(&self, rate: f64) {
        self.tell(Message::Rate(rate));
    }

    pub fn set_volume(&self, volume: f64) {
        self.tell(Message::Volume(volume));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.tell(Message::Close);
    }
}

/// What the engine tells, from its own threads.
#[implement(IMFMediaEngineNotify)]
struct Notify(Sender<Message>);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
        let _ = self.0.send(Message::Event(MF_MEDIA_ENGINE_EVENT(event as i32)));
        Ok(())
    }
}

struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    done: ID3D11Query,
}

impl Gpu {
    /// On the GPU of the windows, where its textures can be shown.
    unsafe fn new() -> Result<Self> {
        // The first window that shows a video tells its GPU, as it draws.
        let start = Instant::now();
        let id = loop {
            let id = ADAPTER.load(Ordering::Acquire);
            if id != 0 || start.elapsed() > LINGER {
                break id;
            }
            std::thread::sleep(LOOK);
        };
        let luid = LUID {
            LowPart: id as u32,
            HighPart: (id >> 32) as i32,
        };
        // SAFETY: calls with pointers to local variables.
        unsafe {
            let adapter: Option<IDXGIAdapter> = CreateDXGIFactory1::<IDXGIFactory4>()
                .and_then(|f| f.EnumAdapterByLuid(luid))
                .ok()
                .filter(|_| id != 0);
            let bgra = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
            let tries: &[(D3D_DRIVER_TYPE, D3D11_CREATE_DEVICE_FLAG)] = if adapter.is_some() {
                &[
                    (D3D_DRIVER_TYPE_UNKNOWN, bgra | D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
                    // A GPU that decodes nothing.
                    (D3D_DRIVER_TYPE_UNKNOWN, bgra),
                ]
            } else {
                &[
                    (D3D_DRIVER_TYPE_HARDWARE, bgra | D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
                    (D3D_DRIVER_TYPE_WARP, bgra),
                ]
            };
            let (mut device, mut context) = (None, None);
            let mut made = Err(E_FAIL.into());
            for &(kind, flags) in tries {
                made = D3D11CreateDevice(
                    adapter.as_ref(),
                    kind,
                    HMODULE::default(),
                    flags,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                );
                if made.is_ok() {
                    break;
                }
            }
            made?;
            let (device, context): (ID3D11Device, ID3D11DeviceContext) =
                (device.ok_or(E_FAIL)?, context.ok_or(E_FAIL)?);
            // The engine uses it from its own threads.
            let _ = device.cast::<ID3D10Multithread>()?.SetMultithreadProtected(true);
            let query = D3D11_QUERY_DESC {
                Query: D3D11_QUERY_EVENT,
                MiscFlags: 0,
            };
            let mut done = None;
            device.CreateQuery(&query, Some(&mut done))?;
            Ok(Self {
                device,
                context,
                done: done.ok_or(E_FAIL)?,
            })
        }
    }

    unsafe fn ring(&self, size: (u32, u32)) -> Result<(Ring, Vec<ID3D11Texture2D>)> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0) as u32,
        };
        let (mut shared, mut textures) = (Vec::new(), Vec::new());
        for _ in 0..TEXTURES {
            let mut t = None;
            // SAFETY: pointers to local variables.
            unsafe {
                self.device.CreateTexture2D(&desc, None, Some(&mut t))?;
                let t: ID3D11Texture2D = t.ok_or(E_FAIL)?;
                let handle = t.cast::<IDXGIResource1>()?.CreateSharedHandle(
                    None,
                    DXGI_SHARED_RESOURCE_READ.0,
                    PCWSTR::null(),
                )?;
                shared.push(Shared(handle));
                textures.push(t);
            }
        }
        let ring = Ring {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            size,
            shared,
            last: 0,
        };
        Ok((ring, textures))
    }

    /// Waits until the GPU did what it was told.
    unsafe fn finish(&self) {
        // SAFETY: the objects of this thread.
        unsafe {
            self.context.End(&self.done);
            self.context.Flush();
            // `S_FALSE` (not done yet) leaves the value at 0. A lost device answers an error.
            let mut done = 0i32;
            while self
                .context
                .GetData(&self.done, Some((&raw mut done).cast()), 4, 0)
                .is_ok()
                && done == 0
            {
                std::thread::sleep(Duration::from_micros(500));
            }
        }
    }
}

/// What holds the engine: it is shut down whatever happens.
struct Engine(IMFMediaEngine);

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: an engine of this thread, which is not used after.
        let _ = unsafe { self.0.Shutdown() };
    }
}

impl Engine {
    unsafe fn new(gpu: &Gpu, notify: Sender<Message>) -> Result<(Self, IMFDXGIDeviceManager)> {
        // SAFETY: calls with pointers to local variables.
        unsafe {
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager: IMFDXGIDeviceManager = manager.ok_or(E_FAIL)?;
            manager.ResetDevice(&gpu.device, token)?;
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 3)?;
            let attributes: IMFAttributes = attributes.ok_or(E_FAIL)?;
            let notify: IMFMediaEngineNotify = Notify(notify).into();
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attributes.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attributes.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok((Self(factory.CreateInstance(0, &attributes)?), manager))
        }
    }

    /// Whether there is a frame that was not taken yet.
    unsafe fn has_new_frame(&self) -> bool {
        let mut time = 0i64;
        // SAFETY: a method of the engine, called without the wrapper, which does not tell `S_FALSE` (no new
        // frame) from `S_OK`.
        unsafe { (Interface::vtable(&self.0).OnVideoStreamTick)(self.0.as_raw(), &mut time) == S_OK }
    }

    /// The size of the picture as it is shown, and its length.
    unsafe fn ready(&self) -> VideoEvent {
        let (mut w, mut h, mut ax, mut ay) = (0, 0, 0, 0);
        // SAFETY: pointers to local variables. A file that has only sound has no size.
        let duration = unsafe {
            let _ = self.0.GetNativeVideoSize(Some(&mut w), Some(&mut h));
            let _ = self.0.GetVideoAspectRatio(Some(&mut ax), Some(&mut ay));
            self.0.GetDuration()
        };
        if ax > 0 && ay > 0 {
            // Pixels that are not square.
            w = (f64::from(h) * f64::from(ax) / f64::from(ay)).round() as u32;
        }
        VideoEvent::Ready {
            width: w,
            height: h,
            duration: Some(duration).filter(|d| d.is_finite()),
        }
    }

    unsafe fn why_it_failed(&self) -> String {
        // SAFETY: methods of the engine.
        let error = unsafe { self.0.GetError() };
        // SAFETY: as above.
        let (code, more) = error.map_or((0, E_FAIL), |e| unsafe {
            (
                i32::from(e.GetErrorCode()),
                e.GetExtendedErrorCode().err().map_or(E_FAIL, |e| e.code()),
            )
        });
        let why = match MF_MEDIA_ENGINE_ERR(code) {
            MF_MEDIA_ENGINE_ERR_NETWORK => "The video could not be loaded from the network.",
            MF_MEDIA_ENGINE_ERR_ENCRYPTED => "The video is protected.",
            _ => {
                "Windows cannot play this format. HEVC and AV1 videos may need an extension from the Microsoft \
                 Store."
            }
        };
        format!("{why} (0x{:08X})", more.0)
    }
}

/// Where the video goes, one seek at a time: only the last one asked counts.
#[derive(Default)]
struct Seeks {
    next: Option<(f64, u64)>,
    under_way: Option<(u64, Instant)>,
}

unsafe fn run(
    source: &str,
    own: Sender<Message>,
    messages: &Receiver<Message>,
    ring: &Mutex<Option<Ring>>,
    redraw: GpuRedraw,
    events: &VideoEvents,
) -> Result<()> {
    // SAFETY: the objects are made here and used only by this thread; the textures are of the size asked.
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let gpu = Gpu::new()?;
        let (engine, _manager) = Engine::new(&gpu, own)?;
        engine.0.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC)?;
        engine.0.SetSource(&BSTR::from(source))?;
        let mut textures: Vec<ID3D11Texture2D> = Vec::new();
        let (mut ready, mut playing, mut waiting) = (false, false, false);
        let mut seeks = Seeks::default();
        let mut until = Instant::now();
        let mut told = Instant::now();
        loop {
            let busy = playing || seeks.under_way.is_some() || Instant::now() < until;
            let message = if busy {
                match messages.recv_timeout(LOOK) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            } else {
                // Nothing moves: no need to look.
                match messages.recv() {
                    Ok(m) => Some(m),
                    Err(_) => return Ok(()),
                }
            };
            if message.is_some() {
                until = Instant::now() + LINGER;
            }
            match message {
                Some(Message::Close) => return Ok(()),
                Some(Message::Play) => {
                    playing = true;
                    engine.0.Play()?;
                }
                Some(Message::Pause) => {
                    playing = false;
                    engine.0.Pause()?;
                }
                Some(Message::Seek(t, id)) => seeks.next = Some((t, id)),
                Some(Message::Rate(r)) => {
                    // The default one comes back each time the engine loads.
                    let _ = engine.0.SetDefaultPlaybackRate(r);
                    let _ = engine.0.SetPlaybackRate(r);
                }
                Some(Message::Volume(v)) => {
                    let _ = engine.0.SetVolume(v.clamp(0.0, 1.0));
                }
                Some(Message::Event(e)) => match e {
                    MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                        ready = true;
                        events.send(engine.ready());
                    }
                    MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE | MF_MEDIA_ENGINE_EVENT_FORMATCHANGE if ready => {
                        events.send(engine.ready());
                    }
                    MF_MEDIA_ENGINE_EVENT_SEEKED => {
                        if let Some((id, _)) = seeks.under_way.take() {
                            events.send(VideoEvent::Seeked(id));
                        }
                    }
                    MF_MEDIA_ENGINE_EVENT_ENDED => {
                        playing = false;
                        events.send(VideoEvent::Ended);
                    }
                    MF_MEDIA_ENGINE_EVENT_WAITING | MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED if !waiting => {
                        waiting = true;
                        events.send(VideoEvent::Waiting(true));
                    }
                    MF_MEDIA_ENGINE_EVENT_PLAYING
                    | MF_MEDIA_ENGINE_EVENT_CANPLAY
                    | MF_MEDIA_ENGINE_EVENT_BUFFERINGENDED
                        if waiting =>
                    {
                        waiting = false;
                        events.send(VideoEvent::Waiting(false));
                    }
                    MF_MEDIA_ENGINE_EVENT_ERROR => {
                        events.send(VideoEvent::Failed(engine.why_it_failed()));
                        return Ok(());
                    }
                    _ => {}
                },
                None => {}
            }
            if let Some((id, since)) = seeks.under_way
                && since.elapsed() > LOST
            {
                seeks.under_way = None;
                events.send(VideoEvent::Seeked(id));
            }
            if ready
                && seeks.under_way.is_none()
                && let Some((t, id)) = seeks.next.take()
            {
                if engine.0.SetCurrentTime(t).is_ok() {
                    seeks.under_way = Some((id, Instant::now()));
                } else {
                    events.send(VideoEvent::Seeked(id));
                }
            }
            if ready && engine.has_new_frame() {
                let (mut w, mut h) = (0, 0);
                engine.0.GetNativeVideoSize(Some(&mut w), Some(&mut h))?;
                if w > 0 && h > 0 {
                    let (same, last) = locked(ring)
                        .as_ref()
                        .map_or((false, 0), |r| (r.size == (w, h), r.last));
                    let mut new = None;
                    if !same {
                        let (r, t) = gpu.ring((w, h))?;
                        new = Some(r);
                        textures = t;
                    }
                    let next = (last + 1) % TEXTURES;
                    let all = RECT {
                        left: 0,
                        top: 0,
                        right: w as i32,
                        bottom: h as i32,
                    };
                    let black = MFARGB {
                        rgbAlpha: 255,
                        ..Default::default()
                    };
                    if engine
                        .0
                        .TransferVideoFrame(&textures[next], None, &all, Some(&black))
                        .is_ok()
                    {
                        gpu.finish();
                        let mut ring = locked(ring);
                        if new.is_some() {
                            *ring = new;
                        }
                        if let Some(r) = &mut *ring {
                            r.last = next;
                        }
                        drop(ring);
                        redraw.request();
                    }
                }
            }
            if playing && seeks.under_way.is_none() && seeks.next.is_none() && told.elapsed() >= TELL {
                told = Instant::now();
                events.send(VideoEvent::Time(engine.0.GetCurrentTime()));
            }
        }
    }
}
