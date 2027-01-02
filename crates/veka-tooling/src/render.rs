use std::fmt;
use veka_foundation::{ColorScheme, Instant, Size};
use veka_lang::{Program, Val};
use veka_render::FrameInfo;
use veka_render_wgpu::{Gpu, render_to_rgba};
use veka_ui::Surface;

/// The value of a `@Param` given to the view.
#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Bool(bool),
    Number(f64),
    Text(String),
}

impl ParamValue {
    fn to_val(&self) -> Val {
        match self {
            Self::Bool(b) => Val::Bool(*b),
            Self::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => Val::Int(*n as i64),
            Self::Number(n) => Val::Float(*n),
            Self::Text(t) => Val::Str(t.as_str().into()),
        }
    }
}

/// Settings of the preview.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    /// Size in logical points.
    pub width: u32,
    pub height: u32,
    /// Display scale (2.0 for a Retina screen).
    pub scale: f32,
    pub dark: bool,
    /// Time of the animation, in seconds since the view appeared.
    pub time: f64,
    pub params: Vec<(String, ParamValue)>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 800,
            height: 600,
            scale: 1.0,
            dark: false,
            time: 0.0,
            params: Vec::new(),
        }
    }
}

/// Why a preview could not be made.
#[derive(Debug)]
pub enum RenderError {
    /// The file has errors (the details are in [`check`](crate::check)).
    Invalid(Vec<crate::Problem>),
    /// The view asked for does not exist in the file.
    UnknownView {
        name: String,
        available: Vec<String>,
    },
    /// Zero or too large size.
    BadSize(String),
    /// No GPU (not even a software one) on this machine.
    NoGpu(String),
    Png(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(p) => {
                write!(f, "the file has {} error(s):", p.len())?;
                for x in p {
                    write!(f, " [{}:{} {}]", x.line, x.col, x.message)?;
                }
                Ok(())
            }
            Self::UnknownView { name, available } => {
                write!(
                    f,
                    "the view `{name}` does not exist (views: {})",
                    available.join(", ")
                )
            }
            Self::BadSize(m) => write!(f, "{m}"),
            Self::NoGpu(m) => write!(f, "no GPU for drawing: {m}"),
            Self::Png(m) => write!(f, "PNG encoding: {m}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Draws the view `view` of the `.vk` file without a window: 8-bit RGBA image (sRGB), row by row, of `width ×
/// scale` by `height × scale` pixels.
pub fn render_rgba(
    source: &str,
    loader: impl Fn(&str) -> Result<String, String> + 'static,
    view: &str,
    options: &RenderOptions,
) -> Result<(u32, u32, Vec<u8>), RenderError> {
    let (w, h) = (
        (options.width as f32 * options.scale).round() as u32,
        (options.height as f32 * options.scale).round() as u32,
    );
    if options.width == 0
        || options.height == 0
        || options.scale.is_nan()
        || options.scale <= 0.0
        || w > 8192
        || h > 8192
    {
        return Err(RenderError::BadSize(
            "a size between 1 and 8192 pixels and a positive scale are expected".into(),
        ));
    }
    let program = Program::with_loader(source, veka_charts::schema::schema(), loader);
    let problems: Vec<_> = program
        .errors()
        .into_iter()
        .map(|d| crate::Problem {
            severity: if d.is_error() {
                crate::Severity::Error
            } else {
                crate::Severity::Warning
            },
            line: d.span.line,
            col: d.span.col,
            message: d.message,
        })
        .collect();
    if problems.iter().any(|p| p.severity == crate::Severity::Error) {
        return Err(RenderError::Invalid(problems));
    }
    let names = program.view_names();
    if !names.iter().any(|n| n == view) {
        return Err(RenderError::UnknownView {
            name: view.to_string(),
            available: names,
        });
    }
    let element = program.view_with_params(view, options.params.iter().map(|(k, v)| (k.clone(), v.to_val())));
    let gpu = Gpu::headless().map_err(|e| RenderError::NoGpu(format!("{e:?}")))?;
    let mut surface = Surface::new(element);
    surface.set_system_appearance(
        if options.dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        },
        None,
    );
    surface.resize(
        Size::new(options.width as f32, options.height as f32),
        options.scale,
    );
    surface.frame_at(Instant::from_nanos(0));
    let list = surface
        .frame_at(Instant::from_nanos((options.time.max(0.0) * 1e9) as u64))
        .clone();
    let rgba = render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: w,
            height: h,
            scale: options.scale,
        },
    );
    Ok((w, h, rgba))
}

/// As [`render_rgba`], encoded as a PNG.
pub fn render_png(
    source: &str,
    loader: impl Fn(&str) -> Result<String, String> + 'static,
    view: &str,
    options: &RenderOptions,
) -> Result<Vec<u8>, RenderError> {
    let (w, h, rgba) = render_rgba(source, loader, view, options)?;
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut wr| wr.write_image_data(&rgba))
        .map_err(|e| RenderError::Png(e.to_string()))?;
    Ok(out)
}
