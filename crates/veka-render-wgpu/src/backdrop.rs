//! Reading of the backdrop (step 6): captures, blur pyramid and compositing of effects.
//!
//! The painter cuts its drawing at captures. A capture copies an area of the intermediate texture into level
//! 0 of the pyramid, then computes the blurred levels that its effects need. Several effects share a capture
//! as long as nothing was drawn on their area since (VekaUI 4a).

use bytemuck::{Pod, Zeroable};

/// Levels of the pyramid: 0 (sharp) to 7 (1/128, blur of about 200 pixels).
pub(crate) const LEVELS: usize = 8;

/// Blur of a level k ≈ `SIGMA_PER_LEVEL` · 2^k pixels (reduction then gaussian of 1.5 texel).
pub(crate) const SIGMA_PER_LEVEL: f32 = 1.6;

/// An effect to composite.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct EffectInstance {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub xform: [f32; 4],
    /// tx, ty, kind (0 box, 1 ellipse), opacity.
    pub extra: [f32; 4],
    /// Blur level (fractional), saturation, grain, reduced quality (1).
    pub params: [f32; 4],
    /// Linear tint; a = share of the tint.
    pub tint: [f32; 4],
    /// Captured area, in pixels: min.xy, max.xy.
    pub region: [f32; 4],
    /// Ripple: strength (pixels), 1 / size of the waves (pixels), time.
    pub flow: [f32; 4],
}

const EFFECT_ATTRS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4
];

/// A liquid glass to composite (its shapes are in [`GlassShapeGpu`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct GlassInstance {
    /// Box of all the shapes, local space.
    pub rect: [f32; 4],
    pub xform: [f32; 4],
    /// tx, ty, first shape, number of shapes.
    pub extra: [f32; 4],
    /// Blur level, refraction (px), width of the edge (px), aberration.
    pub p1: [f32; 4],
    /// Highlight, merging (local space), saturation, opacity.
    pub p2: [f32; 4],
    pub tint: [f32; 4],
    pub region: [f32; 4],
    /// Pointer (px), pointer present (1), reduced quality (1).
    pub light: [f32; 4],
    /// Dark edge, inner light, shadow, radius of the shadow (px).
    pub p3: [f32; 4],
}

const GLASS_ATTRS: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4
];

/// An Abstract Waves surface to compose (its shapes are in [`GlassShapeGpu`], like a glass).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct WavesInstance {
    /// Box of all shapes, local frame.
    pub rect: [f32; 4],
    pub xform: [f32; 4],
    /// tx, ty, first shape, shape count.
    pub extra: [f32; 4],
    pub region: [f32; 4],
    /// Amplitude, wave size (pt), intensity, opacity.
    pub m1: [f32; 4],
    /// Refraction, dispersion, chroma, magnification.
    pub m2: [f32; 4],
    /// Highlight, fusion (local frame), light, reduced quality.
    pub m3: [f32; 4],
    /// Scale (px per window pt), field time, strain, blur level.
    pub m4: [f32; 4],
    /// The spectrum, encoded sRGB.
    pub ca: [f32; 4],
    pub cb: [f32; 4],
    pub cc: [f32; 4],
    /// Pointer (pt), pressure, window width (pt).
    pub f1: [f32; 4],
    /// Pulse origin (pt), pulse age (s), interactive.
    pub f2: [f32; 4],
    /// Focus: from, to, since (field time), focus mode.
    pub f3: [f32; 4],
    /// Previous pulse origin (pt), field time.
    pub f4: [f32; 4],
}

const WAVES_ATTRS: [wgpu::VertexAttribute; 15] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
    8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4,
    13 => Float32x4, 14 => Float32x4
];

/// A shape of a glass, read by the shader in a storage buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct GlassShapeGpu {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub kind: [f32; 4],
}

/// A capture: the copied area (whole pixels) and the highest blur level asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Capture {
    pub region: [f32; 4],
    pub levels: u32,
    /// Texture read: 0 the intermediate texture, k the layer of depth k.
    pub source: usize,
}

impl Capture {
    fn pixels(&self, w: u32, h: u32) -> [u32; 4] {
        let x0 = (self.region[0].floor().max(0.0) as u32).min(w);
        let y0 = (self.region[1].floor().max(0.0) as u32).min(h);
        let x1 = (self.region[2].ceil().max(0.0) as u32).min(w);
        let y1 = (self.region[3].ceil().max(0.0) as u32).min(h);
        [x0, y0, x1, y1]
    }
}

/// The (fractional) blur level of a radius in pixels. Level k ≈ blur of `SIGMA_PER_LEVEL` · 2^k pixels;
/// between two levels, they are mixed.
pub(crate) fn blur_level(radius_px: f32) -> f32 {
    if radius_px <= SIGMA_PER_LEVEL {
        return 0.0;
    }
    (radius_px / SIGMA_PER_LEVEL)
        .log2()
        .clamp(0.0, (LEVELS - 1) as f32)
}

/// Uniforms of a pass of the pyramid, at 256 bytes (alignment of dynamic offsets).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassUniform {
    src_size: [f32; 2],
    dir: [f32; 2],
    bounds: [f32; 4],
    _pad: [f32; 56],
}

const PASS_STRIDE: u64 = std::mem::size_of::<PassUniform>() as u64;

struct Pyramid {
    size: (u32, u32),
    /// Level 0 (copy) then the blurred levels.
    levels: Vec<(wgpu::Texture, wgpu::TextureView)>,
    /// Intermediate result of the horizontal blur (index 0 unused).
    temps: Vec<(wgpu::Texture, wgpu::TextureView)>,
    level_bg: Vec<wgpu::BindGroup>,
    temp_bg: Vec<wgpu::BindGroup>,
    effect_bg: wgpu::BindGroup,
}

/// The compiled part of [`Backdrop`], shared by the windows of a device.
#[derive(Clone)]
pub(crate) struct BackdropPipelines {
    format: wgpu::TextureFormat,
    tex_layout: wgpu::BindGroupLayout,
    pass_layout: wgpu::BindGroupLayout,
    levels_layout: wgpu::BindGroupLayout,
    down_pipeline: wgpu::RenderPipeline,
    gauss_pipeline: wgpu::RenderPipeline,
    effect_pipeline: wgpu::RenderPipeline,
    glass_pipeline: wgpu::RenderPipeline,
    waves_pipeline: wgpu::RenderPipeline,
    shapes_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// Pipelines and textures of the backdrop effects.
pub(crate) struct Backdrop {
    format: wgpu::TextureFormat,
    tex_layout: wgpu::BindGroupLayout,
    pass_layout: wgpu::BindGroupLayout,
    levels_layout: wgpu::BindGroupLayout,
    down_pipeline: wgpu::RenderPipeline,
    gauss_pipeline: wgpu::RenderPipeline,
    pub effect_pipeline: wgpu::RenderPipeline,
    pub glass_pipeline: wgpu::RenderPipeline,
    pub waves_pipeline: wgpu::RenderPipeline,
    pub waves_buf: Option<wgpu::Buffer>,
    shapes_layout: wgpu::BindGroupLayout,
    shapes: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    pub glass_buf: Option<wgpu::Buffer>,
    sampler: wgpu::Sampler,
    pass_buf: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    pyramid: Option<Pyramid>,
    /// Passes of the pyramid per capture, for the offset of their uniforms.
    pass_base: Vec<u32>,
    pub instance_buf: Option<wgpu::Buffer>,
    /// Made the first time a window gives what is behind it.
    behind: Option<BehindPipeline>,
}

/// Puts the picture of what is behind the window under a capture.
struct BehindPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
}

/// The picture of what is behind the window.
pub(crate) struct Picture<'a> {
    pub bind_group: &'a wgpu::BindGroup,
    pub layout: &'a wgpu::BindGroupLayout,
    /// Where it lies, in pixels.
    pub rect: [f32; 4],
    /// Its bytes are sRGB in a format without sRGB.
    pub srgb_bytes: bool,
    /// What is where it is not: linear, premultiplied.
    pub around: [f32; 4],
}

/// What is behind the window, ready for the captures of a frame.
pub(crate) struct Under<'a> {
    drawn: wgpu::BindGroup,
    picture: &'a wgpu::BindGroup,
    place: wgpu::BindGroup,
}

impl BackdropPipelines {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let pass_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("veka pyramide"),
            source: wgpu::ShaderSource::Wgsl(include_str!("backdrop_pass.wgsl").into()),
        });
        let effect_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("veka effets"),
            // The materials (`waves.wgsl`) share the composition code of the glass.
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("backdrop_effect.wgsl"),
                    "\n",
                    include_str!("waves.wgsl")
                )
                .into(),
            ),
        });
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veka pyramid: source"),
            entries: &[texture_entry(0), sampler_entry(1)],
        });
        let pass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veka pyramid: pass"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(PASS_STRIDE),
                },
                count: None,
            }],
        });
        let mut entries: Vec<_> = (0..LEVELS as u32).map(texture_entry).collect();
        entries.push(sampler_entry(LEVELS as u32));
        let levels_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veka pyramid: levels"),
            entries: &entries,
        });
        let pass_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("veka pyramide"),
            bind_group_layouts: &[Some(&tex_layout), Some(&pass_layout)],
            immediate_size: 0,
        });
        let effect_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("veka effets"),
            bind_group_layouts: &[Some(globals_layout), Some(&levels_layout)],
            immediate_size: 0,
        });
        let shapes_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veka glass: shapes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let glass_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("veka verre"),
            bind_group_layouts: &[Some(globals_layout), Some(&levels_layout), Some(&shapes_layout)],
            immediate_size: 0,
        });
        let glass_pipeline = crate::painter::pipeline(
            device,
            &effect_module,
            &glass_pl,
            "glass_vs",
            "glass_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GlassInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &GLASS_ATTRS,
            })],
            format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let waves_pipeline = crate::painter::pipeline(
            device,
            &effect_module,
            &glass_pl,
            "waves_vs",
            "waves_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<WavesInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &WAVES_ATTRS,
            })],
            format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let pass_pipeline =
            |fs| crate::painter::pipeline(device, &pass_module, &pass_pl, "full_vs", fs, &[], format, None);
        let down_pipeline = pass_pipeline("down_fs");
        let gauss_pipeline = pass_pipeline("gauss_fs");
        let effect_pipeline = crate::painter::pipeline(
            device,
            &effect_module,
            &effect_pl,
            "effect_vs",
            "effect_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<EffectInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &EFFECT_ATTRS,
            })],
            format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("veka pyramide"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            format,
            tex_layout,
            pass_layout,
            levels_layout,
            down_pipeline: down_pipeline.get(),
            gauss_pipeline: gauss_pipeline.get(),
            effect_pipeline: effect_pipeline.get(),
            glass_pipeline: glass_pipeline.get(),
            waves_pipeline: waves_pipeline.get(),
            shapes_layout,
            sampler,
        }
    }
}

impl Backdrop {
    pub fn new(compiled: BackdropPipelines) -> Self {
        let BackdropPipelines {
            format,
            tex_layout,
            pass_layout,
            levels_layout,
            down_pipeline,
            gauss_pipeline,
            effect_pipeline,
            glass_pipeline,
            waves_pipeline,
            shapes_layout,
            sampler,
        } = compiled;
        Self {
            format,
            tex_layout,
            pass_layout,
            levels_layout,
            down_pipeline,
            gauss_pipeline,
            effect_pipeline,
            glass_pipeline,
            waves_pipeline,
            waves_buf: None,
            shapes_layout,
            shapes: None,
            glass_buf: None,
            sampler,
            pass_buf: None,
            pyramid: None,
            pass_base: Vec::new(),
            instance_buf: None,
            behind: None,
        }
    }

    /// The textures of the pyramid, at the size of the window (created at the first effect).
    fn ensure(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.pyramid.as_ref().is_some_and(|p| p.size == (w, h)) {
            return;
        }
        let texture = |label, k: usize, usage| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w.div_ceil(1 << k).max(1),
                    height: h.div_ceil(1 << k).max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };
        let levels: Vec<_> = (0..LEVELS)
            .map(|k| {
                let usage = wgpu::TextureUsages::TEXTURE_BINDING
                    | if k == 0 {
                        wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT
                    } else {
                        wgpu::TextureUsages::RENDER_ATTACHMENT
                    };
                texture("veka pyramide", k, usage)
            })
            .collect();
        let temps: Vec<_> = (0..LEVELS)
            .map(|k| {
                texture(
                    "veka pyramide (flou horizontal)",
                    k.max(1),
                    wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                )
            })
            .collect();
        let source = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("veka pyramid: source"),
                layout: &self.tex_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        let level_bg = levels.iter().map(|(_, v)| source(v)).collect();
        let temp_bg = temps.iter().map(|(_, v)| source(v)).collect();
        let mut entries: Vec<_> = levels
            .iter()
            .enumerate()
            .map(|(k, (_, v))| wgpu::BindGroupEntry {
                binding: k as u32,
                resource: wgpu::BindingResource::TextureView(v),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: LEVELS as u32,
            resource: wgpu::BindingResource::Sampler(&self.sampler),
        });
        let effect_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("veka pyramid: levels"),
            layout: &self.levels_layout,
            entries: &entries,
        });
        self.pyramid = Some(Pyramid {
            size: (w, h),
            levels,
            temps,
            level_bg,
            temp_bg,
            effect_bg,
        });
    }

    /// Prepares the textures and uniforms of all the captures of the frame.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        captures: &[Capture],
        w: u32,
        h: u32,
    ) {
        self.pass_base.clear();
        if captures.is_empty() {
            return;
        }
        self.ensure(device, w, h);
        let mut passes = Vec::new();
        for c in captures {
            self.pass_base.push(passes.len() as u32);
            let px = c.pixels(w, h);
            for k in 1..=c.levels as usize {
                // Reduction: reads level k-1 in the captured area.
                let src = k - 1;
                passes.push(PassUniform {
                    src_size: level_size(w, h, src),
                    dir: [0.0, 0.0],
                    bounds: level_bounds(px, src),
                    _pad: [0.0; 56],
                });
            }
            for k in 1..=c.levels as usize {
                for dir in [[1.0, 0.0], [0.0, 1.0]] {
                    passes.push(PassUniform {
                        src_size: level_size(w, h, k),
                        dir,
                        bounds: level_bounds(px, k),
                        _pad: [0.0; 56],
                    });
                }
            }
        }
        if passes.is_empty() {
            passes.push(PassUniform::zeroed());
        }
        let bytes: &[u8] = bytemuck::cast_slice(&passes);
        if self
            .pass_buf
            .as_ref()
            .is_none_or(|(b, _)| b.size() < bytes.len() as u64)
        {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("veka pyramid: passs"),
                size: (bytes.len() as u64).next_power_of_two().max(PASS_STRIDE * 16),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("veka pyramid: passs"),
                layout: &self.pass_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buf,
                        offset: 0,
                        size: wgpu::BufferSize::new(PASS_STRIDE),
                    }),
                }],
            });
            self.pass_buf = Some((buf, bg));
        }
        queue.write_buffer(&self.pass_buf.as_ref().expect("passes").0, 0, bytes);
    }

    /// Before the captures of a frame: `picture` lies behind what is drawn in `drawn`.
    pub fn under<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        drawn: &wgpu::TextureView,
        picture: &Picture<'a>,
    ) -> Under<'a> {
        let format = self.format;
        let behind = self.behind.get_or_insert_with(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("veka behind"),
                source: wgpu::ShaderSource::Wgsl(include_str!("behind.wgsl").into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("veka behind"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("veka behind"),
                bind_group_layouts: &[Some(&self.tex_layout), Some(picture.layout), Some(&layout)],
                immediate_size: 0,
            });
            let pipeline =
                crate::painter::pipeline(device, &module, &pl, "behind_vs", "behind_fs", &[], format, None);
            BehindPipeline {
                pipeline: pipeline.get(),
                layout,
                uniform: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("veka behind"),
                    size: 48,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            }
        });
        let how = [f32::from(u8::from(picture.srgb_bytes)), 0.0, 0.0, 0.0];
        queue.write_buffer(
            &behind.uniform,
            0,
            bytemuck::cast_slice(&[picture.rect, how, picture.around]),
        );
        Under {
            drawn: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("veka behind: drawn"),
                layout: &self.tex_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(drawn),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            }),
            picture: picture.bind_group,
            place: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("veka behind: place"),
                layout: &behind.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: behind.uniform.as_entire_binding(),
                }],
            }),
        }
    }

    /// Copies the area of the capture `index` from `source` and computes its blurred levels.
    pub fn capture(
        &self,
        enc: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        captures: &[Capture],
        index: usize,
        under: Option<&Under<'_>>,
    ) {
        let (Some(p), Some((_, pass_bg))) = (&self.pyramid, &self.pass_buf) else {
            return;
        };
        let c = &captures[index];
        let (w, h) = p.size;
        let px = c.pixels(w, h);
        if px[2] <= px[0] || px[3] <= px[1] {
            return;
        }
        if let (Some(under), Some(behind)) = (under, &self.behind) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("veka behind"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &p.levels[0].1,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&behind.pipeline);
            pass.set_bind_group(0, &under.drawn, &[]);
            pass.set_bind_group(1, under.picture, &[]);
            pass.set_bind_group(2, &under.place, &[]);
            pass.set_scissor_rect(px[0], px[1], px[2] - px[0], px[3] - px[1]);
            pass.draw(0..3, 0..1);
        } else {
            enc.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: source,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: px[0],
                        y: px[1],
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &p.levels[0].0,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: px[0],
                        y: px[1],
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: px[2] - px[0],
                    height: px[3] - px[1],
                    depth_or_array_layers: 1,
                },
            );
        }
        let mut pass_index = self.pass_base[index];
        let n = c.levels as usize;
        let mut run = |enc: &mut wgpu::CommandEncoder,
                       pipeline: &wgpu::RenderPipeline,
                       target: &wgpu::TextureView,
                       src_bg: &wgpu::BindGroup,
                       k: usize| {
            let b = level_bounds(px, k);
            // A margin of one texel: the next level reads the edges too.
            let x0 = (b[0] as u32).saturating_sub(1);
            let y0 = (b[1] as u32).saturating_sub(1);
            let (lw, lh) = (w.div_ceil(1 << k).max(1), h.div_ceil(1 << k).max(1));
            let x1 = (b[2] as u32 + 1).min(lw);
            let y1 = (b[3] as u32 + 1).min(lh);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("veka pyramide"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, src_bg, &[]);
            pass.set_bind_group(1, pass_bg, &[pass_index * PASS_STRIDE as u32]);
            pass.set_scissor_rect(x0, y0, x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
            pass.draw(0..3, 0..1);
            pass_index += 1;
        };
        for k in 1..=n {
            run(enc, &self.down_pipeline, &p.levels[k].1, &p.level_bg[k - 1], k);
        }
        for k in 1..=n {
            run(enc, &self.gauss_pipeline, &p.temps[k].1, &p.level_bg[k], k);
            run(enc, &self.gauss_pipeline, &p.levels[k].1, &p.temp_bg[k], k);
        }
    }

    /// Sends the shapes of the glasses of the frame.
    pub fn upload_shapes(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shapes: &[GlassShapeGpu]) {
        if shapes.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(shapes);
        if self
            .shapes
            .as_ref()
            .is_none_or(|(b, _)| b.size() < bytes.len() as u64)
        {
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("veka glass: shapes"),
                size: (bytes.len() as u64).next_power_of_two().max(1024),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("veka glass: shapes"),
                layout: &self.shapes_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                }],
            });
            self.shapes = Some((buf, bg));
        }
        queue.write_buffer(&self.shapes.as_ref().expect("formes").0, 0, bytes);
    }

    pub fn shapes_bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.shapes.as_ref().map(|(_, bg)| bg)
    }

    /// The sharp level of the pyramid (the copy of the captured area).
    pub fn level0_view(&self) -> Option<&wgpu::TextureView> {
        self.pyramid.as_ref().map(|p| &p.levels[0].1)
    }

    pub fn effect_bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.pyramid.as_ref().map(|p| &p.effect_bg)
    }
}

fn level_size(w: u32, h: u32, k: usize) -> [f32; 2] {
    [w.div_ceil(1 << k).max(1) as f32, h.div_ceil(1 << k).max(1) as f32]
}

/// The area `px` (pixels) at level `k`, in whole texels.
fn level_bounds(px: [u32; 4], k: usize) -> [f32; 4] {
    let f = (1u32 << k) as f32;
    [
        (px[0] as f32 / f).floor(),
        (px[1] as f32 / f).floor(),
        (px[2] as f32 / f).ceil(),
        (px[3] as f32 / f).ceil(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_the_radius() {
        assert_eq!(blur_level(0.0), 0.0);
        assert!((blur_level(SIGMA_PER_LEVEL * 2.0) - 1.0).abs() < 1e-4);
        assert!((blur_level(SIGMA_PER_LEVEL * 8.0) - 3.0).abs() < 1e-4);
        assert_eq!(blur_level(1e6), (LEVELS - 1) as f32);
        // Continuous (animatable) around the threshold.
        let a = blur_level(SIGMA_PER_LEVEL - 1e-3);
        let b = blur_level(SIGMA_PER_LEVEL + 1e-3);
        assert!((a - b).abs() < 0.01, "{a} {b}");
    }

    #[test]
    fn bounds_cover_the_region() {
        assert_eq!(level_bounds([3, 5, 17, 9], 2), [0.0, 1.0, 5.0, 3.0]);
    }
}
