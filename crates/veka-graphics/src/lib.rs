//! # Veka Graphics
//!
//! Formes analytiques (SDF), peintures et **liste de dessin**.
//!
//! La liste de dessin est ce que le cœur de Veka produit à chaque image. Elle ne contient que des
//! données : n'importe quel renderer (wgpu, Unreal, Unity…) peut la dessiner.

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
    BackdropEffect, Behind, BlurEffect, DrawCommand, DrawList, FontId, FontRef, GlassEffect, GlassShape,
    Glyph, GlyphRun, ImageFilter, MAX_GLASS_SHAPES, Segment,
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
