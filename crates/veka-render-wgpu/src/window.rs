//! Rendu dans une fenêtre : surface wgpu créée depuis les handles de la plateforme.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use veka_graphics::DrawList;
use veka_render::{FrameInfo, RenderError, Renderer};

use crate::{Gpu, Painter};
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
}

impl std::fmt::Debug for WindowRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowRenderer")
            .field("gpu", &self.gpu)
            .field("frame", &self.frame)
            .finish()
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
        // SAFETY : garanti par l'appelant.
        unsafe { pollster::block_on(Self::new_async_with(window, frame, options)) }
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
        #[allow(unused_mut)]
        let mut instance = if options.transparent {
            Gpu::transparent_instance()
        } else {
            Gpu::default_instance()
        };
        // A plugin with GPU views (D3D12 on Windows) is loaded: D3D12 when the system has it.
        #[cfg(windows)]
        if crate::gpu_views::prefers_native_backend() {
            let mut desc = wgpu::InstanceDescriptor {
                backends: wgpu::Backends::DX12,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            };
            if options.transparent {
                desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
            }
            let dx12 = wgpu::Instance::new(desc);
            if !pollster::block_on(dx12.enumerate_adapters(wgpu::Backends::DX12)).is_empty() {
                instance = dx12;
            }
        }
        mark("gpu instance");
        // SAFETY : la fenêtre reste valide tant que le renderer existe (contrat de la fonction).
        let target =
            unsafe { wgpu::SurfaceTargetUnsafe::from_display_and_window(&ByRef(window), &ByRef(window)) }
                .map_err(|e| RenderError::Other(e.to_string()))?;
        // SAFETY : la fenêtre reste valide tant que le renderer existe (contrat de la fonction).
        let surface = unsafe { instance.create_surface_unsafe(target) }
            .map_err(|e| RenderError::Other(e.to_string()))?;
        mark("gpu surface");
        let gpu = Gpu::new(instance, Some(&surface)).await?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let alpha_mode = if options.transparent {
            // Le painter produit de l'alpha prémultiplié.
            [
                wgpu::CompositeAlphaMode::PreMultiplied,
                wgpu::CompositeAlphaMode::PostMultiplied,
            ]
            .into_iter()
            .find(|m| caps.alpha_modes.contains(m))
            .ok_or_else(|| RenderError::Other("surface transparente non prise en charge".into()))?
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
        let painter = Painter::new(&gpu.device, format);
        mark("pipelines compiled");
        Ok(Self {
            gpu,
            surface,
            config,
            painter,
            frame,
            time: 0.0,
            id: {
                static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
        })
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// The time of the frame about to be drawn (seconds, the window's clock), given to GPU views.
    pub fn set_time(&mut self, time: f64) {
        self.time = time;
    }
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
        self.painter
            .draw(&self.gpu.device, &self.gpu.queue, list, frame, &view);
        self.gpu.queue.present(texture);
        Ok(())
    }
}
