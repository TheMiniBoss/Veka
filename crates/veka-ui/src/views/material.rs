//! Veka Material System: graphic materials placed behind a view (`.material`, `.material_group`).
//!
//! A material reads what is drawn behind the view and transforms it with its own shader. The list of
//! materials is closed ([`Material`]); each one shares capture, shapes, fusion and groups with the backdrop shaders.

use std::cell::Cell;
use veka_colora::{Paint, Token};
use veka_foundation::{Color, ColorScheme, Insets, Point, Rect, Transform2D};

use veka_graphics::{
    AbstractWavesMaterial, BackdropEffect, ChromaFocus, DrawCommand, MAX_SURFACE_SHAPES, MaterialEffect,
    MaterialKind, Shape, WavesTuning,
};

use super::gestures::GesturePriority;
use super::jelly::PressDrop;
use super::material_motion;
use super::waves_controls::grown;
use crate::element::Element;
use crate::env::{BackdropQuality, Environment};
use crate::primitive::{EventCx, EventResult, PaintCx, PointerEvent, Primitive, TickResult};

/// A material of the Veka Material System.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Material {
    /// A translucent, refractive, undulating matter (reference: the Flow 6.0 prototype).
    AbstractWaves(AbstractWaves),
}

impl Material {
    /// Abstract Waves with the prototype's settings.
    pub fn abstract_waves() -> AbstractWaves {
        AbstractWaves::default()
    }

    /// The matter of a panel (`.material(.panel)`): a sidebar, a card, a menu, a sheet, the capsule of a toolbar.
    /// Every surface that holds text starts from it, so that all look the same. Neutral and still at rest, so a
    /// window showing it draws no new frame. Its folds hardly bend what is behind, and are few, broad and barely
    /// seen, so that a panel stays calm under small text. Its edge refracts no farther than a panel's margin
    /// ([`super::PANEL_MARGIN`]): past it, it would bring in fragments of what is beside, such as the title above a
    /// card or the line under a toolbar. A press dents it.
    pub fn panel() -> AbstractWaves {
        let waves = AbstractWaves::default();
        let (amplitude, wave_size) = (waves.amplitude * 0.22, waves.wave_size * 3.0);
        let highlight = waves.highlight * 0.4;
        let waves = AbstractWaves {
            light_boost: 2.4,
            legible: 1.0,
            ..waves
        };
        waves
            .amplitude(amplitude)
            .chroma(Chroma::Monochrome)
            .speed(0.0)
            .wave_size(wave_size)
            .highlight(highlight)
            .refraction(2.2)
            .dispersion(2.4)
            .tuning(WavesTuning {
                fiber_height: 0.0,
                fold_light: 0.18,
                // The shader takes the edge up to 1.55 times this far, and splits its colors by a tenth of that.
                edge_refraction: super::PANEL_MARGIN / (1.55 * 1.1) - 0.1,
                ..WavesTuning::default()
            })
    }

    /// A blurred material (`.material(.regular)`), as SwiftUI's: the matter of the menus, for any view. Neutral and
    /// still: its waves are seen only by how they bend what is behind, which it blurs. The thicker, the more it blurs
    /// and covers. Text in the foreground color reads on it over any content. A theme changes a level with its
    /// `material.*` metrics.
    pub fn level(thickness: crate::Thickness) -> AbstractWaves {
        let (panel, waves) = (Material::panel(), AbstractWaves::default());
        let cover = thickness.fallback();
        AbstractWaves {
            amplitude: waves.amplitude,
            wave_size: waves.wave_size,
            // Under the blur, a gentler bend would not be seen.
            refraction: waves.refraction * 2.2,
            dispersion: waves.dispersion,
            intensity: 0.45,
            highlight: 0.6,
            light_boost: 1.0,
            blur: level_blur(cover),
            level: Some(thickness),
            tuning: WavesTuning {
                fold_light: 0.0,
                veil: cover,
                edge_refraction: panel.tuning.edge_refraction,
                ..waves.tuning
            },
            ..panel
        }
    }

    /// [`Material::level`]: the clearest, for a few words over a picture.
    pub fn ultra_thin() -> AbstractWaves {
        Material::level(crate::Thickness::UltraThin)
    }

    /// [`Material::level`]: mostly clear.
    pub fn thin() -> AbstractWaves {
        Material::level(crate::Thickness::Thin)
    }

    /// [`Material::level`]: the one to start with.
    pub fn regular() -> AbstractWaves {
        Material::level(crate::Thickness::Regular)
    }

    /// [`Material::level`]: mostly opaque.
    pub fn thick() -> AbstractWaves {
        Material::level(crate::Thickness::Thick)
    }

    /// [`Material::level`]: the most opaque, for longer text.
    pub fn ultra_thick() -> AbstractWaves {
        Material::level(crate::Thickness::UltraThick)
    }

    /// [`Material::panel`] for the views that lay it themselves: in a vivid subtree, softly colored.
    pub(crate) fn panel_in(env: &Environment) -> AbstractWaves {
        AbstractWaves {
            touched: soft_color(env),
            ..Material::panel()
        }
    }

    /// Still, neutral matter: what Veka lays under sidebars, cards and capsules ([`Material::panel`]).
    fn is_panel(&self) -> bool {
        match self {
            Material::AbstractWaves(w) => w.speed == 0.0 && w.chroma == Chroma::Monochrome,
        }
    }

    pub(super) fn shape(&self) -> Shape {
        match self {
            Material::AbstractWaves(w) => w
                .shape
                .unwrap_or(Shape::RoundedRectangle(veka_graphics::CornerRadii::all(16.0))),
        }
    }

    /// The renderer's settings, colors resolved in `env`; `focus`: the focus color's easing.
    fn effect(&self, env: &Environment, focus: Option<ChromaFocus>) -> MaterialEffect {
        let low = env.backdrop_quality == BackdropQuality::Low;
        match self {
            Material::AbstractWaves(w) => {
                let mut m = w.settings(env);
                if w.chroma == Chroma::Focus {
                    m.focus = focus;
                }
                let mut e = MaterialEffect::new(MaterialKind::AbstractWaves(m));
                e.low_quality = low;
                e
            }
        }
    }

    /// Without transparency: a solid tone.
    fn fallback(&self, env: &Environment) -> Color {
        let base = env.resolve(&Paint::from(Token::WindowBackground)).average();
        match self {
            // A blurred material has no color of its own.
            Material::AbstractWaves(w) if w.level.is_some() => {
                let text = env.resolve(&Paint::from(Token::Foreground)).average();
                base.mix(Color { a: 1.0, ..text }, 0.06)
            }
            Material::AbstractWaves(w) => base.mix(w.resolve_spectrum(env)[1], 0.12),
        }
    }

    /// The field moves: the host must draw new frames.
    /// Notes in `waves` how this material moves on its own. At rest it only flows, and stops in a window that is
    /// not in front; at work, or faster than usual, it takes every frame.
    fn note_motion(&self, env: &Environment, waves: &mut veka_graphics::WaveField) {
        let Material::AbstractWaves(w) = self;
        if env.reduces_motion() {
            return;
        }
        let moves = w.speed > 0.0 && env.window.active;
        waves.animated |= env.working || (moves && w.speed > CALM_SPEED);
        waves.flowing |= moves;
    }

    fn animatable(&self) -> veka_anima::AnimatableData {
        let mut d = veka_anima::AnimatableData::new();
        match self {
            Material::AbstractWaves(w) => {
                d.push(w.amplitude)
                    .push(w.wave_size)
                    .push(w.speed)
                    .push(w.intensity)
                    .push(w.refraction)
                    .push(w.dispersion)
                    .push(w.highlight)
                    .push(w.magnification)
                    .push(w.blur)
                    .push(w.opacity);
            }
        }
        d
    }

    fn with_animatable(&self, data: &veka_anima::AnimatableData) -> Material {
        let mut r = data.reader();
        match self {
            Material::AbstractWaves(w) => Material::AbstractWaves(AbstractWaves {
                amplitude: r.f32(),
                wave_size: r.f32(),
                speed: r.f32(),
                intensity: r.f32(),
                refraction: r.f32(),
                dispersion: r.f32(),
                highlight: r.f32(),
                magnification: r.f32(),
                blur: r.f32(),
                opacity: r.f32(),
                ..w.clone()
            }),
        }
    }
}

impl From<AbstractWaves> for Material {
    fn from(w: AbstractWaves) -> Self {
        Material::AbstractWaves(w)
    }
}

/// Up to this speed, waves at rest look the same with fewer frames. The default speed (1.571) is under it.
const CALM_SPEED: f32 = 2.0;

/// The blur of a blurred material that covers `cover` (0 to 1) of what is behind, in points. Even the clearest hides
/// the shape of letters.
fn level_blur(cover: f32) -> f32 {
    2.5 + 17.5 * cover
}

/// How colored a large surface (a panel, a menu, a sheet) is at rest: only in a vivid subtree, and softly.
pub(crate) fn soft_color(env: &Environment) -> f32 {
    if env.vibrance == crate::env::Vibrance::Vivid {
        0.45
    } else {
        0.0
    }
}

/// When an Abstract Waves surface takes the colors of its spectrum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chroma {
    /// Always colored.
    #[default]
    Always,
    /// Neutral at rest; colored while the surface or a child has the keyboard focus, or after a press
    /// inside it. The color eases in and out.
    Focus,
    /// Always neutral: waves, refraction and light stay.
    Monochrome,
}

impl Chroma {
    pub const NAMES: [&'static str; 3] = ["always", "focus", "monochrome"];

    pub fn from_name(name: &str) -> Option<Chroma> {
        Some(match name {
            "always" => Chroma::Always,
            "focus" => Chroma::Focus,
            "monochrome" => Chroma::Monochrome,
            _ => return None,
        })
    }
}

/// The palettes of Abstract Waves: Veka's (the default), the app's accent, and the prototype's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavesPalette {
    /// The gradient of the Veka logo (blue, light blue, cyan), as on the website. The default.
    Veka,
    /// Built around the app's accent ([`spectrum_from_accent`]).
    Accent,
    /// The Flow 6.0 prototype's palette (pink, purple, blue).
    Original,
    Amethyst,
    Ocean,
    Aurora,
    Sunset,
    Silver,
}

impl WavesPalette {
    pub const NAMES: [&'static str; 8] = [
        "veka", "accent", "original", "amethyst", "ocean", "aurora", "sunset", "silver",
    ];

    pub fn from_name(name: &str) -> Option<WavesPalette> {
        Some(match name {
            "veka" => WavesPalette::Veka,
            "accent" => WavesPalette::Accent,
            "original" => WavesPalette::Original,
            "amethyst" => WavesPalette::Amethyst,
            "ocean" => WavesPalette::Ocean,
            "aurora" => WavesPalette::Aurora,
            "sunset" => WavesPalette::Sunset,
            "silver" => WavesPalette::Silver,
            _ => return None,
        })
    }

    /// The three colors. [`WavesPalette::Accent`] depends on the environment: Veka's colors here.
    pub fn colors(self) -> [Color; 3] {
        let hex = match self {
            WavesPalette::Veka | WavesPalette::Accent => [0x0a78ff, 0x12b4ff, 0x00f0d0],
            WavesPalette::Original => [0xff3276, 0xb34bdd, 0x526dff],
            WavesPalette::Amethyst => [0xe4b7ff, 0xa88af4, 0x6673ff],
            WavesPalette::Ocean => [0x2dded1, 0x30a6fa, 0x756bff],
            WavesPalette::Aurora => [0xb8ee68, 0x32dcb3, 0x3399ff],
            WavesPalette::Sunset => [0xffc46d, 0xf87972, 0xd34bd6],
            WavesPalette::Silver => [0xe2e2e8, 0xaaaab8, 0x858598],
        };
        hex.map(Color::hex)
    }
}

/// The three colors of a spectrum around `accent`: the historical palette's spread (lightness, chroma and
/// hue offsets in OkLch, measured around its middle color), moved onto the accent. The original accent
/// (#B34BDD) gives the original palette back. Around a yellow or an orange the hues are closer together:
/// the same spread would turn a yellow app green.
pub fn spectrum_from_accent(accent: Color) -> [Color; 3] {
    use veka_colora::{ColorSpace, from_space, to_space};
    let accent = Color { a: 1.0, ..accent };
    let o = WavesPalette::Original
        .colors()
        .map(|c| to_space(c, ColorSpace::OkLch));
    let a = to_space(accent, ColorSpace::OkLch);
    // 1 away from the warm hues, down to 0.2 around yellow (92°).
    let from_yellow = (a[2] - 92.0 + 180.0).rem_euclid(360.0) - 180.0;
    let t = ((from_yellow.abs() - 25.0) / 40.0).clamp(0.0, 1.0);
    let spread = 0.2 + 0.8 * t * t * (3.0 - 2.0 * t);
    let around = |k: usize| {
        let l = (a[0] + o[k][0] - o[1][0]).clamp(0.0, 1.0);
        let c = a[1] * o[k][1] / o[1][1].max(1e-4);
        let apart = (o[k][2] - o[1][2] + 180.0).rem_euclid(360.0) - 180.0;
        let h = (a[2] + apart * spread).rem_euclid(360.0);
        let c = from_space([l, c, h, 1.0], ColorSpace::OkLch);
        Color {
            r: c.r.clamp(0.0, 1.0),
            g: c.g.clamp(0.0, 1.0),
            b: c.b.clamp(0.0, 1.0),
            a: 1.0,
        }
    };
    [around(0), accent, around(2)]
}

/// The start, middle and end of a resolved gradient paint.
fn gradient_colors(p: &Paint) -> Option<[Color; 3]> {
    let g = match p {
        Paint::Linear(g) => &g.gradient,
        Paint::Radial(g) => &g.gradient,
        Paint::Elliptical(g) => &g.gradient,
        Paint::Angular(g) => &g.gradient,
        _ => return None,
    };
    Some([g.sample(0.0), g.sample(0.5), g.sample(1.0)].map(|c| Color { a: 1.0, ..c }))
}

/// Abstract Waves: a translucent matter whose continuous wave field bends, colors and lights what is
/// behind it. The field is shared by the whole window: waves flow from one surface to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct AbstractWaves {
    /// Height of the waves, from 0 to 1.
    pub amplitude: f32,
    /// Size of the waves, in points.
    pub wave_size: f32,
    /// Speed of the field: 1 normal, 0 frozen.
    pub speed: f32,
    /// Relief of this surface (1: the prototype's panel; small controls use less).
    pub intensity: f32,
    /// Displacement of the background by the relief.
    pub refraction: f32,
    /// Separation of colors by the relief.
    pub dispersion: f32,
    /// Specular highlights and rim, from 0 to 1.
    pub highlight: f32,
    /// Magnifying lens, from 0 to 1 (a slider thumb).
    pub magnification: f32,
    /// Slight blur of what is seen through, in points.
    pub blur: f32,
    /// Opacity of the matter, from 0 to 1.
    pub opacity: f32,
    /// Shape (otherwise a rounded rectangle of 16 points).
    pub shape: Option<Shape>,
    /// The spectrum: a gradient (sampled at its start, middle and end), or one color around which the
    /// three are built. Wins over `palette`.
    pub spectrum: Option<Paint>,
    /// One of the palettes. Neither this nor `spectrum`: Veka's ([`WavesPalette::Veka`]), or the colors
    /// around the app's tint where it set one (`.tint`).
    pub palette: Option<WavesPalette>,
    /// When the surface takes its colors.
    pub chroma: Chroma,
    /// Presses dent the field and send pulses through the surface.
    pub interactive: bool,
    /// Experimental: pressed, the surface swells and stretches toward the pointer.
    pub elastic: bool,
    /// How much a neutral surface (`chroma`) shows its spectrum now, from 0 to 1: the controls take color
    /// while they are touched.
    #[doc(hidden)]
    pub touched: f32,
    /// How much higher the waves are in light mode (1: the same). White folds show less on a light window
    /// than on a dark one.
    #[doc(hidden)]
    pub light_boost: f32,
    /// Text lies on it: whatever is behind, it stays dark enough (light enough in light mode) for the text to read,
    /// from 0 (as it is) to 1, and to 2 for a faint text such as a placeholder.
    #[doc(hidden)]
    pub legible: f32,
    /// The level this blurred material was made from ([`Material::level`]), which the theme can change.
    #[doc(hidden)]
    pub level: Option<crate::Thickness>,
    /// The finer constants of the shader; the prototype's by default.
    pub tuning: WavesTuning,
}

impl Default for AbstractWaves {
    fn default() -> Self {
        let m = AbstractWavesMaterial::default();
        Self {
            amplitude: m.amplitude,
            wave_size: m.wave_size,
            speed: m.speed,
            intensity: m.intensity,
            refraction: m.refraction,
            dispersion: m.dispersion,
            highlight: m.highlight,
            magnification: m.magnification,
            blur: m.blur,
            opacity: 1.0,
            shape: None,
            spectrum: None,
            palette: None,
            chroma: Chroma::Always,
            interactive: true,
            elastic: false,
            touched: 0.0,
            light_boost: 1.0,
            legible: 0.0,
            level: None,
            tuning: m.tuning,
        }
    }
}

macro_rules! setters {
    ($($name:ident),*) => {
        $(
            pub fn $name(self, $name: f32) -> Self {
                Self { $name, ..self }
            }
        )*
    };
}

impl AbstractWaves {
    setters!(
        amplitude,
        wave_size,
        speed,
        intensity,
        refraction,
        dispersion,
        highlight,
        magnification,
        blur,
        opacity
    );

    pub fn shape(self, shape: Shape) -> Self {
        Self {
            shape: Some(shape),
            ..self
        }
    }

    /// A gradient (or one color) for the spectrum.
    pub fn spectrum(self, spectrum: impl Into<Paint>) -> Self {
        Self {
            spectrum: Some(spectrum.into()),
            ..self
        }
    }

    pub fn palette(self, palette: WavesPalette) -> Self {
        Self {
            palette: Some(palette),
            ..self
        }
    }

    pub fn chroma(self, chroma: Chroma) -> Self {
        Self { chroma, ..self }
    }

    /// The finer constants (relief, pulses, light, paint).
    pub fn tuning(self, tuning: WavesTuning) -> Self {
        Self { tuning, ..self }
    }

    pub fn interactive(self, interactive: bool) -> Self {
        Self { interactive, ..self }
    }

    pub fn elastic(self, elastic: bool) -> Self {
        Self { elastic, ..self }
    }

    /// The three colors, resolved in `env`.
    pub fn resolve_spectrum(&self, env: &Environment) -> [Color; 3] {
        if let Some(p) = &self.spectrum {
            let p = env.resolve(p);
            return gradient_colors(&p).unwrap_or_else(|| spectrum_from_accent(p.average()));
        }
        // Without a palette, Veka's colors, or those of the app's tint where it set one.
        let own = if env.accent == Paint::from(Token::ButtonAccent) {
            WavesPalette::Veka
        } else {
            WavesPalette::Accent
        };
        match self.palette.unwrap_or(own) {
            WavesPalette::Accent => spectrum_from_accent(env.resolve(&env.accent).average()),
            p => p.colors(),
        }
    }

    fn settings(&self, env: &Environment) -> AbstractWavesMaterial {
        let boost = if env.color_scheme == ColorScheme::Light {
            self.light_boost
        } else {
            1.0
        };
        // The theme's level, kept beside the settings given on the view.
        let mut tuning = self.tuning;
        let mut blur = self.blur;
        if let Some(level) = self.level {
            let (own, theme) = (level.fallback(), level.resolve(env.palette().theme).min(1.0));
            tuning.veil += theme - own;
            blur += level_blur(theme) - level_blur(own);
        }
        AbstractWavesMaterial {
            amplitude: (self.amplitude * boost).max(0.0),
            wave_size: self.wave_size.max(1.0),
            speed: if env.reduces_motion() {
                0.0
            } else if env.working {
                // At work: the waves flow, faster than at rest.
                self.speed.max(1.0) * 2.2
            } else {
                self.speed
            },
            intensity: self.intensity.max(0.0) + if env.working { 0.2 } else { 0.0 },
            refraction: self.refraction,
            dispersion: self.dispersion.max(0.0),
            highlight: self.highlight.max(0.0),
            magnification: self.magnification.clamp(0.0, 1.0),
            blur: blur.max(0.0),
            light: if env.color_scheme == ColorScheme::Light {
                1.0
            } else {
                0.0
            },
            spectrum: self.resolve_spectrum(env),
            chroma: if self.chroma == Chroma::Always || env.working {
                env.chroma_scale()
            } else {
                env.chroma_scale() * self.touched.clamp(0.0, 1.0)
            },
            interactive: self.interactive,
            legible: self.legible,
            tuning,
            ..AbstractWavesMaterial::default()
        }
    }
}

/// Remembers the keyboard focus of a surface, so the renderer can ease its color in and out, and its
/// height, for the strain of a resize.
#[derive(Default)]
struct FocusMemo {
    /// The celebration key last seen, and when the last bloom started (field time).
    celebration: Cell<Option<u64>>,
    bloom: Cell<Option<f32>>,
    focused: Cell<Option<bool>>,
    from: Cell<f32>,
    since: Cell<f32>,
    height: Cell<Option<(f32, f32)>>,
    strain: Cell<f32>,
    /// An elastic surface held: the pointer and the last tick.
    drop: PressDrop,
    /// The free space around it when pressed: it grows no further.
    room: Option<Insets>,
    held: bool,
    pointer: Point,
    last: Option<f64>,
}

/// Strain of a surface whose height changes (a panel opening): the waves stretch with the speed of the
/// resize, like the prototype (`clamp(velocity / 350, −1, 1)`, eased). Returns the strain and the field
/// time it was measured at; the renderer relaxes it from there.
fn resize_strain(cx: &mut PaintCx<'_>, height: f32) -> (f32, f32) {
    let time = cx.list().waves.time;
    let memo = cx.state::<FocusMemo>();
    let mut strain = memo.strain.get();
    if let Some((h, at)) = memo.height.get() {
        let dt = time - at;
        if dt > 1e-4 {
            // What is left of the last strain, then eased toward the new one.
            strain *= (-8.0 * dt).exp();
            let target = ((height - h) / dt / 350.0).clamp(-1.0, 1.0);
            let k = 1.0 - (-8.0 * dt.min(0.1)).exp();
            strain += (target - strain) * k;
        } else if dt >= 0.0 {
            return (strain, at);
        }
    }
    memo.height.set(Some((height, time)));
    memo.strain.set(strain);
    if strain.abs() > 0.002 {
        let list = cx.list();
        list.waves.settling_until = list.waves.settling_until.max(time + 0.7);
    }
    (strain, time)
}

fn with_strain(effect: &mut MaterialEffect, (strain, since): (f32, f32)) {
    if let MaterialKind::AbstractWaves(w) = &mut effect.kind {
        w.strain = strain;
        w.strain_since = since;
    }
}

/// The focus easing of the surface painted by `cx` (its own focus or a child's).
/// How long a bloom lasts, in field seconds: held 0.15 s, then e^(−8t) is below 1/255 after 0.7 s.
const BLOOM: f32 = 1.2;

/// A bloom of color for `.celebrate`: the color at its height when the value changed, fading out from
/// there; `None` outside a bloom (and when the view first appears).
fn bloom(cx: &mut PaintCx<'_>) -> Option<ChromaFocus> {
    let key = cx.env().celebration;
    let time = cx.list().waves.time;
    let memo = cx.state::<FocusMemo>();
    let seen = memo.celebration.replace(key);
    if seen.is_some() && key.is_some() && seen != key {
        memo.bloom.set(Some(time));
    }
    let since = memo.bloom.get()?;
    if time - since > BLOOM {
        memo.bloom.set(None);
        return None;
    }
    let list = cx.list();
    list.waves.settling_until = list.waves.settling_until.max(since + BLOOM);
    // From 1 down to the surface's own color, with a slower easing than the focus (a held breath).
    Some(ChromaFocus {
        from: 1.0,
        to: 0.0,
        since: since + 0.15,
    })
}

/// The bloom, if any, in place of the effect's focus easing.
fn with_bloom(effect: &mut MaterialEffect, bloom: Option<ChromaFocus>) {
    if let (MaterialKind::AbstractWaves(m), Some(b)) = (&mut effect.kind, bloom) {
        m.focus = Some(b);
    }
}

fn focus_easing(cx: &mut PaintCx<'_>) -> ChromaFocus {
    let focused = cx.contains_focus();
    let time = cx.list().waves.time;
    let memo = cx.state::<FocusMemo>();
    let to = if focused { 1.0 } else { 0.0 };
    match memo.focused.get() {
        None => {
            memo.from.set(to);
            memo.since.set(-100.0);
        }
        Some(was) if was != focused => {
            // From where the easing is now.
            let prev = if was { 1.0 } else { 0.0 };
            let k = 1.0 - (-8.0 * (time - memo.since.get()).max(0.0)).exp();
            memo.from.set(memo.from.get() + (prev - memo.from.get()) * k);
            memo.since.set(time);
        }
        _ => {}
    }
    memo.focused.set(Some(focused));
    let (from, since) = (memo.from.get(), memo.since.get());
    // e^(−8t) is below 1/255 after 0.7 s.
    let list = cx.list();
    list.waves.settling_until = list.waves.settling_until.max(since + 0.7);
    ChromaFocus { from, to, since }
}

pub(crate) fn no_transparency(env: &Environment) -> bool {
    env.reduce_transparency || env.backdrop_quality == BackdropQuality::Off
}

/// A material behind the view (`.material`). In a group (`material_group`, `backdrop_effect_group`), it gives its
/// shape to the group.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialPrim {
    pub material: Material,
}

fn opacity(m: &Material) -> f32 {
    match m {
        Material::AbstractWaves(w) => w.opacity.clamp(0.0, 1.0),
    }
}

/// Draws `effect` at the given opacity (a layer when below 1).
fn push_with_opacity(cx: &mut PaintCx<'_>, opacity: f32, command: DrawCommand) {
    if opacity < 1.0 {
        cx.list().push(DrawCommand::PushLayer { opacity });
        cx.list().push(command);
        cx.list().push(DrawCommand::PopLayer);
    } else {
        cx.list().push(command);
    }
}

impl MaterialPrim {
    /// Experimental (`AbstractWaves::elastic`): the surface takes the press and deforms.
    fn elastic(&self) -> bool {
        match &self.material {
            Material::AbstractWaves(w) => w.elastic,
        }
    }

    /// The free space around the surface as it was pressed (see `Surface::room_around`).
    pub(crate) fn set_room(state: &mut dyn std::any::Any, room: Insets) {
        if let Some(memo) = state.downcast_mut::<FocusMemo>() {
            memo.room = Some(room);
        }
    }

    /// Draws the children, in the elastic surface's deformation if any.
    fn paint_content(cx: &mut PaintCx<'_>, transform: Option<Transform2D>) {
        if let Some(t) = transform {
            cx.list().push(DrawCommand::PushTransform(t));
        }
        cx.paint_children();
        if transform.is_some() {
            cx.list().push(DrawCommand::PopTransform);
        }
    }
}

impl Primitive for MaterialPrim {
    fn name(&self) -> &'static str {
        "material"
    }

    fn hit_shape(&self) -> Option<Shape> {
        self.elastic().then(|| self.material.shape())
    }

    // Beside the taps and drags around it: it neither takes the press from them nor is cancelled.
    fn gesture_priority(&self) -> Option<GesturePriority> {
        self.elastic().then_some(GesturePriority::Simultaneous)
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        if !self.elastic() {
            return EventResult::default();
        }
        let still = cx.env().disabled || cx.env().reduces_motion();
        let st = cx.state::<FocusMemo>();
        let was = st.held;
        match event {
            PointerEvent::Move { position, .. } => st.pointer = position,
            PointerEvent::Down { position } => {
                st.pointer = position;
                st.held = !still;
            }
            PointerEvent::Up { .. } => st.held = false,
            PointerEvent::Leave => {}
        }
        let changed = was != st.held;
        if changed {
            st.last = None;
        }
        EventResult {
            handled: true,
            repaint: changed,
            animate: changed,
            ..Default::default()
        }
    }

    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        cx.state::<FocusMemo>().held = false;
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let (now, rect) = (cx.now(), cx.rect());
        let st = cx.state::<FocusMemo>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        let active = st.drop.step_at(st.held, st.pointer, rect, dt) || st.held;
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        let mut changed = false;
        if env.in_surface_group {
            env.material_depth = env.material_depth.saturating_add(1);
            changed = true;
        }
        // Lists on a panel of matter paint no background, so that it shows.
        if self.material.is_panel() && !env.on_panel {
            env.on_panel = true;
            changed = true;
        }
        changed
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let shape = self.material.shape();
        let alpha = opacity(&self.material);
        // Held, an elastic surface swells as a button and reaches toward the pointer.
        let (surface, stretched) = if self.elastic() {
            let memo = cx.state::<FocusMemo>();
            let (drop, room) = (memo.drop, memo.room);
            // It stops 1 pt short of what is around it.
            let within = |r: Rect| {
                let Some(room) = room else { return r };
                let most = |side: f32| -(side - 1.0).max(0.0);
                let allowed = rect.inset(Insets {
                    top: most(room.top),
                    leading: most(room.leading),
                    bottom: most(room.bottom),
                    trailing: most(room.trailing),
                });
                r.intersection(&allowed).unwrap_or(rect)
            };
            let reached = within(drop.reach(rect));
            (
                within(grown(reached, 4.0 * drop.press())),
                PressDrop::onto(rect, reached),
            )
        } else {
            (rect, None)
        };
        let env: &Environment = cx.env();
        if env.in_surface_group && env.material_depth <= 1 {
            // The group takes the shape.
            let info = material_motion::member_info(cx);
            let command = cx.list().commands.len();
            cx.list().backdrop(shape, surface, BackdropEffect::Member);
            Self::paint_content(cx, stretched);
            if let Some(info) = info {
                material_motion::register(command, cx.list().commands.len(), info);
            }
            return;
        } else if no_transparency(env) {
            let fill = self.material.fallback(env).opacity(alpha);
            cx.list().fill(shape, surface, fill);
        } else if alpha > 0.0 {
            let env = env.clone();
            let focus = focus_easing(cx);
            let mut effect = self.material.effect(&env, Some(focus));
            with_bloom(&mut effect, bloom(cx));
            with_strain(&mut effect, resize_strain(cx, rect.height()));
            push_with_opacity(
                cx,
                alpha,
                DrawCommand::Backdrop {
                    shape,
                    rect: surface,
                    effect: BackdropEffect::Material(Box::new(effect)),
                },
            );
            self.material.note_motion(&env, &mut cx.list().waves);
        }
        Self::paint_content(cx, stretched);
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<FocusMemo>::default()
    }

    fn animatable(&self, _env: &Environment) -> Option<veka_anima::AnimatableData> {
        Some(self.material.animatable())
    }

    fn with_animatable(
        &self,
        _env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        Some(std::rc::Rc::new(MaterialPrim {
            material: self.material.with_animatable(data),
        }))
    }
}

/// One material for every `.material()` (and `.backdrop_effect()`) of the subtree: their shapes fuse like drops
/// when they come closer than `smoothness` points, with one continuous matter (`.material_group`).
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialGroup {
    pub smoothness: f32,
    pub material: Material,
}

impl Primitive for MaterialGroup {
    fn name(&self) -> &'static str {
        "materialGroup"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        let changed = !env.in_surface_group || env.material_depth != 0;
        env.in_surface_group = true;
        env.material_depth = 0;
        changed
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<FocusMemo>::default()
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let start = cx.list().commands.len();
        cx.paint_children();
        let env: &Environment = cx.env();
        let alpha = opacity(&self.material);
        let flat = no_transparency(env);
        let fill = self.material.fallback(env).opacity(alpha);
        let mut motion = veka_graphics::WaveField::default();
        self.material.note_motion(env, &mut motion);
        let env = env.clone();
        let focus = focus_easing(cx);
        let mut effect = self.material.effect(&env, Some(focus));
        with_bloom(&mut effect, bloom(cx));
        let marked = material_motion::take(start);
        // Shapes that move may overlap, and their fusion bulge beyond their boxes: room for it.
        let bulge = if marked.is_empty() {
            0.0
        } else {
            self.smoothness.max(0.0) * 0.25
        };
        let (shapes, loose) = if marked.is_empty() {
            (super::effects::collect_members(cx.list(), start), Vec::new())
        } else {
            let arranged = material_motion::arrange(cx.list(), start, marked, self.smoothness.max(0.0));
            (arranged.shapes, arranged.loose)
        };
        if shapes.is_empty() && loose.is_empty() {
            return;
        }
        if flat {
            let list = cx.list();
            let fills = shapes
                .into_iter()
                .map(|s| (s, fill))
                .chain(loose.into_iter().map(|(s, p)| (s, fill.opacity(p))));
            for (i, (s, fill)) in fills.enumerate() {
                list.commands.insert(
                    start + i,
                    DrawCommand::FillShape {
                        shape: s.shape,
                        rect: s.rect,
                        paint: fill.into(),
                    },
                );
            }
            return;
        }
        // The surfaces that materialize: the group's matter, each on its own.
        let mut commands = Vec::new();
        let mut surface = |opacity: f32, command: DrawCommand| {
            if opacity < 1.0 {
                commands.extend([DrawCommand::PushLayer { opacity }, command, DrawCommand::PopLayer]);
            } else {
                commands.push(command);
            }
        };
        let alone = effect.clone();
        if let Some(first) = shapes.first() {
            effect.smoothness = self.smoothness.max(0.0);
            with_strain(&mut effect, resize_strain(cx, first.rect.height()));
        }
        for shapes in material_motion::surfaces(shapes, effect.smoothness) {
            let mut bounds = shapes[0].rect;
            for (i, s) in shapes.iter().enumerate() {
                effect.shapes[i] = *s;
                bounds = bounds.union(&s.rect);
            }
            effect.count = shapes.len() as u8;
            surface(
                alpha,
                DrawCommand::Backdrop {
                    shape: Shape::Rectangle,
                    rect: grown(bounds, bulge),
                    effect: BackdropEffect::Material(Box::new(effect.clone())),
                },
            );
        }
        for (s, p) in loose {
            surface(
                alpha * p,
                DrawCommand::Backdrop {
                    shape: s.shape,
                    rect: s.rect,
                    effect: BackdropEffect::Material(Box::new(alone.clone())),
                },
            );
        }
        let list = cx.list();
        list.commands.splice(start..start, commands);
        list.waves.animated |= motion.animated;
        list.waves.flowing |= motion.flowing;
    }

    fn animatable(&self, _env: &Environment) -> Option<veka_anima::AnimatableData> {
        let mut d = self.material.animatable();
        d.push(self.smoothness);
        Some(d)
    }

    fn with_animatable(
        &self,
        _env: &Environment,
        data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        let material = self.material.with_animatable(data);
        let mut r = data.reader();
        // The smoothness comes after the material's values.
        let n = self.material.animatable().len();
        for _ in 0..n {
            r.f32();
        }
        Some(std::rc::Rc::new(MaterialGroup {
            smoothness: r.f32(),
            material,
        }))
    }
}

/// Draws one surface of Abstract Waves matter for a control (a button, a toggle's track or knob…),
/// without children.
///
/// Without transparency the surface is a flat tone: the control fill, or the spectrum's middle color when
/// the surface is always colored.
pub(crate) fn paint_matter(cx: &mut PaintCx<'_>, shape: Shape, rect: Rect, waves: &AbstractWaves) {
    let env = cx.env().clone();
    push_matter(cx.list(), &env, shape, rect, waves);
}

/// A surface of `waves` made of `shapes` that fuse within `smoothness` points, over a veil of the window's
/// color, at `opacity`.
pub(crate) fn push_fused(
    cx: &mut PaintCx<'_>,
    shapes: &[veka_graphics::SurfaceShape],
    smoothness: f32,
    waves: &AbstractWaves,
    opacity: f32,
) {
    let env = cx.env().clone();
    let material = Material::AbstractWaves(waves.clone());
    let Some(first) = shapes.first() else { return };
    if no_transparency(&env) {
        let fill = material.fallback(&env).opacity(opacity);
        for s in shapes {
            cx.list().fill(s.shape, s.rect, fill);
        }
        return;
    }
    let mut effect = material.effect(&env, None);
    let mut bounds = first.rect;
    let n = shapes.len().min(MAX_SURFACE_SHAPES);
    for (i, s) in shapes.iter().take(n).enumerate() {
        effect.shapes[i] = *s;
        bounds = bounds.union(&s.rect);
    }
    effect.count = n as u8;
    effect.smoothness = smoothness;
    push_with_opacity(
        cx,
        opacity,
        DrawCommand::Backdrop {
            shape: Shape::Rectangle,
            rect: grown(bounds, smoothness * 0.25),
            effect: BackdropEffect::Material(Box::new(effect)),
        },
    );
}

/// [`paint_matter`] straight into a draw list (what the surface draws itself, such as a tooltip).
pub(crate) fn push_matter(
    list: &mut veka_graphics::DrawList,
    env: &Environment,
    shape: Shape,
    rect: Rect,
    waves: &AbstractWaves,
) {
    let alpha = waves.opacity.clamp(0.0, 1.0);
    if alpha <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    if no_transparency(env) {
        let colored = match waves.chroma {
            _ if env.working => 1.0,
            Chroma::Always => 1.0,
            Chroma::Monochrome | Chroma::Focus => 0.0,
        };
        let mut neutral = env.color(&Paint::from(Token::Fill));
        if neutral.a == 0.0 {
            neutral = Color::Gray.with_alpha(0.2);
        }
        let tone = neutral.mix(waves.resolve_spectrum(env)[1], colored * 0.85);
        list.fill(shape, rect, tone.with_alpha(tone.a * alpha));
        return;
    }
    let material = Material::AbstractWaves(AbstractWaves {
        shape: Some(shape),
        ..waves.clone()
    });
    let effect = material.effect(env, None);
    let command = DrawCommand::Backdrop {
        shape,
        rect,
        effect: BackdropEffect::Material(Box::new(effect)),
    };
    if alpha < 1.0 {
        list.push(DrawCommand::PushLayer { opacity: alpha });
        list.push(command);
        list.push(DrawCommand::PopLayer);
    } else {
        list.push(command);
    }
    material.note_motion(env, &mut list.waves);
}

impl Element {
    /// Places a blurred material of the thickness `t` behind the view ([`Material::level`]).
    pub fn material_thickness(self, t: crate::Thickness) -> Element {
        self.material(Material::level(t))
    }
    /// Places a material behind the view (Veka Material System).
    pub fn material(self, material: impl Into<Material>) -> Element {
        self.wrap(MaterialPrim {
            material: material.into(),
        })
    }

    /// Fuses the `.material()` and `.backdrop_effect()` of the subtree into one surface of `material`.
    pub fn material_group(self, smoothness: f32, material: impl Into<Material>) -> Element {
        self.wrap(MaterialGroup {
            smoothness,
            material: material.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color) -> bool {
        (a.r - b.r).abs() < 0.01 && (a.g - b.g).abs() < 0.01 && (a.b - b.b).abs() < 0.01
    }

    #[test]
    fn the_original_accent_gives_the_original_palette_back() {
        let s = spectrum_from_accent(Color::hex(0xb34bdd));
        let o = WavesPalette::Original.colors();
        for k in 0..3 {
            assert!(close(s[k], o[k]), "{k}: {:?} {:?}", s[k], o[k]);
        }
    }

    #[test]
    fn the_default_spectrum_is_veka_and_the_accent_palette_follows_the_accent() {
        let env = Environment {
            accent: Paint::Solid(Color::hex(0x30a6fa)),
            ..Default::default()
        };
        let veka = Material::abstract_waves().settings(&Environment::default());
        assert_eq!(veka.spectrum, WavesPalette::Veka.colors());
        // A tint colors every surface, but one that asks for Veka's palette.
        let tinted = Material::abstract_waves().settings(&env);
        assert!(close(tinted.spectrum[1], Color::hex(0x30a6fa)));
        let d = Material::abstract_waves()
            .palette(WavesPalette::Veka)
            .settings(&env);
        assert_eq!(d.spectrum, WavesPalette::Veka.colors());
        let s = Material::abstract_waves()
            .palette(WavesPalette::Accent)
            .settings(&env);
        assert!(close(s.spectrum[1], Color::hex(0x30a6fa)));
        // The spread keeps the original's direction: a warmer and a cooler neighbour.
        assert_ne!(s.spectrum[0], s.spectrum[2]);
        assert_eq!(s.chroma, 1.0);
    }

    #[test]
    fn a_yellow_accent_does_not_turn_green() {
        for accent in [0xffcc00, 0xffd60a, 0xff9500] {
            for c in spectrum_from_accent(Color::hex(accent)) {
                assert!(c.r > c.g - 0.02, "{accent:06x}: {c:?}");
            }
        }
    }

    #[test]
    fn palette_spectrum_and_chroma_settings() {
        let env = Environment::default();
        let p = Material::abstract_waves()
            .palette(WavesPalette::Ocean)
            .settings(&env);
        assert_eq!(p.spectrum, WavesPalette::Ocean.colors());
        let g = veka_colora::LinearGradient::new([Color::hex(0xff0000), Color::hex(0x0000ff)]);
        let s = Material::abstract_waves().spectrum(g).settings(&env);
        assert!(close(s.spectrum[0], Color::hex(0xff0000)));
        assert!(close(s.spectrum[2], Color::hex(0x0000ff)));
        let m = Material::abstract_waves()
            .chroma(Chroma::Monochrome)
            .settings(&env);
        assert_eq!(m.chroma, 0.0);
        let f = Material::AbstractWaves(Material::abstract_waves().chroma(Chroma::Focus));
        let focus = ChromaFocus {
            from: 0.0,
            to: 1.0,
            since: 2.0,
        };
        let e = f.effect(&env, Some(focus));
        let MaterialKind::AbstractWaves(w) = &e.kind else {
            unreachable!()
        };
        assert_eq!(w.chroma, 0.0);
        assert_eq!(w.focus, Some(focus));
        let a = Material::AbstractWaves(Material::abstract_waves()).effect(&env, Some(focus));
        let MaterialKind::AbstractWaves(w) = &a.kind else {
            unreachable!()
        };
        assert_eq!(w.focus, None, "always colored: no focus easing");
    }

    #[test]
    fn names_round_trip() {
        for n in WavesPalette::NAMES {
            assert!(WavesPalette::from_name(n).is_some(), "{n}");
        }
        for n in Chroma::NAMES {
            assert!(Chroma::from_name(n).is_some(), "{n}");
        }
    }
}
