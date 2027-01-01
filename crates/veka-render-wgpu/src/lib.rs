//! # Veka Render wgpu
//!
//! Le premier renderer de Veka : DirectX 12 sur Windows, Metal sur macOS (Vulkan ailleurs).
//!
//! - Formes : quads instanciés, **SDF analytique** dans le shader (mêmes formules que
//!   `veka-graphics`), antialiasing par la dérivée de la distance.
//! - Texte : glyphes rastérisés par `swash` dans un atlas.
//! - Tout est dessiné dans une **texture intermédiaire** puis copié vers la cible : c'est ce qui
//!   permettra aux effets (`Backdrop`, verre) de lire ce qui est déjà dessiné.

mod atlas;
mod backdrop;
mod external;
pub mod gpu_views;
mod group;
pub mod live;
mod offscreen;
mod painter;
mod ramps;
mod shader;
pub mod video;
mod window;

#[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
pub use external::VulkanDevice;
pub use external::{HostFormat, HostTextureUse};
pub use offscreen::OffscreenRenderer;
pub use painter::{FrameStats, Painter, Pipelines};
pub use veka_render::{FrameInfo, RenderError, Renderer};
#[cfg(not(target_arch = "wasm32"))]
pub use window::warm_up;
pub use window::{SurfaceOptions, WindowRenderer};

/// Instance, adaptateur, appareil et file du GPU.
#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// OpenGL host only (`Gpu::from_opengl`): the vertex array object of wgpu, bound by
    /// [`Gpu::opengl_scope`] around Veka's work. 0 otherwise.
    pub(crate) opengl_vao: u32,
}

impl std::fmt::Debug for Gpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gpu")
            .field("adapter", &self.adapter.get_info().name)
            .finish()
    }
}

impl Gpu {
    /// Ouvre le GPU. `surface` : une surface que l'adaptateur doit pouvoir afficher.
    pub async fn new(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, RenderError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                force_fallback_adapter: false,
                compatible_surface: surface,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        veka_foundation::startup::mark("gpu adapter");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("veka"),
                required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| RenderError::Other(e.to_string()))?;
        veka_foundation::startup::mark("gpu device");
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            opengl_vao: 0,
        })
    }

    /// The native backends of the system: DX12 on Windows (Vulkan only as a fallback), Metal on
    /// macOS, Vulkan elsewhere. `WGPU_BACKEND` (e.g. `vulkan`, `dx12,gl`) chooses others.
    ///
    /// On Windows, Vulkan is not even loaded when DX12 works: an old Vulkan driver can crash the
    /// process as the instance enumerates it (Intel's `igvk64.dll` 27.20.100.9664, an access
    /// violation before the first window was drawn).
    pub fn native_backends() -> wgpu::Backends {
        if let Some(backends) = wgpu::Backends::from_env() {
            return backends;
        }
        #[cfg(windows)]
        {
            static BACKENDS: std::sync::OnceLock<wgpu::Backends> = std::sync::OnceLock::new();
            *BACKENDS.get_or_init(|| {
                let dx12 = wgpu::Instance::new(wgpu::InstanceDescriptor {
                    backends: wgpu::Backends::DX12,
                    ..wgpu::InstanceDescriptor::new_without_display_handle()
                });
                if pollster::block_on(dx12.enumerate_adapters(wgpu::Backends::DX12)).is_empty() {
                    wgpu::Backends::PRIMARY
                } else {
                    wgpu::Backends::DX12
                }
            })
        }
        #[cfg(not(windows))]
        wgpu::Backends::PRIMARY
    }

    /// Instance with the native backends of the system ([`native_backends`](Self::native_backends)).
    pub fn default_instance() -> wgpu::Instance {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: Self::native_backends(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    }

    /// Instance pour une fenêtre transparente : sur Windows, DX12 présente par DirectComposition.
    pub fn transparent_instance() -> wgpu::Instance {
        let mut desc = wgpu::InstanceDescriptor {
            backends: Self::native_backends(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        };
        desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        wgpu::Instance::new(desc)
    }

    /// GPU sans fenêtre (tests, rendu hors écran).
    pub fn headless() -> Result<Self, RenderError> {
        pollster::block_on(Self::new(Self::default_instance(), None))
    }
}

/// Dessine `list` hors écran et renvoie l'image en RGBA 8 bits (sRGB), ligne par ligne.
pub fn render_to_rgba(gpu: &Gpu, list: &veka_graphics::DrawList, frame: FrameInfo) -> Vec<u8> {
    render_to_rgba_with_stats(gpu, list, frame).0
}

/// Comme [`render_to_rgba`], avec ce que l'image a demandé au GPU.
pub fn render_to_rgba_with_stats(
    gpu: &Gpu,
    list: &veka_graphics::DrawList,
    frame: FrameInfo,
) -> (Vec<u8>, FrameStats) {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut painter = Painter::new(&gpu.device, format);
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("veka hors écran"),
        size: wgpu::Extent3d {
            width: frame.width,
            height: frame.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    painter.draw(&gpu.device, &gpu.queue, list, frame, &view);

    let out = read_back(gpu, &target, frame.width, frame.height);
    (out, painter.stats())
}

/// Copies a texture (`Rgba8`, `COPY_SRC`) to the CPU, row by row.
pub fn read_back(gpu: &Gpu, target: &wgpu::Texture, width: u32, height: u32) -> Vec<u8> {
    let row = width * 4;
    let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("veka lecture"),
        size: (padded * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([enc.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("lecture de l'image"));
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("attente du GPU");
    let data = slice.get_mapped_range().expect("accès à l'image");
    let mut out = Vec::with_capacity((row * height) as usize);
    for y in 0..height {
        let start = (y * padded) as usize;
        out.extend_from_slice(&data[start..start + row as usize]);
    }
    out
}
