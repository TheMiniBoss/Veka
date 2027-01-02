//! # Veka Graphics
//!
//! Analytic shapes (SDF), paints and **draw list**.
//!
//! The draw list is what the core of Veka produces at each frame. It only holds data: any renderer (wgpu,
//! Unreal, Unity…) can draw it.

mod blend;
mod draw_list;
mod image;
mod material;
mod paint;
mod path;
mod shader;
mod shape;
mod tessellate;

pub use blend::{BlendMode, composite};
pub use draw_list::{
    BackdropEffect, BackdropShaderEffect, Behind, BlurEffect, DrawCommand, DrawList, FontId, FontRef, Glyph,
    GlyphRun, ImageFilter, MAX_SURFACE_SHAPES, Segment, SurfaceShape,
};
pub use image::Image;
pub use material::{
    AbstractWavesMaterial, ChromaFocus, MaterialEffect, MaterialKind, WaveField, WavesTuning,
};
pub use paint::Paint;
pub use path::{FillRule, LineCap, LineJoin, Path, PathEl, StrokeStyle};
pub use shader::{
    MAX_SHADER_ARGS, Shader, ShaderArg, ShaderEffect, ShaderKind, report_shader_error, take_shader_errors,
};
pub use shape::{CornerRadii, Shape};
pub use tessellate::{PathMesh, PathVertex, StrokeMesh, fill_mesh, stroke_mesh};
pub use veka_foundation as foundation;
