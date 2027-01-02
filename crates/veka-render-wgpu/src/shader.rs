//! The app's shaders (`ShaderEffect`): the view is drawn in a layer, like a group, then the WGSL function
//! draws the layer on what is behind it. A backdrop shader (`BackdropShaderEffect`) has no layer: it reads what
//! is behind the view.

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use veka_graphics::{MAX_SHADER_ARGS, Shader, ShaderArg, ShaderEffect, ShaderKind, report_shader_error};

/// What the generated code reads.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct ShaderUniforms {
    /// The target, in pixels.
    pub viewport: [f32; 2],
    /// The view's top left corner, in pixels.
    pub origin: [f32; 2],
    /// The area drawn, in pixels: min.xy, max.xy.
    pub rect: [f32; 4],
    /// The view, in points.
    pub size: [f32; 2],
    pub scale: f32,
    pub opacity: f32,
    pub args: [[f32; 4]; MAX_SHADER_ARGS],
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    source: Arc<str>,
    function: Arc<str>,
    /// `None`: a backdrop shader.
    kind: Option<ShaderKind>,
    /// The types of the arguments.
    types: Vec<u8>,
}

/// One effect to draw this frame.
pub(crate) struct ShaderDraw {
    pub pipeline: wgpu::RenderPipeline,
    pub uniforms: ShaderUniforms,
    /// The layer it reads.
    pub layer: usize,
}

pub(crate) struct Shaders {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// `Err`: why it does not compile.
    pipelines: HashMap<Key, Result<wgpu::RenderPipeline, String>>,
}

fn types(args: &[ShaderArg]) -> Vec<u8> {
    args.iter()
        .map(|a| match a {
            ShaderArg::Float(_) => 1,
            ShaderArg::Float2(..) => 2,
            ShaderArg::Color(_) => 4,
        })
        .collect()
}

pub(crate) fn arg_values(args: &[ShaderArg]) -> [[f32; 4]; MAX_SHADER_ARGS] {
    let mut out = [[0.0; 4]; MAX_SHADER_ARGS];
    for (slot, a) in out.iter_mut().zip(args) {
        *slot = match *a {
            ShaderArg::Float(v) => [v, 0.0, 0.0, 0.0],
            ShaderArg::Float2(x, y) => [x, y, 0.0, 0.0],
            ShaderArg::Color(c) => c.to_linear_premultiplied(),
        };
    }
    out
}

const _: () = assert!(MAX_SHADER_ARGS == 8, "PRELUDE declares 8 arguments");

/// What the app's code may use. It comes after the app's source, so that the errors name its lines.
const PRELUDE: &str = r#"
struct VekaShader {
    viewport: vec2f,
    origin: vec2f,
    rect: vec4f,
    size: vec2f,
    scale: f32,
    opacity: f32,
    args: array<vec4f, 8>,
};

@group(0) @binding(0) var veka_layer: texture_2d<f32>;
@group(0) @binding(1) var veka_sampler: sampler;
@group(0) @binding(2) var<uniform> veka: VekaShader;

fn view_size() -> vec2f { return veka.size; }

fn layer(position: vec2f) -> vec4f {
    let uv = (veka.origin + position * veka.scale) / veka.viewport;
    return textureSampleLevel(veka_layer, veka_sampler, uv, 0.0);
}
"#;

/// The code of a backdrop shader, without the app's source.
fn backdrop_prelude() -> String {
    format!(
        "const VEKA_SIGMA = {:?};\n{}\n{}",
        crate::backdrop::SIGMA_PER_LEVEL,
        include_str!("backdrop_common.wgsl"),
        include_str!("backdrop_shader.wgsl")
    )
}

/// The app's source and what calls it.
fn module(key: &Key) -> String {
    let mut args = String::new();
    for (i, t) in key.types.iter().enumerate() {
        let swizzle = match t {
            1 => ".x",
            2 => ".xy",
            _ => "",
        };
        let _ = match key.kind {
            Some(_) => write!(args, ", veka.args[{i}]{swizzle}"),
            None => write!(args, ", veka_arg({i}u){swizzle}"),
        };
    }
    let f = &key.function;
    let Some(kind) = key.kind else {
        let source = &key.source;
        let prelude = backdrop_prelude();
        // The arguments follow the shapes, three to a record.
        return format!(
            r#"{source}
{prelude}
fn veka_arg(i: u32) -> vec4f {{
    let r = veka_surface_shapes[u32(veka_in.extra.z + veka_in.extra.w + 0.5) + i / 3u];
    switch i % 3u {{
        case 0u: {{ return r.rect; }}
        case 1u: {{ return r.radii; }}
        default: {{ return r.kind; }}
    }}
}}

@fragment
fn veka_fs(i: VekaBackdropOut) -> @location(0) vec4f {{
    veka_in = i;
    return {f}(i.position{args}) * i.settings.z * veka_clip_coverage(i.pos.xy);
}}
"#
        );
    };
    let call = match kind {
        ShaderKind::Color | ShaderKind::Layer => format!("{f}(position, layer(position){args})"),
        ShaderKind::Distortion => format!("layer({f}(position{args}))"),
    };
    let source = &key.source;
    format!(
        r#"{source}
{PRELUDE}
@vertex
fn veka_vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {{
    var c = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    let n = mix(veka.rect.xy, veka.rect.zw, c[vi]) / veka.viewport * 2.0 - 1.0;
    return vec4f(n.x, -n.y, 0.0, 1.0);
}}

@fragment
fn veka_fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {{
    let position = (pos.xy - veka.origin) / veka.scale;
    return {call} * veka.opacity;
}}
"#
    )
}

/// Parses and checks the module: the message names the line of the app's source.
fn check(source: &str) -> Result<(), String> {
    let parsed = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&parsed)
    .map_err(|e| e.emit_to_string(source))?;
    Ok(())
}

impl Shaders {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("veka shaders"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(
                    2,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("veka shaders"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            format,
            layout,
            sampler,
            pipelines: HashMap::new(),
        }
    }

    /// The pipeline of `effect`; `None` when its source does not compile (reported).
    pub fn pipeline(&mut self, device: &wgpu::Device, effect: &ShaderEffect) -> Option<wgpu::RenderPipeline> {
        self.compiled(device, &effect.shader, Some(effect.kind), None)
    }

    /// The pipeline of a backdrop shader, which reads what `layout` binds (`Backdrop::surface_layout`).
    pub fn backdrop_pipeline(
        &mut self,
        device: &wgpu::Device,
        shader: &Shader,
        layout: &wgpu::PipelineLayout,
    ) -> Option<wgpu::RenderPipeline> {
        self.compiled(device, shader, None, Some(layout))
    }

    fn compiled(
        &mut self,
        device: &wgpu::Device,
        shader: &Shader,
        kind: Option<ShaderKind>,
        backdrop: Option<&wgpu::PipelineLayout>,
    ) -> Option<wgpu::RenderPipeline> {
        let key = Key {
            source: shader.source.clone(),
            function: shader.function.clone(),
            kind,
            types: types(&shader.args),
        };
        if let Some(p) = self.pipelines.get(&key) {
            return p.as_ref().map_err(|e| report_shader_error(e)).ok().cloned();
        }
        // A source rewritten again and again (hot reload) must not keep its old pipelines for good.
        if self.pipelines.len() >= 64 {
            self.pipelines.clear();
        }
        let built = self.build(device, &key, backdrop).map_err(|e| {
            let message = format!("shader `{}`: {e}", key.function);
            eprintln!("veka: {message}");
            report_shader_error(&message);
            message
        });
        let pipeline = built.as_ref().ok().cloned();
        self.pipelines.insert(key, built);
        pipeline
    }

    fn build(
        &self,
        device: &wgpu::Device,
        key: &Key,
        backdrop: Option<&wgpu::PipelineLayout>,
    ) -> Result<wgpu::RenderPipeline, String> {
        if key.types.len() > MAX_SHADER_ARGS {
            return Err(format!("at most {MAX_SHADER_ARGS} arguments"));
        }
        let name_ok =
            !key.function.is_empty() && key.function.chars().all(|c| c.is_alphanumeric() || c == '_');
        if !name_ok {
            return Err("not a function name".to_owned());
        }
        // The app's source alone first, for its own errors; then with the call.
        let prelude = match key.kind {
            Some(_) => PRELUDE.to_owned(),
            None => backdrop_prelude(),
        };
        check(&format!("{}\n{prelude}", key.source))?;
        let source = module(key);
        check(&source).map_err(|e| format!("the arguments or the result do not match the function\n{e}"))?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("veka shader"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let own;
        let (layout, instances) = match backdrop {
            Some(layout) => (
                layout,
                vec![Some(crate::backdrop::BackdropShaderInstance::layout())],
            ),
            None => {
                own = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("veka shader"),
                    bind_group_layouts: &[Some(&self.layout)],
                    immediate_size: 0,
                });
                (&own, Vec::new())
            }
        };
        Ok(crate::painter::pipeline(
            device,
            &module,
            layout,
            "veka_vs",
            "veka_fs",
            &instances,
            self.format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        )
        .get())
    }

    pub fn bind_group(
        &self,
        device: &wgpu::Device,
        layer: &wgpu::TextureView,
        uniforms: &ShaderUniforms,
    ) -> wgpu::BindGroup {
        use wgpu::util::DeviceExt;
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("veka shader"),
            contents: bytemuck::bytes_of(uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("veka shader"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(layer),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
            ],
        })
    }
}
