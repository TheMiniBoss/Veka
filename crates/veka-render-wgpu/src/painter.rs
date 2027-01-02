//! The heart of the renderer: turns a `DrawList` into instanced batches and draws them.

use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex, OnceLock};

use bytemuck::{Pod, Zeroable};
use veka_foundation::{Rect, Transform2D};
use veka_graphics::{BackdropEffect, BlendMode, DrawCommand, DrawList, ImageFilter, Paint, Shape};
use veka_render::FrameInfo;

use crate::atlas::{Atlas, Full, GlyphKey, Page};
use crate::backdrop::{
    self, Backdrop, BackdropPipelines, BackdropShaderInstance, Capture, EffectInstance, ShapeGpu,
    WavesInstance,
};
use crate::group::{self, GroupInstance, GroupPipelines, Groups};
use crate::ramps::{self, Ramps, RampsFull};
use crate::shader::{ShaderDraw, ShaderUniforms, Shaders, arg_values};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    viewport: [f32; 2],
    _pad: [f32; 2],
    clip: RoundClips,
}

/// The rounded clips a batch is drawn under, in pixels: the innermost, and the one around it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct RoundClips {
    /// min.xy, max.xy; an empty rectangle: no clip.
    rects: [[f32; 4]; 2],
    /// Top left, top right, bottom right, bottom left. A negative first value: an ellipse.
    radii: [[f32; 4]; 2],
}

impl RoundClips {
    /// These clips with `shape` of `rect` inside them. A shape whose bounding box says it all (a rectangle),
    /// or turned by `t`, adds nothing to the scissor.
    fn with(self, shape: &Shape, rect: &Rect, t: &Transform2D, s: f32) -> Self {
        if t.b.abs() > 1e-4 || t.c.abs() > 1e-4 {
            return self;
        }
        let (rect, radii, kind) = geometry(shape, rect);
        let scale = (t.a * t.d).abs().sqrt() * s;
        let radii = if kind > 0.5 {
            [-1.0; 4]
        } else {
            radii.map(|r| r * scale)
        };
        if radii.iter().all(|r| *r == 0.0) {
            return self;
        }
        Self {
            rects: [transform_rect(t, &rect, s), self.rects[0]],
            radii: [radii, self.radii[0]],
        }
    }
}

/// Where a command may draw: a rectangle of pixels, and the rounded clips (an index in `Painter::clips`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    scissor: [u32; 4],
    round: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ShapeInstance {
    rect: [f32; 4],
    radii: [f32; 4],
    /// Plain color; for a gradient, the opacity of the layer on the four components.
    color: [f32; 4],
    xform: [f32; 4],
    extra: [f32; 4],
    /// Kind of fill (0 plain, 1 linear, 2 radial, 3 elliptical, 4 angular, 5 mesh), then position of the ramp
    /// in the atlas (texels).
    fill: [f32; 4],
    /// Geometry of the gradient, in points of the local space.
    geo: [f32; 4],
    geo2: [f32; 4],
}

/// A vertex of a path's triangles (`Canvas`): its position, its coverage, and its paint (as a shape's).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PathVertexGpu {
    /// Pixels, then the path's own coordinates.
    position_local: [f32; 4],
    /// `(s, k)` (see `veka_graphics::PathVertex`), unused, unused.
    coverage: [f32; 4],
    color: [f32; 4],
    fill: [f32; 4],
    geo: [f32; 4],
    geo2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct GlyphInstance {
    rect: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ImageInstance {
    /// The top and the left side of the image, as vectors in pixels: it turns, leans and flips with its view.
    axes: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    /// Its top-left corner, in pixels.
    origin: [f32; 2],
    /// 1 when its sides are not those of the pixels: they are then smoothed.
    smooth: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Shapes,
    /// Glyphs with their own colors (emoji): instances of the glyph buffer, color texture.
    ColorGlyphs,
    /// Path triangles (`Canvas`): the range is of indices.
    Paths,
    Glyphs,
    /// Images: one texture per instance (see `Painter::image_ids`).
    Images,
    Effects,
    /// Shaders of the app that read what is behind (the range is one instance).
    BackdropShader,
    /// Abstract Waves surfaces (Veka Material System).
    Waves,
    /// Clears a layer before drawing a group in it.
    Clear,
    /// Composites a layer over what is behind.
    Group,
    /// Draws a layer through a shader of the app (the range is its index).
    Shader,
}

/// A run of instances of the same pipeline, with the same clipping.
#[derive(Clone, Debug)]
struct Batch {
    kind: Kind,
    range: std::ops::Range<u32>,
    cut: Cut,
    /// Capture of the backdrop to make before this batch.
    capture: Option<usize>,
    /// Where to draw: 0 the intermediate texture, k the layer of depth k.
    target: usize,
}

/// The texture of an image and its bind group.
struct ImageGpu {
    _texture: Option<wgpu::Texture>,
    bind_group: wgpu::BindGroup,
    /// The same texture, sampled with sharp pixels (`ImageFilter::Nearest`).
    bind_group_nearest: wgpu::BindGroup,
    /// The last frame that used it.
    last: u64,
    /// A host texture without sRGB format whose bytes are sRGB (an SFML texture, most game textures):
    /// decoded by the shader.
    srgb_bytes: bool,
}

/// What the last frame asked of the GPU (tests, measures).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Captures of the backdrop (copy + blur pyramid).
    pub captures: u32,
    /// Backdrop effects composited.
    pub effects: u32,
    /// Render passes (drawing, pyramid, copy to the target).
    pub passes: u32,
    /// Layers composited (`blend_mode`, `compositing_group`).
    pub groups: u32,
}

/// Pipelines and GPU resources, for a given target format.
pub struct Painter {
    format: wgpu::TextureFormat,
    /// The format Veka draws in before the final copy: `format` with sRGB when it has a variant.
    inner: wgpu::TextureFormat,
    globals: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    globals_layout: wgpu::BindGroupLayout,
    /// Bytes between the globals of two rounded clips, and how many the buffer holds.
    globals_stride: u32,
    globals_room: usize,
    /// The rounded clips of the frame (the first: none).
    clips: Vec<RoundClips>,
    shape_pipeline: wgpu::RenderPipeline,
    path_pipeline: wgpu::RenderPipeline,
    glyph_pipeline: wgpu::RenderPipeline,
    glyph_layout: wgpu::BindGroupLayout,
    /// The bind groups of the atlas textures, with the generation they were made for.
    glyph_bg: Option<(u64, wgpu::BindGroup)>,
    color_bg: Option<(u64, wgpu::BindGroup)>,
    color_glyph_pipeline: wgpu::RenderPipeline,
    image_pipeline: wgpu::RenderPipeline,
    /// For host textures whose bytes are sRGB in a format without sRGB.
    image_bytes_pipeline: wgpu::RenderPipeline,
    /// The textures of the images, kept as long as the images come back.
    textures: std::collections::HashMap<u64, ImageGpu>,
    /// The host's textures (host mode), by the `id` of their `Image::external`.
    external: std::collections::HashMap<u64, ImageGpu>,
    frame_no: u64,
    images: Vec<ImageInstance>,
    /// The image of each instance, and whether it is sampled with sharp pixels.
    image_ids: Vec<(u64, bool)>,
    image_buf: Option<wgpu::Buffer>,
    ramps: Ramps,
    ramps_bg: wgpu::BindGroup,
    blit_pipeline: wgpu::RenderPipeline,
    /// The copy onto what the target already holds (host mode: the interface over the game).
    blit_over_pipeline: wgpu::RenderPipeline,
    blit_layout: wgpu::BindGroupLayout,
    sampler_linear: wgpu::Sampler,
    sampler_nearest: wgpu::Sampler,
    atlas: Atlas,
    intermediate: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup)>,
    shape_buf: Option<wgpu::Buffer>,
    path_vertex_buf: Option<wgpu::Buffer>,
    path_index_buf: Option<wgpu::Buffer>,
    path_vertices: Vec<PathVertexGpu>,
    path_indices: Vec<u32>,
    glyph_buf: Option<wgpu::Buffer>,
    shapes: Vec<ShapeInstance>,
    glyphs: Vec<GlyphInstance>,
    batches: Vec<Batch>,
    backdrop: OnUse<BackdropPipelines, Backdrop>,
    effects: Vec<EffectInstance>,
    effect_capture: Vec<usize>,
    backdrop_shaders: Vec<BackdropShaderInstance>,
    /// Capture and pipeline of each of `backdrop_shaders`.
    backdrop_shader_draws: Vec<(usize, wgpu::RenderPipeline)>,
    surface_shapes: Vec<ShapeGpu>,
    waves: Vec<WavesInstance>,
    waves_capture: Vec<usize>,
    captures: Vec<Capture>,
    groups: OnUse<GroupPipelines, Groups>,
    shaders: Shaders,
    shader_draws: Vec<ShaderDraw>,
    group_instances: Vec<GroupInstance>,
    /// Depth of the layer of each instance of `group_instances`.
    group_layer: Vec<usize>,
    /// Largest layer depth of the frame.
    group_depth: usize,
    stats: FrameStats,
}

impl std::fmt::Debug for Painter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter").field("format", &self.format).finish()
    }
}

/// A value computed on another thread, where that is possible: the web has no threads, and the OpenGL context of a
/// host is current on its own thread only.
pub(crate) enum Later<T> {
    #[cfg(not(target_arch = "wasm32"))]
    Thread(std::thread::JoinHandle<T>),
    Value(T),
}

#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + 'static> Later<T> {
    pub fn spawn(device: &wgpu::Device, f: impl FnOnce() -> T + Send + 'static) -> Self {
        if device.adapter_info().backend == wgpu::Backend::Gl {
            return Later::Value(f());
        }
        Later::Thread(
            std::thread::Builder::new()
                .name("Veka shaders".into())
                .spawn(f)
                .expect("thread to compile shaders"),
        )
    }
}

/// On the web, GPU objects are not `Send`.
#[cfg(target_arch = "wasm32")]
impl<T> Later<T> {
    pub fn spawn(_: &wgpu::Device, f: impl FnOnce() -> T) -> Self {
        Later::Value(f())
    }
}

impl<T> Later<T> {
    /// Waits for the value (a panic of its thread goes on here).
    pub fn get(self) -> T {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Later::Thread(t) => t.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            Later::Value(v) => v,
        }
    }
}

/// What a [`Later`] compiles, shared by the painters of a GPU: the first one to ask waits for it.
struct Shared<T>(Arc<Waited<T>>);

struct Waited<T> {
    later: Mutex<Option<Later<T>>>,
    value: OnceLock<T>,
}

/// A host destroys its GPU device after the last painter: nothing may still compile on it then.
impl<T> Drop for Waited<T> {
    fn drop(&mut self) {
        let later = self.later.get_mut().unwrap_or_else(|e| e.into_inner());
        if let Some(later) = later.take() {
            later.get();
        }
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Shared<T> {
    fn new(later: Later<T>) -> Self {
        Self(Arc::new(Waited {
            later: Mutex::new(Some(later)),
            value: OnceLock::new(),
        }))
    }

    fn get(&self) -> &T {
        self.0.value.get_or_init(|| {
            let mut later = self.0.later.lock().unwrap_or_else(|e| e.into_inner());
            later.take().expect("a value waited for once").get()
        })
    }
}

/// A part of the painter made at its first use. A frame without effects, such as a loading screen, does
/// not wait for their shaders.
struct OnUse<P, T> {
    value: OnceLock<T>,
    from: Shared<P>,
    make: fn(P) -> T,
}

impl<P, T> OnUse<P, T> {
    fn new(from: Shared<P>, make: fn(P) -> T) -> Self {
        Self {
            value: OnceLock::new(),
            from,
            make,
        }
    }
}

impl<P: Clone, T> Deref for OnUse<P, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value.get_or_init(|| (self.make)(self.from.get().clone()))
    }
}

impl<P: Clone, T> DerefMut for OnUse<P, T> {
    fn deref_mut(&mut self) -> &mut T {
        let _ = Self::deref(self);
        self.value.get_mut().expect("made just above")
    }
}

/// Starts compiling a render pipeline. Each one compiles on its own thread: the driver's shader
/// compiler (DXC, Metal) is the longest step of opening a window, and the pipelines do not depend on
/// each other.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    vs: &'static str,
    fs: &'static str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> Later<wgpu::RenderPipeline> {
    let (on, module, layout) = (device.clone(), module.clone(), layout.clone());
    let buffers: Vec<_> = buffers
        .iter()
        .map(|b| {
            b.as_ref()
                .map(|b| (b.array_stride, b.step_mode, b.attributes.to_vec()))
        })
        .collect();
    Later::spawn(device, move || {
        let buffers: Vec<_> = buffers
            .iter()
            .map(|b| {
                b.as_ref()
                    .map(|(array_stride, step_mode, attributes)| wgpu::VertexBufferLayout {
                        array_stride: *array_stride,
                        step_mode: *step_mode,
                        attributes,
                    })
            })
            .collect();
        on.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(vs),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}

const SHAPE_ATTRS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4
];
const PATH_ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4
];
const GLYPH_ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

const IMAGE_ATTRS: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x2, 4 => Float32];

/// What [`Painter`] compiles for a device and a target format: shaders, pipelines, layouts, samplers.
/// Shared by the painters of several windows on the same device ([`Painter::with_pipelines`]): the
/// shader compilation is the longest step of opening a window.
#[derive(Clone)]
pub struct Pipelines {
    format: wgpu::TextureFormat,
    inner: wgpu::TextureFormat,
    globals_layout: wgpu::BindGroupLayout,
    ramps_layout: wgpu::BindGroupLayout,
    shape_pipeline: wgpu::RenderPipeline,
    path_pipeline: wgpu::RenderPipeline,
    glyph_pipeline: wgpu::RenderPipeline,
    glyph_layout: wgpu::BindGroupLayout,
    color_glyph_pipeline: wgpu::RenderPipeline,
    image_pipeline: wgpu::RenderPipeline,
    image_bytes_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    blit_over_pipeline: wgpu::RenderPipeline,
    blit_layout: wgpu::BindGroupLayout,
    sampler_linear: wgpu::Sampler,
    sampler_nearest: wgpu::Sampler,
    backdrop: Shared<BackdropPipelines>,
    groups: Shared<GroupPipelines>,
}

impl std::fmt::Debug for Pipelines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pipelines").field("format", &self.format).finish()
    }
}

impl Pipelines {
    /// The target format they draw to.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Compiles them for `target_format` (see [`Painter::new`]); blocks the time of the shader
    /// compilation.
    pub fn compile(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let format = target_format.add_srgb_suffix();
        let blit_fs = if format == target_format {
            "blit_fs"
        } else {
            "blit_fs_encode"
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("veka shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders.wgsl").into()),
        });
        let blit_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("veka blit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veka globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    // One value for each rounded clip.
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Globals>() as u64),
                },
                count: None,
            }],
        });
        // The effects and layers compile meanwhile, on their own threads.
        let (d, layout) = (device.clone(), globals_layout.clone());
        let backdrop = Later::spawn(device, move || BackdropPipelines::new(&d, format, &layout));
        let (d, layout) = (device.clone(), globals_layout.clone());
        let groups = Later::spawn(device, move || GroupPipelines::new(&d, format, &layout));
        let texture_layout = |label| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            })
        };
        let glyph_layout = texture_layout("veka atlas");
        let blit_layout = texture_layout("veka blit");
        let ramps_layout = texture_layout("veka gradients");
        let shape_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("veka formes"),
            bind_group_layouts: &[Some(&globals_layout), Some(&ramps_layout)],
            immediate_size: 0,
        });
        let glyph_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("veka glyphes"),
            bind_group_layouts: &[Some(&globals_layout), Some(&glyph_layout)],
            immediate_size: 0,
        });
        let blit_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("veka blit"),
            bind_group_layouts: &[Some(&blit_layout)],
            immediate_size: 0,
        });
        let premul = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let shape_pipeline = pipeline(
            device,
            &module,
            &shape_pl,
            "shape_vs",
            "shape_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ShapeInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &SHAPE_ATTRS,
            })],
            format,
            premul,
        );
        let path_pipeline = pipeline(
            device,
            &module,
            &shape_pl,
            "path_vs",
            "path_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PathVertexGpu>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &PATH_ATTRS,
            })],
            format,
            premul,
        );
        let glyph_pipeline = pipeline(
            device,
            &module,
            &glyph_pl,
            "glyph_vs",
            "glyph_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GlyphInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &GLYPH_ATTRS,
            })],
            format,
            premul,
        );
        let color_glyph_pipeline = pipeline(
            device,
            &module,
            &glyph_pl,
            "glyph_vs",
            "color_glyph_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GlyphInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &GLYPH_ATTRS,
            })],
            format,
            premul,
        );
        let image_pipeline = pipeline(
            device,
            &module,
            &glyph_pl,
            "image_vs",
            "image_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ImageInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &IMAGE_ATTRS,
            })],
            format,
            premul,
        );
        let image_bytes_pipeline = pipeline(
            device,
            &module,
            &glyph_pl,
            "image_vs",
            "image_fs_srgb_bytes",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ImageInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &IMAGE_ATTRS,
            })],
            format,
            premul,
        );
        let blit_pipeline = pipeline(
            device,
            &blit_module,
            &blit_pl,
            "blit_vs",
            blit_fs,
            &[],
            target_format,
            None,
        );
        let blit_over_pipeline = pipeline(
            device,
            &blit_module,
            &blit_pl,
            "blit_vs",
            blit_fs,
            &[],
            target_format,
            premul,
        );
        let sampler = |filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        Self {
            format: target_format,
            inner: format,
            globals_layout,
            ramps_layout,
            shape_pipeline: shape_pipeline.get(),
            path_pipeline: path_pipeline.get(),
            glyph_pipeline: glyph_pipeline.get(),
            glyph_layout,
            color_glyph_pipeline: color_glyph_pipeline.get(),
            image_pipeline: image_pipeline.get(),
            image_bytes_pipeline: image_bytes_pipeline.get(),
            blit_pipeline: blit_pipeline.get(),
            blit_over_pipeline: blit_over_pipeline.get(),
            blit_layout,
            sampler_linear: sampler(wgpu::FilterMode::Linear),
            sampler_nearest: sampler(wgpu::FilterMode::Nearest),
            backdrop: Shared::new(backdrop),
            groups: Shared::new(groups),
        }
    }
}

impl Painter {
    /// `target_format`: format of the target. Veka always blends colors in linear, in an sRGB intermediate
    /// texture; an 8-bit target without sRGB (the texture of a host, read as sRGB bytes) receives the colors
    /// encoded in sRGB by the final copy.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        Self::with_pipelines(device, &Pipelines::compile(device, target_format))
    }

    /// Like [`new`](Self::new), with pipelines already compiled for this device (by another painter's
    /// window): nothing to compile.
    pub fn with_pipelines(device: &wgpu::Device, compiled: &Pipelines) -> Self {
        let Pipelines {
            format: target_format,
            inner: format,
            globals_layout,
            ramps_layout,
            shape_pipeline,
            path_pipeline,
            glyph_pipeline,
            glyph_layout,
            color_glyph_pipeline,
            image_pipeline,
            image_bytes_pipeline,
            blit_pipeline,
            blit_over_pipeline,
            blit_layout,
            sampler_linear,
            sampler_nearest,
            backdrop,
            groups,
        } = compiled.clone();
        let globals_stride = (std::mem::size_of::<Globals>() as u32)
            .next_multiple_of(device.limits().min_uniform_buffer_offset_alignment);
        let (globals, globals_bg) = globals_buffer(device, &globals_layout, globals_stride, 1);
        let backdrop = OnUse::new(backdrop, Backdrop::new);
        let groups = OnUse::new(groups, Groups::new);
        let ramps = Ramps::new(device);
        let ramps_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("veka gradients"),
            layout: &ramps_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&ramps.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler_linear),
                },
            ],
        });
        Self {
            format: target_format,
            inner: format,
            globals,
            globals_bg,
            globals_layout,
            globals_stride,
            globals_room: 1,
            clips: Vec::new(),
            shape_pipeline,
            path_pipeline,
            glyph_pipeline,
            glyph_layout,
            glyph_bg: None,
            color_bg: None,
            color_glyph_pipeline,
            image_pipeline,
            image_bytes_pipeline,
            textures: Default::default(),
            external: Default::default(),
            frame_no: 0,
            images: Vec::new(),
            image_ids: Vec::new(),
            image_buf: None,
            ramps,
            ramps_bg,
            blit_pipeline,
            blit_over_pipeline,
            blit_layout,
            sampler_linear,
            sampler_nearest,
            atlas: Atlas::new(device, 1024),
            intermediate: None,
            shape_buf: None,
            path_vertex_buf: None,
            path_index_buf: None,
            path_vertices: Vec::new(),
            path_indices: Vec::new(),
            glyph_buf: None,
            shapes: Vec::new(),
            glyphs: Vec::new(),
            batches: Vec::new(),
            backdrop,
            effects: Vec::new(),
            effect_capture: Vec::new(),
            backdrop_shaders: Vec::new(),
            backdrop_shader_draws: Vec::new(),
            surface_shapes: Vec::new(),
            waves: Vec::new(),
            waves_capture: Vec::new(),
            captures: Vec::new(),
            groups,
            shaders: Shaders::new(device, format),
            shader_draws: Vec::new(),
            group_instances: Vec::new(),
            group_layer: Vec::new(),
            group_depth: 0,
            stats: FrameStats::default(),
        }
    }

    /// What the last frame asked of the GPU.
    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Host mode: makes the host's texture `view` the one drawn for the `Image::external` whose id is
    /// `id` (call again when the view changes).
    pub fn set_texture(&mut self, device: &wgpu::Device, id: u64, view: &wgpu::TextureView) {
        let samplers = [&self.sampler_linear, &self.sampler_nearest];
        let gpu = ImageGpu::from_view(device, view, &self.glyph_layout, samplers);
        self.external.insert(id, gpu);
    }

    /// Gets the texture of `image` ready for this frame. `false`: it has none.
    fn load_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &veka_graphics::Image,
    ) -> bool {
        let max = device.limits().max_texture_dimension_2d;
        if image.width > max || image.height > max {
            return false;
        }
        if image.external {
            return self.external.contains_key(&image.id);
        }
        let samplers = [&self.sampler_linear, &self.sampler_nearest];
        let gpu = self
            .textures
            .entry(image.id)
            .or_insert_with(|| ImageGpu::new(device, queue, image, &self.glyph_layout, samplers));
        gpu.last = self.frame_no;
        true
    }

    /// Host mode: forgets the host's texture `id`.
    pub fn remove_texture(&mut self, id: u64) {
        self.external.remove(&id);
    }

    /// Draws `list` in `target` (a texture view in the format of this painter).
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &DrawList,
        frame: FrameInfo,
        target: &wgpu::TextureView,
    ) {
        self.draw_onto(device, queue, list, frame, target, false);
    }

    /// Like [`draw`](Self::draw); with `keep`, the picture goes over what `target` already holds
    /// (premultiplied alpha) instead of replacing it.
    pub fn draw_onto(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &DrawList,
        frame: FrameInfo,
        target: &wgpu::TextureView,
        keep: bool,
    ) {
        let (w, h) = (frame.width.max(1), frame.height.max(1));
        self.frame_no += 1;
        // Preparation of the instances; if an atlas overflows, it is grown (glyphs) or emptied (gradients)
        // and it starts again once.
        if let Some(b) = &list.behind {
            self.load_image(device, queue, &b.image);
        }
        match self.prepare(device, queue, list, frame) {
            Ok(()) => {}
            Err(Overflow::Glyphs) => {
                let _ = self.prepare(device, queue, list, frame);
            }
            Err(Overflow::Ramps) => {
                self.ramps.clear();
                let _ = self.prepare(device, queue, list, frame);
            }
        }
        if self.clips.len() > self.globals_room {
            self.globals_room = self.clips.len().next_power_of_two();
            (self.globals, self.globals_bg) = globals_buffer(
                device,
                &self.globals_layout,
                self.globals_stride,
                self.globals_room,
            );
        }
        let stride = self.globals_stride as usize;
        let mut globals = vec![0u8; stride * self.clips.len()];
        for (bytes, clip) in globals.chunks_mut(stride).zip(&self.clips) {
            let value = Globals {
                viewport: [w as f32, h as f32],
                _pad: [0.0; 2],
                clip: *clip,
            };
            bytes[..std::mem::size_of::<Globals>()].copy_from_slice(bytemuck::bytes_of(&value));
        }
        queue.write_buffer(&self.globals, 0, &globals);
        let shape_buf = upload(
            device,
            queue,
            &mut self.shape_buf,
            bytemuck::cast_slice(&self.shapes),
            "veka formes",
        );
        let path_vertex_buf = upload(
            device,
            queue,
            &mut self.path_vertex_buf,
            bytemuck::cast_slice(&self.path_vertices),
            "veka chemins",
        );
        let path_index_buf = upload_with(
            device,
            queue,
            &mut self.path_index_buf,
            bytemuck::cast_slice(&self.path_indices),
            "veka path indices",
            wgpu::BufferUsages::INDEX,
        );
        let glyph_buf = upload(
            device,
            queue,
            &mut self.glyph_buf,
            bytemuck::cast_slice(&self.glyphs),
            "veka glyphes",
        );
        let image_buf = upload(
            device,
            queue,
            &mut self.image_buf,
            bytemuck::cast_slice(&self.images),
            "veka images",
        );
        let (layout, sampler) = (&self.glyph_layout, &self.sampler_linear);
        bind_page(
            device,
            layout,
            sampler,
            Some(&self.atlas.mask),
            &mut self.glyph_bg,
        );
        bind_page(
            device,
            layout,
            sampler,
            self.atlas.color.as_ref(),
            &mut self.color_bg,
        );
        self.ensure_intermediate(device, w, h);
        // Every effect samples a capture: without one, the effects are not even asked for.
        let (effect_buf, backdrop_shader_buf, waves_buf) = if self.captures.is_empty() {
            (None, None, None)
        } else {
            let backdrop = &mut *self.backdrop;
            backdrop.prepare(device, queue, &self.captures, w, h);
            backdrop.upload_shapes(device, queue, &self.surface_shapes);
            let instances = |slot: &mut Option<wgpu::Buffer>, bytes: &[u8], label| {
                upload(device, queue, slot, bytes, label)
            };
            (
                instances(
                    &mut backdrop.instance_buf,
                    bytemuck::cast_slice(&self.effects),
                    "veka effets",
                ),
                instances(
                    &mut backdrop.shader_buf,
                    bytemuck::cast_slice(&self.backdrop_shaders),
                    "veka backdrop shaders",
                ),
                instances(
                    &mut backdrop.waves_buf,
                    bytemuck::cast_slice(&self.waves),
                    "veka materials",
                ),
            )
        };
        let under = match (&list.behind, &self.intermediate) {
            (Some(b), Some((_, drawn, _))) if !self.captures.is_empty() => {
                let image = self
                    .textures
                    .get(&b.image.id)
                    .or_else(|| self.external.get(&b.image.id));
                let s = frame.scale;
                let rect = [b.rect.x(), b.rect.y(), b.rect.width(), b.rect.height()].map(|v| v * s);
                image.filter(|_| rect[2] > 0.0 && rect[3] > 0.0).map(|i| {
                    let picture = crate::backdrop::Picture {
                        bind_group: &i.bind_group,
                        layout: &self.glyph_layout,
                        rect,
                        srgb_bytes: i.srgb_bytes,
                        around: b.around.map_or([0.0; 4], |c| c.to_linear_premultiplied()),
                    };
                    self.backdrop.under(device, queue, drawn, &picture)
                })
            }
            _ => None,
        };
        if self.group_depth > 0 {
            let level0 = if self.captures.is_empty() {
                None
            } else {
                self.backdrop.level0_view()
            };
            self.groups.ensure(device, w, h, self.group_depth, level0);
        }
        let shader_bgs: Vec<wgpu::BindGroup> = self
            .shader_draws
            .iter()
            .filter_map(|d| {
                let (_, view) = self.groups.layer(d.layer)?;
                Some(self.shaders.bind_group(device, view, &d.uniforms))
            })
            .collect();
        let group_buf = if self.group_instances.is_empty() {
            None
        } else {
            upload(
                device,
                queue,
                &mut self.groups.instance_buf,
                bytemuck::cast_slice(&self.group_instances),
                "veka calques",
            )
        };
        let (inter_tex, inter_view, inter_bg) = self.intermediate.as_ref().expect("intermediate texture");
        let mut stats = FrameStats {
            captures: self.captures.len() as u32,
            effects: (self.effects.len() + self.backdrop_shaders.len() + self.waves.len()) as u32,
            passes: 0,
            groups: self.group_instances.len() as u32,
        };
        let groups = &self.groups;
        let texture = |target: usize| -> Option<(&wgpu::Texture, &wgpu::TextureView)> {
            if target == 0 {
                Some((inter_tex, inter_view))
            } else {
                groups.layer(target).map(|(t, v)| (t, v))
            }
        };

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("veka") });
        // The drawing is cut before each capture of the backdrop, at each change of texture (layer) and when
        // a layer is cleared.
        let n = self.batches.len();
        let mut start = 0;
        let mut main_cleared = false;
        loop {
            if start >= n && main_cleared {
                break;
            }
            let target = self.batches.get(start).map_or(0, |b| b.target);
            let Some((_, view)) = texture(target) else {
                start += 1;
                continue;
            };
            let mut clear = false;
            if let Some(b) = self.batches.get(start) {
                clear = b.kind == Kind::Clear;
                if let Some(c) = b.capture {
                    if !main_cleared {
                        // Nothing is drawn yet: the capture reads an empty frame.
                        let _ = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("veka effacement"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: inter_view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        stats.passes += 1;
                        main_cleared = true;
                    }
                    if let Some((source, _)) = texture(self.captures[c].source) {
                        // A layer apart (an opacity, a blend) knows only its own content.
                        let under = under.as_ref().filter(|_| self.captures[c].source == 0);
                        self.backdrop.capture(&mut enc, source, &self.captures, c, under);
                        stats.passes += 1 + 3 * self.captures[c].levels;
                    }
                }
            }
            if target == 0 && !main_cleared {
                clear = true;
                main_cleared = true;
            }
            let end = (start + 1..n)
                .find(|&i| {
                    let b = &self.batches[i];
                    b.capture.is_some() || b.target != target || b.kind == Kind::Clear
                })
                .unwrap_or(n);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("veka dessin"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if clear {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            stats.passes += 1;
            let mut round = None;
            let glyph_bg = &self.glyph_bg.as_ref().expect("atlas").1;
            for b in &self.batches[start.min(n)..end] {
                if b.kind == Kind::Clear
                    || b.range.is_empty()
                    || b.cut.scissor[2] == 0
                    || b.cut.scissor[3] == 0
                {
                    continue;
                }
                let [x, y, width, height] = b.cut.scissor;
                pass.set_scissor_rect(x, y, width, height);
                if round != Some(b.cut.round) {
                    pass.set_bind_group(0, &self.globals_bg, &[b.cut.round * self.globals_stride]);
                    round = Some(b.cut.round);
                }
                match b.kind {
                    Kind::Shapes => {
                        pass.set_pipeline(&self.shape_pipeline);
                        pass.set_bind_group(1, &self.ramps_bg, &[]);
                        pass.set_vertex_buffer(0, shape_buf.as_ref().expect("formes").slice(..));
                    }
                    Kind::Paths => {
                        pass.set_pipeline(&self.path_pipeline);
                        pass.set_bind_group(1, &self.ramps_bg, &[]);
                        pass.set_vertex_buffer(0, path_vertex_buf.as_ref().expect("chemins").slice(..));
                        pass.set_index_buffer(
                            path_index_buf.as_ref().expect("indices").slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        pass.draw_indexed(b.range.clone(), 0, 0..1);
                        continue;
                    }
                    Kind::Glyphs => {
                        pass.set_pipeline(&self.glyph_pipeline);
                        pass.set_bind_group(1, glyph_bg, &[]);
                        pass.set_vertex_buffer(0, glyph_buf.as_ref().expect("glyphes").slice(..));
                    }
                    Kind::ColorGlyphs => {
                        let Some((_, bg)) = &self.color_bg else { continue };
                        pass.set_pipeline(&self.color_glyph_pipeline);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, glyph_buf.as_ref().expect("glyphes").slice(..));
                    }
                    Kind::Images => {
                        pass.set_vertex_buffer(0, image_buf.as_ref().expect("images").slice(..));
                        // One texture per image: one draw per instance.
                        let mut bytes = None;
                        for k in b.range.clone() {
                            let (id, nearest) = self.image_ids[k as usize];
                            if let Some(t) = self.textures.get(&id).or_else(|| self.external.get(&id)) {
                                if bytes != Some(t.srgb_bytes) {
                                    pass.set_pipeline(if t.srgb_bytes {
                                        &self.image_bytes_pipeline
                                    } else {
                                        &self.image_pipeline
                                    });
                                    bytes = Some(t.srgb_bytes);
                                }
                                let bg = if nearest {
                                    &t.bind_group_nearest
                                } else {
                                    &t.bind_group
                                };
                                pass.set_bind_group(1, bg, &[]);
                                pass.draw(0..6, k..k + 1);
                            }
                        }
                        continue;
                    }
                    Kind::Effects => {
                        let Some(bg) = self.backdrop.effect_bind_group() else {
                            continue;
                        };
                        pass.set_pipeline(&self.backdrop.effect_pipeline);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, effect_buf.as_ref().expect("effets").slice(..));
                    }
                    Kind::BackdropShader => {
                        let k = b.range.start as usize;
                        let (Some(bg), Some(shapes), Some((_, pipeline))) = (
                            self.backdrop.effect_bind_group(),
                            self.backdrop.shapes_bind_group(),
                            self.backdrop_shader_draws.get(k),
                        ) else {
                            continue;
                        };
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_bind_group(2, shapes, &[]);
                        pass.set_vertex_buffer(
                            0,
                            backdrop_shader_buf.as_ref().expect("backdrop shaders").slice(..),
                        );
                    }
                    Kind::Waves => {
                        let (Some(bg), Some(shapes)) = (
                            self.backdrop.effect_bind_group(),
                            self.backdrop.shapes_bind_group(),
                        ) else {
                            continue;
                        };
                        pass.set_pipeline(&self.backdrop.waves_pipeline);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_bind_group(2, shapes, &[]);
                        pass.set_vertex_buffer(0, waves_buf.as_ref().expect("materials").slice(..));
                    }
                    Kind::Group => {
                        let layer = self.group_layer[b.range.start as usize];
                        let Some(bg) = groups.bind_group(layer) else {
                            continue;
                        };
                        pass.set_pipeline(&groups.pipeline);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, group_buf.as_ref().expect("calques").slice(..));
                    }
                    Kind::Shader => {
                        let k = b.range.start as usize;
                        let (Some(d), Some(bg)) = (self.shader_draws.get(k), shader_bgs.get(k)) else {
                            continue;
                        };
                        pass.set_pipeline(&d.pipeline);
                        pass.set_bind_group(0, bg, &[]);
                        pass.draw(0..6, 0..1);
                        // The other pipelines expect the globals there.
                        round = None;
                        continue;
                    }
                    Kind::Clear => unreachable!("skipped above"),
                }
                pass.draw(0..6, b.range.clone());
            }
            drop(pass);
            start = end;
        }
        {
            // Copy to the target.
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("veka copie"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if keep {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(if keep {
                &self.blit_over_pipeline
            } else {
                &self.blit_pipeline
            });
            pass.set_bind_group(0, inter_bg, &[]);
            pass.draw(0..3, 0..1);
            stats.passes += 1;
        }
        self.stats = stats;
        queue.submit([enc.finish()]);
    }

    fn ensure_intermediate(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self
            .intermediate
            .as_ref()
            .is_some_and(|(t, ..)| t.width() == w && t.height() == h)
        {
            return;
        }
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("veka intermediate"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.inner,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("veka blit"),
            layout: &self.blit_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler_nearest),
                },
            ],
        });
        self.intermediate = Some((tex, view, bg));
    }

    /// Goes through the list: shapes and glyphs as instances, grouped in consecutive batches.
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &DrawList,
        frame: FrameInfo,
    ) -> Result<(), Overflow> {
        self.shapes.clear();
        self.path_vertices.clear();
        self.path_indices.clear();
        self.glyphs.clear();
        self.images.clear();
        self.image_ids.clear();
        self.batches.clear();
        self.effects.clear();
        self.effect_capture.clear();
        self.backdrop_shaders.clear();
        self.backdrop_shader_draws.clear();
        self.surface_shapes.clear();
        self.waves.clear();
        self.waves_capture.clear();
        self.captures.clear();
        self.group_instances.clear();
        self.group_layer.clear();
        self.group_depth = 0;
        self.shader_draws.clear();
        let (fw, fh) = (frame.width.max(1) as f32, frame.height.max(1) as f32);
        // What was drawn since the last capture (pixels), to know whether an effect can share it.
        let mut dirty: Vec<[f32; 4]> = Vec::new();
        let mut current: Option<usize> = None;
        let s = frame.scale;
        let full = [0, 0, frame.width.max(1), frame.height.max(1)];
        let mut transforms = vec![Transform2D::IDENTITY];
        let full = Cut {
            scissor: full,
            round: 0,
        };
        let mut clips = vec![full];
        self.clips.clear();
        self.clips.push(RoundClips::default());
        let mut opacity = vec![1.0f32];
        // Open groups; `None`: group drawn directly (normal, opaque, or too deep).
        let mut groups: Vec<Option<OpenGroup>> = Vec::new();
        // Texture drawn in: 0 the intermediate one, k the layer of depth k.
        let mut target = 0usize;

        for (i, cmd) in list.commands.iter().enumerate() {
            let t = *transforms.last().expect("stack");
            let cut = *clips.last().expect("stack");
            let alpha = *opacity.last().expect("stack");
            match cmd {
                DrawCommand::FillShape { shape, rect, paint } => {
                    let inst = shape_instance(&mut self.ramps, queue, shape, rect, paint, &t, s, alpha, 0.0)?;
                    push(
                        &mut self.batches,
                        Kind::Shapes,
                        self.shapes.len() as u32,
                        cut,
                        None,
                        target,
                    );
                    self.shapes.push(inst);
                    let area = transform_bounds(&t, rect, 1.0, s);
                    grow(&mut groups, area, cut.scissor);
                    if current.is_some() {
                        mark(&mut dirty, area);
                    }
                }
                DrawCommand::StrokeShape {
                    shape,
                    rect,
                    paint,
                    width,
                } => {
                    let inst =
                        shape_instance(&mut self.ramps, queue, shape, rect, paint, &t, s, alpha, *width)?;
                    push(
                        &mut self.batches,
                        Kind::Shapes,
                        self.shapes.len() as u32,
                        cut,
                        None,
                        target,
                    );
                    self.shapes.push(inst);
                    let area = transform_bounds(&t, rect, 1.0 + width * 0.5, s);
                    grow(&mut groups, area, cut.scissor);
                    if current.is_some() {
                        mark(&mut dirty, area);
                    }
                }
                DrawCommand::FillPath { path, paint, rule } => {
                    let px = t.then(&Transform2D::scale(s, s));
                    let mesh = veka_graphics::fill_mesh(path, *rule, &px);
                    let area = transform_bounds(&t, &path.bounds(), 1.0, s);
                    if self.push_path(queue, &mesh, path, paint, alpha, cut, target)? {
                        grow(&mut groups, area, cut.scissor);
                        if current.is_some() {
                            mark(&mut dirty, area);
                        }
                    }
                }
                DrawCommand::StrokePath { path, paint, style } => {
                    let px = t.then(&Transform2D::scale(s, s));
                    let stroke = veka_graphics::stroke_mesh(path, style, &px);
                    let m = 1.0 + style.width * 0.5 * style.miter_limit.max(1.0);
                    let area = transform_bounds(&t, &path.bounds(), m, s);
                    let a = alpha * stroke.alpha;
                    if self.push_path(queue, &stroke.mesh, path, paint, a, cut, target)? {
                        grow(&mut groups, area, cut.scissor);
                        if current.is_some() {
                            mark(&mut dirty, area);
                        }
                    }
                }
                DrawCommand::Glyphs(run) => {
                    let Some(font) = list.fonts.get(run.font.0 as usize) else {
                        continue;
                    };
                    let data = (*font.data).as_ref();
                    // Scale of the transform (no rotation of glyphs).
                    let ts = (t.a * t.d - t.b * t.c).abs().sqrt().max(1e-4);
                    let size_px = run.size * s * ts;
                    // Text: plain color (average of a gradient) for now.
                    let color = premul(paint_color(&run.paint), alpha);
                    let variation = GlyphKey::variation_of(&font.coords);
                    for g in &list.glyphs[run.glyphs.start as usize..run.glyphs.end as usize] {
                        let p = t.apply(veka_foundation::Point::new(g.x, g.y));
                        let (gx, gy) = (p.x * s, p.y * s);
                        let ix = gx.floor();
                        let subpx = (((gx - ix) * 4.0).round() as u8).min(3);
                        let key = GlyphKey {
                            font: font.key,
                            index: font.index,
                            glyph: g.id,
                            size_q: (size_px * 4.0).round() as u32,
                            subpx,
                            variation,
                        };
                        let Some(e) = self.atlas.get(device, queue, key, data, &font.coords)? else {
                            continue;
                        };
                        // A color glyph keeps its colors: only the opacity of the text applies.
                        let (kind, atlas_size, color) = match &self.atlas.color {
                            Some(page) if e.color => (Kind::ColorGlyphs, page.size, [color[3]; 4]),
                            _ => (Kind::Glyphs, self.atlas.mask.size, color),
                        };
                        let atlas_size = atlas_size as f32;
                        let x = ix + e.left as f32;
                        let y = gy.round() - e.top as f32;
                        push(
                            &mut self.batches,
                            kind,
                            self.glyphs.len() as u32,
                            cut,
                            None,
                            target,
                        );
                        let area = [x, y, x + e.width as f32, y + e.height as f32];
                        grow(&mut groups, area, cut.scissor);
                        if current.is_some() {
                            mark(&mut dirty, area);
                        }
                        self.glyphs.push(GlyphInstance {
                            rect: [x, y, e.width as f32, e.height as f32],
                            uv: [
                                e.x as f32 / atlas_size,
                                e.y as f32 / atlas_size,
                                (e.x + e.width) as f32 / atlas_size,
                                (e.y + e.height) as f32 / atlas_size,
                            ],
                            color,
                        });
                    }
                }
                DrawCommand::Image {
                    image,
                    rect,
                    source,
                    opacity: o,
                    filter,
                    tint,
                } => {
                    if !self.load_image(device, queue, image) {
                        continue;
                    }
                    let r = transform_rect(&t, rect, s);
                    let (w, h) = (rect.width() * s, rect.height() * s);
                    let axes = [t.a * w, t.b * w, t.c * h, t.d * h];
                    let corner = t.apply(rect.origin);
                    let a = (alpha * o).clamp(0.0, 1.0);
                    push(
                        &mut self.batches,
                        Kind::Images,
                        self.images.len() as u32,
                        cut,
                        None,
                        target,
                    );
                    grow(&mut groups, r, cut.scissor);
                    if current.is_some() {
                        mark(&mut dirty, r);
                    }
                    let nearest = match filter {
                        ImageFilter::Linear => false,
                        ImageFilter::Nearest => true,
                        // Sharp when each texel covers at least one pixel of the target.
                        ImageFilter::Auto => {
                            let texels_w = (source.width() * image.width as f32).abs();
                            let texels_h = (source.height() * image.height as f32).abs();
                            let side = |x: f32, y: f32| x.hypot(y) + 0.5;
                            side(axes[0], axes[1]) >= texels_w && side(axes[2], axes[3]) >= texels_h
                        }
                    };
                    self.image_ids.push((image.id, nearest));
                    let along = |x: f32, y: f32| x.abs() < 1e-3 || y.abs() < 1e-3;
                    let upright = along(axes[0], axes[1]) && along(axes[2], axes[3]);
                    self.images.push(ImageInstance {
                        axes,
                        origin: [corner.x * s, corner.y * s],
                        smooth: if upright { 0.0 } else { 1.0 },
                        uv: [source.x(), source.y(), source.max_x(), source.max_y()],
                        color: premul(*tint, a),
                    });
                }
                DrawCommand::PushClip { shape, rect } => {
                    // The scissor cuts the bounding box, the shaders the rounded corners.
                    let around = self.clips[cut.round as usize];
                    let clip = around.with(shape, rect, &t, s);
                    let round = if clip == around {
                        cut.round
                    } else {
                        self.clips.push(clip);
                        self.clips.len() as u32 - 1
                    };
                    let r = transform_rect(&t, rect, s);
                    clips.push(Cut {
                        scissor: intersect(cut.scissor, r, full.scissor),
                        round,
                    });
                }
                DrawCommand::PopClip => {
                    if clips.len() > 1 {
                        clips.pop();
                    }
                }
                DrawCommand::PushTransform(m) => transforms.push(m.then(&t)),
                DrawCommand::PopTransform => {
                    if transforms.len() > 1 {
                        transforms.pop();
                    }
                }
                // The opacity multiplies each element (no layer composited apart).
                DrawCommand::PushLayer { opacity: o } => opacity.push(alpha * o),
                DrawCommand::PopLayer => {
                    if opacity.len() > 1 {
                        opacity.pop();
                    }
                }
                DrawCommand::PushGroup { blend, opacity: o } => {
                    let a = alpha * o.clamp(0.0, 1.0);
                    let depth = groups.iter().flatten().count() + 1;
                    if (*blend == BlendMode::Normal && a >= 1.0 && !isolates(&list.commands[i + 1..]))
                        || depth > group::MAX_DEPTH
                    {
                        // Nothing to blend: drawn directly.
                        groups.push(None);
                        opacity.push(a);
                        continue;
                    }
                    self.group_depth = self.group_depth.max(depth);
                    // The layer is cleared, then the subtree is drawn in it at full opacity.
                    self.batches.push(Batch {
                        kind: Kind::Clear,
                        range: 0..0,
                        cut: full,
                        capture: None,
                        target: depth,
                    });
                    groups.push(Some(OpenGroup {
                        blend: *blend,
                        alpha: a,
                        bounds: None,
                        target: depth,
                        parent: target,
                        shader: None,
                    }));
                    target = depth;
                    opacity.push(1.0);
                    // A capture read in the layer cannot be used again outside, nor the other way round.
                    current = None;
                    dirty.clear();
                }
                DrawCommand::PushShader { effect, rect } => {
                    let depth = groups.iter().flatten().count() + 1;
                    let pipeline = if depth > group::MAX_DEPTH {
                        None
                    } else {
                        self.shaders.pipeline(device, effect)
                    };
                    let Some(pipeline) = pipeline else {
                        // It does not compile: the view as it is.
                        groups.push(None);
                        opacity.push(alpha);
                        continue;
                    };
                    let view = transform_bounds(&t, rect, 0.0, s);
                    let scale = if rect.width() > 0.0 {
                        (view[2] - view[0]) / rect.width()
                    } else {
                        s
                    };
                    let offset = effect.max_sample_offset;
                    self.group_depth = self.group_depth.max(depth);
                    self.batches.push(Batch {
                        kind: Kind::Clear,
                        range: 0..0,
                        cut: full,
                        capture: None,
                        target: depth,
                    });
                    groups.push(Some(OpenGroup {
                        blend: BlendMode::Normal,
                        alpha: alpha.clamp(0.0, 1.0),
                        bounds: None,
                        target: depth,
                        parent: target,
                        shader: Some(OpenShader {
                            pipeline,
                            uniforms: ShaderUniforms {
                                viewport: [fw, fh],
                                origin: [view[0], view[1]],
                                rect: [0.0; 4],
                                size: [rect.width(), rect.height()],
                                scale,
                                opacity: alpha.clamp(0.0, 1.0),
                                args: arg_values(&effect.shader.args),
                            },
                            view,
                            margin: [offset.width.max(0.0) * scale, offset.height.max(0.0) * scale],
                        }),
                    }));
                    target = depth;
                    opacity.push(1.0);
                    current = None;
                    dirty.clear();
                }
                DrawCommand::PopGroup => {
                    if opacity.len() > 1 {
                        opacity.pop();
                    }
                    let Some(Some(g)) = groups.pop() else {
                        continue;
                    };
                    target = g.parent;
                    current = None;
                    dirty.clear();
                    if let Some(sh) = g.shader {
                        let area = g.bounds.map_or(sh.view, |b| union(&b, &sh.view));
                        let region = [
                            (area[0] - sh.margin[0]).max(0.0).floor(),
                            (area[1] - sh.margin[1]).max(0.0).floor(),
                            (area[2] + sh.margin[0]).min(fw).ceil(),
                            (area[3] + sh.margin[1]).min(fh).ceil(),
                        ];
                        if region[2] <= region[0] || region[3] <= region[1] || g.alpha <= 0.0 {
                            continue;
                        }
                        let mut uniforms = sh.uniforms;
                        uniforms.rect = region;
                        self.shader_draws.push(ShaderDraw {
                            pipeline: sh.pipeline,
                            uniforms,
                            layer: g.target,
                        });
                        let n = self.shader_draws.len() as u32;
                        self.batches.push(Batch {
                            kind: Kind::Shader,
                            range: n - 1..n,
                            cut,
                            capture: None,
                            target,
                        });
                        grow(&mut groups, region, cut.scissor);
                        continue;
                    }
                    // A mask covers all its parent drew: outside the mask, the parent is erased.
                    let bounds = if g.blend == BlendMode::DestinationIn {
                        match groups.iter().rev().find_map(|p| p.as_ref()) {
                            Some(p) => p.bounds,
                            None => Some([0.0, 0.0, fw, fh]),
                        }
                    } else {
                        g.bounds
                    };
                    let Some(b) = bounds else {
                        continue;
                    };
                    let region = [
                        b[0].max(0.0).floor(),
                        b[1].max(0.0).floor(),
                        b[2].min(fw).ceil(),
                        b[3].min(fh).ceil(),
                    ];
                    if region[2] <= region[0] || region[3] <= region[1] || g.alpha <= 0.0 {
                        continue;
                    }
                    self.captures.push(Capture {
                        region,
                        levels: 0,
                        source: target,
                    });
                    let c = self.captures.len() - 1;
                    self.group_instances.push(GroupInstance {
                        rect: region,
                        params: [g.blend as u32 as f32, g.alpha, 0.0, 0.0],
                    });
                    self.group_layer.push(g.target);
                    self.batches.push(Batch {
                        kind: Kind::Group,
                        range: self.group_instances.len() as u32 - 1..self.group_instances.len() as u32,
                        cut: full,
                        capture: Some(c),
                        target,
                    });
                    grow(&mut groups, region, full.scissor);
                }
                DrawCommand::Backdrop { shape, rect, effect } => {
                    let (radius, low, extra_margin) = match effect {
                        BackdropEffect::Blur(b) => (b.radius, b.low_quality, 0.0),
                        BackdropEffect::Shader(e) => (e.blur, e.low_quality, e.margin.max(0.0)),
                        BackdropEffect::Material(m) => (m.blur(), m.low_quality, 0.0),
                        _ => continue,
                    };
                    // One that does not compile draws nothing (its error is reported).
                    let shader = match effect {
                        BackdropEffect::Shader(e) => {
                            let layout = &self.backdrop.surface_layout;
                            match self.shaders.backdrop_pipeline(device, &e.shader, layout) {
                                Some(p) => Some(p),
                                None => continue,
                            }
                        }
                        _ => None,
                    };
                    // The shapes (a group has several) and their box.
                    let surface_shapes = match effect {
                        BackdropEffect::Shader(e) => e.shapes_or(*shape, *rect),
                        BackdropEffect::Material(m) => m.shapes_or(*shape, *rect),
                        _ => Vec::new(),
                    };
                    let bounds_local = surface_shapes.iter().fold(*rect, |acc, g| acc.union(&g.rect));
                    let b = transform_bounds(&t, &bounds_local, 1.0 + extra_margin, s);
                    let clip = [
                        cut.scissor[0] as f32,
                        cut.scissor[1] as f32,
                        (cut.scissor[0] + cut.scissor[2]) as f32,
                        (cut.scissor[1] + cut.scissor[3]) as f32,
                    ];
                    let visible = [
                        b[0].max(clip[0]),
                        b[1].max(clip[1]),
                        b[2].min(clip[2]),
                        b[3].min(clip[3]),
                    ];
                    if visible[2] <= visible[0] || visible[3] <= visible[1] || alpha <= 0.0 {
                        continue;
                    }
                    let ts = (t.a * t.d - t.b * t.c).abs().sqrt().max(1e-4);
                    let px_per_pt = s * ts;
                    let reach = effect.reach() * px_per_pt + 2.0;
                    let region = [
                        (visible[0] - reach).max(0.0).floor(),
                        (visible[1] - reach).max(0.0).floor(),
                        (visible[2] + reach).min(fw).ceil(),
                        (visible[3] + reach).min(fh).ceil(),
                    ];
                    let mut lf = backdrop::blur_level(radius.max(0.0) * px_per_pt);
                    // Under level 1 the sharp backdrop is mixed in: at one pixel per point, the letters behind a menu
                    // would stay whole. Where text lies on the surface, a blur of `LETTERS` points reaches level 1.
                    if let BackdropEffect::Material(m) = effect
                        && let veka_graphics::MaterialKind::AbstractWaves(w) = &m.kind
                    {
                        const LETTERS: f32 = 2.4;
                        lf = lf.max(w.legible.clamp(0.0, 1.0) * (radius / LETTERS).clamp(0.0, 1.0));
                    }
                    if low {
                        lf = lf.round();
                    }
                    let levels = (lf.ceil() as u32).min(backdrop::LEVELS as u32 - 1);
                    // Shares the capture under way if nothing was drawn on this area since.
                    let reuse = current.filter(|_| !dirty.iter().any(|d| overlaps(d, &region)));
                    let (c, capture) = match reuse {
                        Some(c) => {
                            let cap = &mut self.captures[c];
                            cap.region = union(&cap.region, &region);
                            cap.levels = cap.levels.max(levels);
                            (c, None)
                        }
                        None => {
                            self.captures.push(Capture {
                                region,
                                levels,
                                source: target,
                            });
                            dirty.clear();
                            let c = self.captures.len() - 1;
                            current = Some(c);
                            (c, Some(c))
                        }
                    };
                    // Compositing changes these pixels: a next effect over them will have to capture again.
                    mark(&mut dirty, visible);
                    grow(&mut groups, visible, cut.scissor);
                    let lin = |c: veka_foundation::Color| {
                        veka_foundation::Color { a: 1.0, ..c }.to_linear_premultiplied()
                    };
                    let xform = [t.a * s, t.b * s, t.c * s, t.d * s];
                    let (kind, index) = match effect {
                        BackdropEffect::Shader(e) => {
                            let first = self.surface_shapes.len();
                            push_shapes(&mut self.surface_shapes, &surface_shapes);
                            for args in arg_values(&e.shader.args)[..e.shader.args.len()].chunks(3) {
                                let arg = |i: usize| args.get(i).copied().unwrap_or_default();
                                self.surface_shapes.push(ShapeGpu {
                                    rect: arg(0),
                                    radii: arg(1),
                                    kind: arg(2),
                                });
                            }
                            let tint = lin(e.tint);
                            let corner = bounds_local.origin;
                            let pointer = list
                                .pointer
                                .filter(|_| e.interactive)
                                .and_then(|p| Some(t.inverse()?.apply(p)));
                            self.backdrop_shaders.push(BackdropShaderInstance {
                                rect: [
                                    bounds_local.x(),
                                    bounds_local.y(),
                                    bounds_local.width(),
                                    bounds_local.height(),
                                ],
                                xform,
                                extra: [t.tx * s, t.ty * s, first as f32, surface_shapes.len() as f32],
                                region,
                                settings: [
                                    lf,
                                    e.smoothness.max(0.0),
                                    alpha,
                                    if e.low_quality { 1.0 } else { 0.0 },
                                ],
                                pointer: [
                                    pointer.map_or(0.0, |p| p.x - corner.x),
                                    pointer.map_or(0.0, |p| p.y - corner.y),
                                    if pointer.is_some() { 1.0 } else { 0.0 },
                                    e.margin.max(0.0),
                                ],
                                tint: [
                                    tint[0],
                                    tint[1],
                                    tint[2],
                                    (e.tint_amount * e.tint.a).clamp(0.0, 1.0),
                                ],
                            });
                            let pipeline = shader.expect("compiled above");
                            self.backdrop_shader_draws.push((c, pipeline));
                            (Kind::BackdropShader, self.backdrop_shaders.len() as u32 - 1)
                        }
                        BackdropEffect::Blur(blur) => {
                            let (grect, radii, k) = geometry(shape, rect);
                            let tint = lin(blur.tint);
                            self.effects.push(EffectInstance {
                                rect: [grect.x(), grect.y(), grect.width(), grect.height()],
                                radii,
                                xform,
                                extra: [t.tx * s, t.ty * s, k, alpha],
                                params: [
                                    lf,
                                    blur.saturation,
                                    if blur.low_quality { 0.0 } else { blur.noise },
                                    if blur.low_quality { 1.0 } else { 0.0 },
                                ],
                                tint: [
                                    tint[0],
                                    tint[1],
                                    tint[2],
                                    (blur.tint_amount * blur.tint.a).clamp(0.0, 1.0),
                                ],
                                region,
                            });
                            self.effect_capture.push(c);
                            (Kind::Effects, self.effects.len() as u32 - 1)
                        }
                        BackdropEffect::Material(m) => {
                            let first = self.surface_shapes.len();
                            push_shapes(&mut self.surface_shapes, &surface_shapes);
                            let veka_graphics::MaterialKind::AbstractWaves(w) = &m.kind else {
                                continue;
                            };
                            // The finer constants follow the shapes, in three records of the same buffer.
                            let tuning = self.surface_shapes.len();
                            let k = &w.tuning;
                            // The edge lens follows the smallest shape, in window points.
                            let half = surface_shapes
                                .iter()
                                .map(|g| 0.5 * g.rect.width().min(g.rect.height()))
                                .fold(f32::MAX, f32::min);
                            let per_point = (t.a * t.d - t.b * t.c).abs().sqrt();
                            let (edge_reach, edge_width) = k.edge_lens(half * per_point);
                            self.surface_shapes.push(ShapeGpu {
                                rect: [k.frequency, k.bend, k.fold_height, k.fiber_height],
                                radii: [
                                    k.fiber_frequency,
                                    k.bezel_height,
                                    k.bezel_width.max(0.01),
                                    k.pressure,
                                ],
                                kind: [k.pulse, k.pulse_speed, k.pulse_width.max(0.01), k.pulse_decay],
                            });
                            self.surface_shapes.push(ShapeGpu {
                                rect: [
                                    k.reflection,
                                    k.reflection_offset,
                                    k.shininess.max(0.0),
                                    k.specular,
                                ],
                                radii: [k.rim, k.shadow, k.tint, k.veil],
                                kind: [k.clarity.clamp(0.0, 1.0), k.lens, edge_reach, edge_width],
                            });
                            self.surface_shapes.push(ShapeGpu {
                                rect: [
                                    k.fold_light.max(0.0),
                                    if k.edge_refraction != 0.0 { 1.0 } else { 0.0 },
                                    k.edge_light.max(0.0),
                                    w.legible.clamp(0.0, 2.0),
                                ],
                                radii: [0.0; 4],
                                kind: [0.0; 4],
                            });
                            let field = &list.waves;
                            let pointer = list.pointer.unwrap_or(veka_foundation::Point::new(-1e5, -1e5));
                            // The spectrum stays encoded sRGB: the shader mixes like the prototype.
                            let srgb = |c: veka_foundation::Color| [c.r, c.g, c.b, 1.0];
                            self.waves.push(WavesInstance {
                                rect: [
                                    bounds_local.x(),
                                    bounds_local.y(),
                                    bounds_local.width(),
                                    bounds_local.height(),
                                ],
                                xform,
                                extra: [t.tx * s, t.ty * s, first as f32, surface_shapes.len() as f32],
                                region,
                                m1: [
                                    w.amplitude.max(0.0),
                                    w.wave_size.max(1.0),
                                    w.intensity.max(0.0),
                                    alpha,
                                ],
                                m2: [
                                    w.refraction,
                                    w.dispersion.max(0.0),
                                    w.chroma.clamp(0.0, 1.0),
                                    w.magnification.clamp(0.0, 1.0),
                                ],
                                m3: [
                                    w.highlight.max(0.0),
                                    m.smoothness.max(0.0),
                                    w.light.clamp(0.0, 1.0),
                                    if m.low_quality { 1.0 } else { 0.0 },
                                ],
                                m4: [
                                    s,
                                    (field.time - field.paused) * w.speed,
                                    w.strain.clamp(-1.0, 1.0),
                                    lf,
                                ],
                                ca: srgb(w.spectrum[0]),
                                cb: srgb(w.spectrum[1]),
                                cc: srgb(w.spectrum[2]),
                                f1: [pointer.x, pointer.y, field.pressure.clamp(0.0, 1.0), fw / s],
                                f2: [
                                    field.pulse_origin.x,
                                    field.pulse_origin.y,
                                    field.pulse_age.max(0.0),
                                    // Interactive (1) and focus easing (2).
                                    if w.interactive { 1.0 } else { 0.0 }
                                        + if w.focus.is_some() { 2.0 } else { 0.0 },
                                ],
                                f3: match w.focus {
                                    Some(f) => [f.from, f.to, f.since, tuning as f32],
                                    None => [0.0, 0.0, 0.0, tuning as f32],
                                },
                                f4: [
                                    field.previous_origin.x,
                                    field.previous_origin.y,
                                    field.time,
                                    w.strain_since,
                                ],
                            });
                            self.waves_capture.push(c);
                            (Kind::Waves, self.waves.len() as u32 - 1)
                        }
                        _ => unreachable!("filtered above"),
                    };
                    if capture.is_some() {
                        self.batches.push(Batch {
                            kind,
                            range: index..index + 1,
                            cut,
                            capture,
                            target,
                        });
                    } else {
                        push(&mut self.batches, kind, index, cut, None, target);
                    }
                }
            }
        }
        // The textures of images that were not used for a while are given back.
        let keep = self.frame_no.saturating_sub(8);
        self.textures.retain(|_, t| t.last >= keep);
        // Each effect reads the whole area of its capture (grown by the effects that share it).
        for (e, &c) in self.effects.iter_mut().zip(&self.effect_capture) {
            e.region = self.captures[c].region;
        }
        for (e, &c) in self.waves.iter_mut().zip(&self.waves_capture) {
            e.region = self.captures[c].region;
        }
        for (e, (c, _)) in self.backdrop_shaders.iter_mut().zip(&self.backdrop_shader_draws) {
            e.region = self.captures[*c].region;
        }
        Ok(())
    }
}

/// The globals of `room` rounded clips, `stride` bytes apart.
fn globals_buffer(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    stride: u32,
    room: usize,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("veka globals"),
        size: stride as u64 * room as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("veka globals"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buffer,
                offset: 0,
                size: wgpu::BufferSize::new(std::mem::size_of::<Globals>() as u64),
            }),
        }],
    });
    (buffer, group)
}

/// An image's texture with one of the samplers.
fn image_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("veka image"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

impl Painter {
    /// Adds a path's triangles with `paint` (resolved as a shape's, over the path's bounds). `false`
    /// when there is nothing to draw.
    #[allow(clippy::too_many_arguments)]
    fn push_path(
        &mut self,
        queue: &wgpu::Queue,
        mesh: &veka_graphics::PathMesh,
        path: &veka_graphics::Path,
        paint: &Paint,
        alpha: f32,
        cut: Cut,
        target: usize,
    ) -> Result<bool, RampsFull> {
        if mesh.is_empty() {
            return Ok(false);
        }
        let paint = shape_instance(
            &mut self.ramps,
            queue,
            &Shape::Rectangle,
            &path.bounds(),
            paint,
            &Transform2D::IDENTITY,
            1.0,
            alpha,
            0.0,
        )?;
        let base = self.path_vertices.len() as u32;
        let start = self.path_indices.len() as u32;
        self.path_vertices
            .extend(mesh.vertices.iter().map(|v| PathVertexGpu {
                position_local: [v.position[0], v.position[1], v.local[0], v.local[1]],
                coverage: [v.coverage[0], v.coverage[1], 0.0, 0.0],
                color: paint.color,
                fill: paint.fill,
                geo: paint.geo,
                geo2: paint.geo2,
            }));
        self.path_indices.extend(mesh.indices.iter().map(|i| i + base));
        push(&mut self.batches, Kind::Paths, start, cut, None, target);
        if let Some(b) = self.batches.last_mut() {
            b.range.end = self.path_indices.len() as u32;
        }
        Ok(true)
    }
}

impl ImageGpu {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &veka_graphics::Image,
        layout: &wgpu::BindGroupLayout,
        samplers: [&wgpu::Sampler; 2],
    ) -> Self {
        let size = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("veka image"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &image.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * image.width),
                rows_per_image: Some(image.height),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let [bind_group, bind_group_nearest] = samplers.map(|s| image_bind_group(device, layout, &view, s));
        ImageGpu {
            _texture: Some(texture),
            bind_group,
            bind_group_nearest,
            last: 0,
            srgb_bytes: false,
        }
    }

    /// A texture of the host, sampled as it is.
    fn from_view(
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        layout: &wgpu::BindGroupLayout,
        samplers: [&wgpu::Sampler; 2],
    ) -> Self {
        let [bind_group, bind_group_nearest] = samplers.map(|s| image_bind_group(device, layout, view, s));
        ImageGpu {
            _texture: None,
            bind_group,
            bind_group_nearest,
            last: 0,
            srgb_bytes: matches!(
                view.texture().format(),
                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
            ),
        }
    }
}

/// An atlas is full during the preparation.
enum Overflow {
    Glyphs,
    Ramps,
}

impl From<Full> for Overflow {
    fn from(_: Full) -> Self {
        Overflow::Glyphs
    }
}

impl From<RampsFull> for Overflow {
    fn from(_: RampsFull) -> Self {
        Overflow::Ramps
    }
}

/// Makes the bind group of an atlas texture again when the texture changed.
fn bind_page(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    page: Option<&Page>,
    bound: &mut Option<(u64, wgpu::BindGroup)>,
) {
    let Some(page) = page else { return };
    if bound.as_ref().is_some_and(|(g, _)| *g == page.generation) {
        return;
    }
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("veka atlas"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&page.view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    *bound = Some((page.generation, group));
}

fn push(batches: &mut Vec<Batch>, kind: Kind, index: u32, cut: Cut, capture: Option<usize>, target: usize) {
    // Each backdrop shader has its own pipeline.
    if capture.is_none()
        && kind != Kind::BackdropShader
        && let Some(b) = batches.last_mut()
        && b.kind == kind
        && b.target == target
        && b.cut == cut
        && b.range.end == index
    {
        b.range.end += 1;
        return;
    }
    batches.push(Batch {
        kind,
        range: index..index + 1,
        cut,
        capture,
        target,
    });
}

/// A normal and opaque group only needs a layer if it isolates something: a blend mode or a backdrop effect
/// before its end (they must only read the content of the group).
fn isolates(rest: &[DrawCommand]) -> bool {
    let mut depth = 0usize;
    for c in rest {
        match c {
            DrawCommand::PushGroup { blend, .. } => {
                if *blend != BlendMode::Normal {
                    return true;
                }
                depth += 1;
            }
            DrawCommand::PushShader { .. } => depth += 1,
            DrawCommand::PopGroup => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            }
            DrawCommand::Backdrop { .. } => return true,
            _ => {}
        }
    }
    false
}

/// A group being prepared.
struct OpenGroup {
    blend: BlendMode,
    /// Opacity of the group (that of the layers around it included).
    alpha: f32,
    /// What the group drew, in pixels.
    bounds: Option<[f32; 4]>,
    /// Texture of the group and of its parent.
    target: usize,
    parent: usize,
    /// Drawn through a shader of the app instead of blended.
    shader: Option<OpenShader>,
}

struct OpenShader {
    pipeline: wgpu::RenderPipeline,
    /// The uniforms, the area drawn still to be set.
    uniforms: ShaderUniforms,
    /// The view, and how far around it the effect draws, in pixels.
    view: [f32; 4],
    margin: [f32; 2],
}

/// Adds `r` (pixels, clipped to `scissor`) to the area of the nearest open group.
fn grow(groups: &mut [Option<OpenGroup>], r: [f32; 4], scissor: [u32; 4]) {
    let Some(g) = groups.iter_mut().rev().find_map(Option::as_mut) else {
        return;
    };
    let c = [
        r[0].max(scissor[0] as f32),
        r[1].max(scissor[1] as f32),
        r[2].min((scissor[0] + scissor[2]) as f32),
        r[3].min((scissor[1] + scissor[3]) as f32),
    ];
    if c[2] <= c[0] || c[3] <= c[1] {
        return;
    }
    g.bounds = Some(g.bounds.map_or(c, |b| union(&b, &c)));
}

/// Adds a drawn area; beyond 64, they are merged (a coarser but bounded test).
fn mark(dirty: &mut Vec<[f32; 4]>, r: [f32; 4]) {
    if dirty.len() >= 64 {
        let all = dirty.iter().fold(r, |acc, d| union(&acc, d));
        dirty.clear();
        dirty.push(all);
    } else {
        dirty.push(r);
    }
}

fn overlaps(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn union(a: &[f32; 4], b: &[f32; 4]) -> [f32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// Bounding box in pixels of `r` grown by `margin` points, transformed (four corners).
fn transform_bounds(t: &Transform2D, r: &Rect, margin: f32, s: f32) -> [f32; 4] {
    let (x0, y0, x1, y1) = (
        r.x() - margin,
        r.y() - margin,
        r.max_x() + margin,
        r.max_y() + margin,
    );
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        let p = t.apply(veka_foundation::Point::new(x, y));
        b = [
            b[0].min(p.x * s),
            b[1].min(p.y * s),
            b[2].max(p.x * s),
            b[3].max(p.y * s),
        ];
    }
    b
}

/// Adds the shapes of a surface to those of the frame.
fn push_shapes(out: &mut Vec<ShapeGpu>, shapes: &[veka_graphics::SurfaceShape]) {
    out.extend(shapes.iter().map(|s| {
        let (r, radii, kind) = geometry(&s.shape, &s.rect);
        ShapeGpu {
            rect: [r.x(), r.y(), r.width(), r.height()],
            radii,
            kind: [kind, 0.0, 0.0, 0.0],
        }
    }));
}

/// Rectangle, radii of the corners and kind (0 box, 1 ellipse) of a shape for the shaders.
fn geometry(shape: &Shape, rect: &Rect) -> (Rect, [f32; 4], f32) {
    // The circle is drawn as a centered square box with entirely rounded corners.
    let rect = if matches!(shape, Shape::Circle) {
        rect.centered(veka_foundation::Size::new(
            rect.size.min_side(),
            rect.size.min_side(),
        ))
    } else {
        *rect
    };
    let r = shape.corner_radii(&rect);
    let kind = if matches!(shape, Shape::Ellipse) { 1.0 } else { 0.0 };
    (
        rect,
        [r.top_left, r.top_right, r.bottom_right, r.bottom_left],
        kind,
    )
}

fn paint_color(p: &Paint) -> veka_foundation::Color {
    match p {
        // A token should not have come this far: easy to see.
        Paint::Token(..) => veka_colora::UNKNOWN,
        p => p.average(),
    }
}

fn premul(c: veka_foundation::Color, alpha: f32) -> [f32; 4] {
    c.opacity(alpha).to_linear_premultiplied()
}

/// Position of a ramp for the shader: (x of the first texel, v of the middle of the row).
fn ramp_uv(slot: ramps::Slot) -> (f32, f32) {
    (slot.x as f32, (slot.y as f32 + 0.5) / ramps::SIZE as f32)
}

#[allow(clippy::too_many_arguments)]
fn shape_instance(
    atlas: &mut Ramps,
    queue: &wgpu::Queue,
    shape: &Shape,
    rect: &Rect,
    paint: &Paint,
    t: &Transform2D,
    s: f32,
    alpha: f32,
    stroke: f32,
) -> Result<ShapeInstance, RampsFull> {
    let (rect, radii, kind) = geometry(shape, rect);
    let gradient_alpha = [alpha; 4];
    let (color, fill, geo, geo2) = match paint {
        Paint::Linear(g) => {
            let (u, v) = ramp_uv(atlas.ramp(queue, &g.gradient)?);
            let (a, b) = (g.start.in_rect(&rect), g.end.in_rect(&rect));
            (gradient_alpha, [1.0, u, v, 0.0], [a.x, a.y, b.x, b.y], [0.0; 4])
        }
        Paint::Radial(g) => {
            let (u, v) = ramp_uv(atlas.ramp(queue, &g.gradient)?);
            let c = g.center.in_rect(&rect);
            (
                gradient_alpha,
                [2.0, u, v, 0.0],
                [c.x, c.y, g.start_radius, g.end_radius],
                [0.0; 4],
            )
        }
        Paint::Elliptical(g) => {
            let (u, v) = ramp_uv(atlas.ramp(queue, &g.gradient)?);
            let c = g.center.in_rect(&rect);
            (
                gradient_alpha,
                [3.0, u, v, 0.0],
                [c.x, c.y, rect.width() * 0.5, rect.height() * 0.5],
                [g.start_fraction, g.end_fraction, 0.0, 0.0],
            )
        }
        Paint::Angular(g) => {
            let (u, v) = ramp_uv(atlas.ramp(queue, &g.gradient)?);
            let c = g.center.in_rect(&rect);
            (
                gradient_alpha,
                [4.0, u, v, 0.0],
                [
                    c.x,
                    c.y,
                    g.start_angle.to_radians(),
                    (g.end_angle - g.start_angle).to_radians(),
                ],
                [0.0; 4],
            )
        }
        Paint::Mesh(m) if m.is_valid() => {
            let slot = atlas.mesh(queue, m)?;
            let n = ramps::SIZE as f32;
            // Half a cell of margin so as not to read the neighbor.
            let (x0, y0) = (slot.x as f32 + 0.5, slot.y as f32 + 0.5);
            let (x1, y1) = (
                (slot.x + ramps::MESH) as f32 - 0.5,
                (slot.y + ramps::MESH) as f32 - 0.5,
            );
            (
                gradient_alpha,
                [5.0, 0.0, 0.0, 0.0],
                [rect.x(), rect.y(), rect.width(), rect.height()],
                [x0 / n, y0 / n, x1 / n, y1 / n],
            )
        }
        p => (premul(paint_color(p), alpha), [0.0; 4], [0.0; 4], [0.0; 4]),
    };
    Ok(ShapeInstance {
        rect: [rect.x(), rect.y(), rect.width(), rect.height()],
        radii,
        color,
        xform: [t.a * s, t.b * s, t.c * s, t.d * s],
        extra: [t.tx * s, t.ty * s, kind, stroke],
        fill,
        geo,
        geo2,
    })
}

fn transform_rect(t: &Transform2D, r: &Rect, s: f32) -> [f32; 4] {
    let a = t.apply(r.origin);
    let b = t.apply(veka_foundation::Point::new(r.max_x(), r.max_y()));
    // Turned by something else than a quarter, the two other corners go further.
    let c = t.apply(veka_foundation::Point::new(r.max_x(), r.y()));
    let d = t.apply(veka_foundation::Point::new(r.x(), r.max_y()));
    [
        a.x.min(b.x).min(c.x).min(d.x) * s,
        a.y.min(b.y).min(c.y).min(d.y) * s,
        a.x.max(b.x).max(c.x).max(d.x) * s,
        a.y.max(b.y).max(c.y).max(d.y) * s,
    ]
}

fn intersect(cur: [u32; 4], r: [f32; 4], full: [u32; 4]) -> [u32; 4] {
    let x0 = (r[0].floor().max(0.0) as u32).max(cur[0]);
    let y0 = (r[1].floor().max(0.0) as u32).max(cur[1]);
    let x1 = (r[2].ceil().max(0.0) as u32).min(cur[0] + cur[2]).min(full[2]);
    let y1 = (r[3].ceil().max(0.0) as u32).min(cur[1] + cur[3]).min(full[3]);
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// Copy of the instances into a buffer (grown if needed). `None` if there is nothing.
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slot: &mut Option<wgpu::Buffer>,
    bytes: &[u8],
    label: &str,
) -> Option<wgpu::Buffer> {
    upload_with(device, queue, slot, bytes, label, wgpu::BufferUsages::VERTEX)
}

/// [`upload`] into a buffer of `usage` (vertices or indices).
fn upload_with(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slot: &mut Option<wgpu::Buffer>,
    bytes: &[u8],
    label: &str,
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    if bytes.is_empty() {
        return None;
    }
    if slot.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) {
        *slot = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (bytes.len() as u64).next_power_of_two().max(4096),
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    let buf = slot.as_ref().expect("tampon").clone();
    queue.write_buffer(&buf, 0, bytes);
    Some(buf)
}
