//! # Veka Render
//!
//! The contract of a renderer: draw a [`DrawList`]. The first renderer is `veka-render-wgpu`; Unreal and
//! Unity will have their own, which will read the same list.

use std::fmt;

pub use veka_graphics::DrawList;

/// Size of the target in physical pixels and display scale (logical points → pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInfo {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

/// Rendering error.
#[derive(Debug)]
pub enum RenderError {
    /// The target was lost (window closed, surface to configure again): the frame is skipped.
    Lost,
    /// No usable GPU.
    NoAdapter(String),
    Other(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::Lost => f.write_str("cible de rendu perdue"),
            RenderError::NoAdapter(e) => write!(f, "no usable GPU: {e}"),
            RenderError::Other(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for RenderError {}

/// A renderer: draws a draw list in its target.
pub trait Renderer {
    /// Adapts the target to a new size.
    fn resize(&mut self, frame: FrameInfo);

    /// Draws `list` and presents the frame.
    fn render(&mut self, list: &DrawList) -> Result<(), RenderError>;
}
