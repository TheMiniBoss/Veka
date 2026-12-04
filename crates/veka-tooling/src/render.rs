use std::fmt;
use veka_foundation::{ColorScheme, Instant, Size};
use veka_lang::{Program, Val};
use veka_render::FrameInfo;
use veka_render_wgpu::{Gpu, render_to_rgba};
use veka_ui::Surface;
use veka_ui::schema::Schema;

/// La valeur d'un `@Param` donné à la vue.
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

/// Réglages de l'aperçu.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    /// Taille en points logiques.
    pub width: u32,
    pub height: u32,
    /// Échelle d'affichage (2.0 pour un écran Retina).
    pub scale: f32,
    pub dark: bool,
    /// Instant de l'animation, en secondes depuis l'affichage de la vue.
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

/// Pourquoi un aperçu n'a pas pu être produit.
#[derive(Debug)]
pub enum RenderError {
    /// Le fichier a des erreurs (le détail est dans [`check`](crate::check)).
    Invalid(Vec<crate::Problem>),
    /// La vue demandée n'existe pas dans le fichier.
    UnknownView {
        name: String,
        available: Vec<String>,
    },
    /// Taille nulle ou trop grande.
    BadSize(String),
    /// Pas de GPU (ni logiciel) sur cette machine.
    NoGpu(String),
    Png(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(p) => {
                write!(f, "le fichier a {} erreur(s) :", p.len())?;
                for x in p {
                    write!(f, " [{}:{} {}]", x.line, x.col, x.message)?;
                }
                Ok(())
            }
            Self::UnknownView { name, available } => {
                write!(
                    f,
                    "la vue `{name}` n'existe pas (vues : {})",
                    available.join(", ")
                )
            }
            Self::BadSize(m) => write!(f, "{m}"),
            Self::NoGpu(m) => write!(f, "pas de GPU pour le rendu : {m}"),
            Self::Png(m) => write!(f, "encodage PNG : {m}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Dessine la vue `view` du fichier `.vk` hors fenêtre : image RGBA 8 bits (sRGB), ligne par ligne,
/// de `width × scale` sur `height × scale` pixels.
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
            "taille attendue entre 1 et 8192 pixels, échelle positive".into(),
        ));
    }
    let program = Program::with_loader(source, Schema::builtin(), loader);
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

/// Comme [`render_rgba`], encodé en PNG.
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
