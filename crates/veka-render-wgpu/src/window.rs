//! Rendu dans une fenêtre : surface wgpu créée depuis les handles de la plateforme.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use veka_graphics::DrawList;
use veka_render::{FrameInfo, RenderError, Renderer};

use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Gpu, Painter, Pipelines};
use veka_foundation::startup::mark;

/// Pour passer une fenêtre de taille inconnue (`&dyn PlatformWindow`) à wgpu, qui veut un type sized.
struct ByRef<'a, W: ?Sized>(&'a W);

impl<W: HasWindowHandle + ?Sized> HasWindowHandle for ByRef<'_, W> {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        self.0.window_handle()
    }
}

impl<W: HasDisplayHandle + ?Sized> HasDisplayHandle for ByRef<'_, W> {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        self.0.display_handle()
    }
}

/// Where a renderer presents.
#[derive(Clone, Copy)]
enum Target<'a> {
    Window(&'a dyn Handles),
    /// An `IDCompositionVisual` of the app.
    #[cfg(windows)]
    Visual(*mut std::ffi::c_void),
}

trait Handles: HasWindowHandle + HasDisplayHandle {}
impl<T: HasWindowHandle + HasDisplayHandle> Handles for T {}

/// Options de la surface d'une fenêtre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurfaceOptions {
    /// La fenêtre laisse voir ce qui est derrière là où rien n'est dessiné (alpha prémultiplié).
    /// Sur Windows, la présentation passe par DirectComposition.
    pub transparent: bool,
}

/// Renderer d'une fenêtre.
pub struct WindowRenderer {
    gpu: Gpu,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    frame: FrameInfo,
    /// The frame clock (seconds) given to GPU views ([`WindowRenderer::set_time`]).
    time: f64,
    /// Tells this window's painter apart for the GPU views.
    id: usize,
    /// The live images it shows.
    live: crate::live::Shown,
}

impl std::fmt::Debug for WindowRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowRenderer")
            .field("gpu", &self.gpu)
            .field("frame", &self.frame)
            .finish()
    }
}

impl Drop for WindowRenderer {
    fn drop(&mut self) {
        crate::gpu_views::window_closed(self.id);
    }
}

impl WindowRenderer {
    /// Crée le renderer d'une fenêtre (bloque le temps d'ouvrir le GPU).
    ///
    /// # Safety
    ///
    /// La fenêtre désignée par `window` doit rester valide tant que ce renderer existe.
    pub unsafe fn new<W: HasWindowHandle + HasDisplayHandle + ?Sized>(
        window: &W,
        frame: FrameInfo,
    ) -> Result<Self, RenderError> {
        // SAFETY : garanti par l'appelant (la fenêtre vit plus longtemps que le renderer).
        unsafe { Self::with_options(window, frame, SurfaceOptions::default()) }
    }

    /// Comme [`new`](Self::new), avec des options.
    ///
    /// # Safety
    ///
    /// Comme [`new`](Self::new).
    pub unsafe fn with_options<W: HasWindowHandle + HasDisplayHandle + ?Sized>(
        window: &W,
        frame: FrameInfo,
        options: SurfaceOptions,
    ) -> Result<Self, RenderError> {
        // The windows of the process share one GPU (one per presentation kind) and its compiled
        // pipelines: the second window opens without enumerating adapters nor compiling shaders. The
        // lock is held while the first one opens it, so a window opened meanwhile waits and reuses it.
        #[cfg(not(target_arch = "wasm32"))]
        let mut slot = shared_slot(options).lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(not(target_arch = "wasm32"))]
        let shared = Some(&mut *slot);
        // On the web, the GPU objects are not `Send`: each window opens its own.
        #[cfg(target_arch = "wasm32")]
        let shared = None;
        // SAFETY : garanti par l'appelant.
        unsafe { pollster::block_on(Self::open(Target::Window(&ByRef(window)), frame, options, shared)) }
    }

    /// A renderer that presents in `visual`, an `IDCompositionVisual` the app composes with others: what it
    /// does not draw is see-through. The app commits its composition after this, and after each
    /// [`resize`](Renderer::resize). Direct3D 12 only: an error with another backend.
    ///
    /// # Safety
    ///
    /// `visual` is a valid `IDCompositionVisual`.
    #[cfg(windows)]
    pub unsafe fn on_visual(visual: *mut std::ffi::c_void, frame: FrameInfo) -> Result<Self, RenderError> {
        // On the GPU of the ordinary windows: what they have on it (live images, GPU views) shows here too.
        let mut slot = shared_slot(SurfaceOptions::default())
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let options = SurfaceOptions { transparent: true };
        // SAFETY: guaranteed by the caller.
        unsafe {
            pollster::block_on(Self::open(
                Target::Visual(visual),
                frame,
                options,
                Some(&mut *slot),
            ))
        }
    }

    /// Version asynchrone (nécessaire sur le web).
    ///
    /// # Safety
    ///
    /// Comme [`new`](Self::new).
    pub async unsafe fn new_async<W: HasWindowHandle + HasDisplayHandle + ?Sized>(
        window: &W,
        frame: FrameInfo,
    ) -> Result<Self, RenderError> {
        // SAFETY : comme ci-dessus.
        unsafe { Self::new_async_with(window, frame, SurfaceOptions::default()).await }
    }

    /// Version asynchrone de [`with_options`](Self::with_options).
    ///
    /// # Safety
    ///
    /// Comme [`new`](Self::new).
    pub async unsafe fn new_async_with<W: HasWindowHandle + HasDisplayHandle + ?Sized>(
        window: &W,
        frame: FrameInfo,
        options: SurfaceOptions,
    ) -> Result<Self, RenderError> {
        // SAFETY : comme ci-dessus.
        unsafe { Self::open(Target::Window(&ByRef(window)), frame, options, None).await }
    }

    /// Opens the renderer, reusing the GPU of `shared` when there is one (and keeping the one it opens
    /// there).
    ///
    /// # Safety
    ///
    /// Comme [`new`](Self::new).
    async unsafe fn open(
        window: Target<'_>,
        frame: FrameInfo,
        options: SurfaceOptions,
        mut shared: Option<&mut Option<Shared>>,
    ) -> Result<Self, RenderError> {
        if let Some(slot) = shared.as_deref_mut()
            && slot.as_ref().is_some_and(|s| s.lost.load(Ordering::Acquire))
        {
            *slot = None;
        }
        let reused = match shared.as_deref() {
            Some(Some(s)) => {
                // SAFETY : la fenêtre reste valide tant que le renderer existe (contrat de la fonction).
                let surface = unsafe { create_surface(&s.gpu.instance, window) }?;
                s.gpu
                    .adapter
                    .is_surface_supported(&surface)
                    .then(|| (s.gpu.clone(), surface))
            }
            _ => None,
        };
        let reusing = reused.is_some();
        let (gpu, surface) = match reused {
            Some(found) => found,
            // SAFETY : comme ci-dessus.
            None => unsafe { open_gpu(window, options) }.await?,
        };
        mark("gpu ready");
        if !reusing
            && let Some(slot) = shared.as_deref_mut()
            && slot.is_none()
        {
            *slot = Some(Shared::new(gpu.clone()));
        }
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let alpha_mode = if options.transparent {
            see_through_mode(&caps)?
        } else {
            caps.alpha_modes[0]
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: frame.width.max(1),
            height: frame.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            // Une seule image d'avance : un clic se voit une image plus tôt (une interface dessine
            // peu, le GPU n'a pas besoin de file d'attente).
            desired_maximum_frame_latency: 1,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        mark("surface configured");
        let painter = match shared
            .and_then(|slot| slot.as_mut())
            .filter(|s| s.gpu.device == gpu.device)
        {
            Some(s) => {
                let pipelines = match s.pipelines.iter().find(|p| p.format() == format) {
                    Some(p) => p.clone(),
                    None => {
                        let p = Pipelines::compile(&gpu.device, format);
                        s.pipelines.push(p.clone());
                        p
                    }
                };
                Painter::with_pipelines(&gpu.device, &pipelines)
            }
            None => Painter::new(&gpu.device, format),
        };
        mark("pipelines compiled");
        Ok(Self {
            gpu,
            surface,
            config,
            painter,
            frame,
            time: 0.0,
            live: Default::default(),
            id: {
                static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
        })
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// The size and scale it draws at.
    pub fn frame(&self) -> FrameInfo {
        self.frame
    }

    /// From now on, what is not drawn is see-through.
    #[cfg(target_os = "macos")]
    pub fn see_through(&mut self) -> Result<(), RenderError> {
        self.config.alpha_mode = see_through_mode(&self.surface.get_capabilities(&self.gpu.adapter))?;
        self.surface.configure(&self.gpu.device, &self.config);
        Ok(())
    }

    /// Whether a [`LiveImage`](crate::live::LiveImage) of its last frame has a new one to show.
    pub fn wants_frame(&self) -> bool {
        self.live.wants_frame()
    }

    /// Draws `list` as the window shows it, into a picture: its width, its height and its RGBA pixels
    /// (sRGB). What the system draws (title bar, material behind the window) is not in it.
    pub fn capture(&mut self, list: &DrawList) -> (u32, u32, Vec<u8>) {
        let (width, height) = (self.config.width, self.config.height);
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("veka capture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let frame = FrameInfo {
            width,
            height,
            scale: self.frame.scale,
        };
        self.live.prepare(&self.gpu, &mut self.painter, list);
        // The window's own painter: its GPU views and textures are in the picture.
        self.painter
            .draw(&self.gpu.device, &self.gpu.queue, list, frame, &view);
        let mut pixels = crate::read_back(&self.gpu, &texture, width, height);
        if matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        ) {
            for p in pixels.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
        }
        (width, height, pixels)
    }

    /// The time of the frame about to be drawn (seconds, the window's clock), given to GPU views.
    pub fn set_time(&mut self, time: f64) {
        self.time = time;
    }
}

/// Le painter produit de l'alpha prémultiplié.
fn see_through_mode(caps: &wgpu::SurfaceCapabilities) -> Result<wgpu::CompositeAlphaMode, RenderError> {
    [
        wgpu::CompositeAlphaMode::PreMultiplied,
        wgpu::CompositeAlphaMode::PostMultiplied,
    ]
    .into_iter()
    .find(|m| caps.alpha_modes.contains(m))
    .ok_or_else(|| RenderError::Other("surface transparente non prise en charge".into()))
}

/// A GPU opened for windows, kept for the next ones.
struct Shared {
    gpu: Gpu,
    /// Compiled for each target format met.
    pipelines: Vec<Pipelines>,
    /// Set when the device is lost (driver reset): the next window opens a new one.
    lost: Arc<AtomicBool>,
}

impl Shared {
    fn new(gpu: Gpu) -> Self {
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        gpu.device
            .set_device_lost_callback(move |_, _| flag.store(true, Ordering::Release));
        Self {
            gpu,
            pipelines: Vec::new(),
            lost,
        }
    }
}

/// The shared GPU of a presentation kind. On Windows, a see-through window presents through
/// DirectComposition, which takes its own instance; elsewhere every window shares the same one.
#[cfg(not(target_arch = "wasm32"))]
fn shared_slot(options: SurfaceOptions) -> &'static Mutex<Option<Shared>> {
    static SLOTS: [Mutex<Option<Shared>>; 2] = [Mutex::new(None), Mutex::new(None)];
    &SLOTS[usize::from(cfg!(windows) && options.transparent)]
}

/// Opens the GPU of the coming windows of this kind and compiles their pipelines on another thread. Called as
/// an app starts: its first window finds them ready, or waits only for the rest. A failure is left to that
/// window, which tries again and reports it.
#[cfg(not(target_arch = "wasm32"))]
pub fn warm_up(options: SurfaceOptions) {
    // Without a thread, the first window does it all.
    let _ = std::thread::Builder::new()
        .name("Veka GPU".into())
        .spawn(move || {
            let mut slot = shared_slot(options).lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_some() {
                return;
            }
            let instance = open_instance(backend_attempts()[0], options);
            if let Ok(gpu) = pollster::block_on(Gpu::new(instance, None)) {
                let mut shared = Shared::new(gpu);
                // The format D3D12 and Metal list first for a window.
                let format = wgpu::TextureFormat::Bgra8UnormSrgb;
                shared
                    .pipelines
                    .push(Pipelines::compile(&shared.gpu.device, format));
                *slot = Some(shared);
                mark("gpu warmed up");
            }
        });
}

fn open_instance(backends: wgpu::Backends, options: SurfaceOptions) -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    };
    if options.transparent {
        desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    }
    wgpu::Instance::new(desc)
}

/// # Safety
///
/// The window must outlive the surface.
unsafe fn create_surface(
    instance: &wgpu::Instance,
    target: Target<'_>,
) -> Result<wgpu::Surface<'static>, RenderError> {
    let target = match target {
        // SAFETY: guaranteed by the caller.
        Target::Window(w) => {
            unsafe { wgpu::SurfaceTargetUnsafe::from_display_and_window(&ByRef(w), &ByRef(w)) }
                .map_err(|e| RenderError::Other(e.to_string()))?
        }
        #[cfg(windows)]
        Target::Visual(v) => wgpu::SurfaceTargetUnsafe::CompositionVisual(v),
    };
    // SAFETY: guaranteed by the caller.
    unsafe { instance.create_surface_unsafe(target) }.map_err(|e| RenderError::Other(e.to_string()))
}

/// Set once DX12 failed to open on this system: the next windows go straight to the fallback.
#[cfg(windows)]
static DX12_FAILED: AtomicBool = AtomicBool::new(false);

/// The backends to try, in order. On Windows, DX12 alone first (Vulkan is not even loaded when DX12
/// works: an old Vulkan driver can crash the process as the instance enumerates it), then the others.
/// Trying DX12 directly enumerates the adapters once, where a separate check did it twice.
fn backend_attempts() -> Vec<wgpu::Backends> {
    #[cfg(windows)]
    {
        // A plugin with GPU views (D3D12) is loaded: D3D12 when the system has it, whatever
        // `WGPU_BACKEND` says.
        let env = wgpu::Backends::from_env().filter(|_| !crate::gpu_views::prefers_native_backend());
        if let Some(backends) = env {
            return vec![backends];
        }
        if DX12_FAILED.load(Ordering::Relaxed) {
            return vec![wgpu::Backends::PRIMARY];
        }
        vec![wgpu::Backends::DX12, wgpu::Backends::PRIMARY]
    }
    #[cfg(not(windows))]
    vec![wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY)]
}

/// Opens a GPU able to present to `window`, and its surface.
///
/// # Safety
///
/// The window must outlive the surface.
async unsafe fn open_gpu(
    window: Target<'_>,
    options: SurfaceOptions,
) -> Result<(Gpu, wgpu::Surface<'static>), RenderError> {
    let attempts = backend_attempts();
    let mut error = None;
    for (i, backends) in attempts.iter().enumerate() {
        let instance = open_instance(*backends, options);
        mark("gpu instance");
        // SAFETY: guaranteed by the caller.
        let surface = unsafe { create_surface(&instance, window) }?;
        match Gpu::new(instance, Some(&surface)).await {
            Ok(gpu) => return Ok((gpu, surface)),
            Err(e) => {
                #[cfg(windows)]
                if *backends == wgpu::Backends::DX12 && i + 1 < attempts.len() {
                    DX12_FAILED.store(true, Ordering::Relaxed);
                }
                let _ = i;
                error = Some(e);
            }
        }
    }
    Err(error.unwrap_or_else(|| RenderError::NoAdapter("no backend".into())))
}

impl Renderer for WindowRenderer {
    fn resize(&mut self, frame: FrameInfo) {
        self.frame = frame;
        let (w, h) = (frame.width.max(1), frame.height.max(1));
        if (w, h) != (self.config.width, self.config.height) {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.gpu.device, &self.config);
        }
    }

    fn render(&mut self, list: &DrawList) -> Result<(), RenderError> {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
                return Err(RenderError::Lost);
            }
            _ => return Err(RenderError::Lost),
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let frame = FrameInfo {
            width: self.config.width,
            height: self.config.height,
            scale: self.frame.scale,
        };
        // The GPU views of the list draw first, on the same queue (nothing to do without one).
        crate::gpu_views::prepare(
            &self.gpu,
            &mut self.painter,
            self.id,
            list,
            frame.scale,
            self.time,
        );
        self.live.prepare(&self.gpu, &mut self.painter, list);
        self.painter
            .draw(&self.gpu.device, &self.gpu.queue, list, frame, &view);
        self.gpu.queue.present(texture);
        Ok(())
    }
}
