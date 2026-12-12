//! `ControlTuning`: how an app adapts the controls drawn in Abstract Waves, as Apple lets an app choose how
//! clear Liquid Glass is without exposing its optics.
//!
//! The public settings are few and global ([`ControlLook`]): how clear or tinted the controls are, how
//! much relief their matter has, how round they are and how much their animations bounce. They apply to
//! every control, or to one kind of control ([`ControlKind`]):
//!
//! ```ignore
//! App::new().control_tuning(
//!     ControlTuning::new()
//!         .all(ControlLook::default().clarity(0.4))
//!         .set(ControlKind::Button, ControlLook::default().roundness(0.5)),
//! );
//! ```
//!
//! The technical settings of the material (its relief, highlights, lens, blur, the swell of a press, the
//! spring of a morph) stay inside Veka: they are tuned in the Abstract Waves Studio, then become Veka's
//! defaults, per kind of control. A tuning's settings are relative to that look: with the defaults, the
//! controls look exactly as without a tuning.

use std::rc::Rc;

/// The kinds of controls a tuning can target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlKind {
    Button,
    /// A button with `ButtonStyle::Prominent`.
    ProminentButton,
    Toggle,
    Slider,
    Stepper,
    /// A segmented `Picker`, and the tabs of a `TabView`.
    SegmentedPicker,
    /// The button of a `Picker` in menu style, or of a `Menu`.
    MenuButton,
    /// Menus, context menus and submenus.
    Menu,
    /// Popovers (and a `ColorPicker`'s panel).
    Popover,
    Tooltip,
    /// `TextField`, `SecureField` and `TextEditor`.
    TextField,
    ScrollBar,
    Sheet,
    /// The buttons of a window drawn by Veka (`WindowControls`, `TitleBar`).
    WindowButton,
}

impl ControlKind {
    /// Every kind, in the order of the studio.
    pub const ALL: [ControlKind; 14] = [
        ControlKind::Button,
        ControlKind::ProminentButton,
        ControlKind::Toggle,
        ControlKind::Slider,
        ControlKind::Stepper,
        ControlKind::SegmentedPicker,
        ControlKind::MenuButton,
        ControlKind::Menu,
        ControlKind::Popover,
        ControlKind::Tooltip,
        ControlKind::TextField,
        ControlKind::ScrollBar,
        ControlKind::Sheet,
        ControlKind::WindowButton,
    ];

    /// The name of the kind in `.vk` and JSON (`button`, `prominentButton`…).
    pub fn name(self) -> &'static str {
        match self {
            ControlKind::Button => "button",
            ControlKind::ProminentButton => "prominentButton",
            ControlKind::Toggle => "toggle",
            ControlKind::Slider => "slider",
            ControlKind::Stepper => "stepper",
            ControlKind::SegmentedPicker => "segmentedPicker",
            ControlKind::MenuButton => "menuButton",
            ControlKind::Menu => "menu",
            ControlKind::Popover => "popover",
            ControlKind::Tooltip => "tooltip",
            ControlKind::TextField => "textField",
            ControlKind::ScrollBar => "scrollBar",
            ControlKind::Sheet => "sheet",
            ControlKind::WindowButton => "windowButton",
        }
    }

    pub fn from_name(name: &str) -> Option<ControlKind> {
        ControlKind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// Does the kind morph (grow out of a control with a spring)?
    pub fn morphs(self) -> bool {
        matches!(
            self,
            ControlKind::MenuButton | ControlKind::Menu | ControlKind::Popover | ControlKind::Sheet
        )
    }
}

/// The public look of the controls: a few global settings. The default is Veka's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlLook {
    /// From -1 (tinted: a denser base under the matter) through 0 (Veka's) to 1 (clear: the matter
    /// alone, what is behind shows through).
    pub clarity: f32,
    /// The relief of the matter: 1 is Veka's, 0 flat, up to 2.
    pub relief: f32,
    /// How round the controls are: 1 is Veka's (capsules), 0 square corners.
    pub roundness: f32,
    /// How much the animations (presses, morphs) bounce: 1 is Veka's, 0 none, up to 2.
    pub bounce: f32,
    /// Experimental: how fast the waves flow in the controls' matter. 0 is Veka's (still: no permanent
    /// loop), 1 the material's own speed, up to 4. Global: read from the look of every control.
    pub speed: f32,
    /// Experimental: the controls look like the full material: knobs and selections are matter at rest,
    /// with the material's relief and waves scaled to the size of the control. Global, as `speed`.
    pub like_material: bool,
}

impl Default for ControlLook {
    fn default() -> Self {
        ControlLook {
            clarity: 0.0,
            relief: 1.0,
            roundness: 1.0,
            bounce: 1.0,
            speed: 0.0,
            like_material: false,
        }
    }
}

impl ControlLook {
    pub fn clarity(mut self, v: f32) -> Self {
        self.clarity = v.clamp(-1.0, 1.0);
        self
    }

    pub fn relief(mut self, v: f32) -> Self {
        self.relief = v.clamp(0.0, 2.0);
        self
    }

    pub fn roundness(mut self, v: f32) -> Self {
        self.roundness = v.clamp(0.0, 1.0);
        self
    }

    pub fn bounce(mut self, v: f32) -> Self {
        self.bounce = v.clamp(0.0, 2.0);
        self
    }

    /// Experimental: the waves flow in the controls (0 still, Veka's; 1 the material's speed).
    pub fn speed(mut self, v: f32) -> Self {
        self.speed = v.clamp(0.0, 4.0);
        self
    }

    /// Experimental: the controls look like the full material (matter at rest, full relief).
    pub fn like_material(mut self, on: bool) -> Self {
        self.like_material = on;
        self
    }
}

/// The technical settings of one kind of control, as factors of Veka's values (1 everywhere is Veka's
/// look). Not part of the public API: the Abstract Waves Studio tunes them.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlInternals {
    /// The relief of the matter.
    pub intensity: f32,
    /// Its specular highlights and rim.
    pub highlight: f32,
    /// Its magnifying lens (knobs).
    pub magnification: f32,
    /// The blur of what it shows through (menus).
    pub blur: f32,
    /// How much a pressed or held part swells or stretches.
    pub grow: f32,
    /// The opacity of the base or veil under the matter.
    pub base: f32,
    /// The morph's spring: its response (duration) and damping.
    pub response: f32,
    pub damping: f32,
    /// The height of the matter's waves.
    pub amplitude: f32,
    /// The size of its waves.
    pub wave_size: f32,
    /// How fast its field flows.
    pub speed: f32,
    /// How much its relief displaces what is behind.
    pub refraction: f32,
    /// How much its relief separates the colors.
    pub dispersion: f32,
    /// The opacity of the matter itself.
    pub opacity: f32,
    /// The corner radius of a surface (menu, popover, sheet, tooltip, text field).
    pub radius: f32,
}

impl Default for ControlInternals {
    fn default() -> Self {
        ControlInternals {
            intensity: 1.0,
            highlight: 1.0,
            magnification: 1.0,
            blur: 1.0,
            grow: 1.0,
            base: 1.0,
            response: 1.0,
            damping: 1.0,
            amplitude: 1.0,
            wave_size: 1.0,
            speed: 1.0,
            refraction: 1.0,
            dispersion: 1.0,
            opacity: 1.0,
            radius: 1.0,
        }
    }
}

impl ControlInternals {
    /// Each factor of `self` times the same factor of `o`.
    fn times(self, o: ControlInternals) -> ControlInternals {
        ControlInternals {
            intensity: self.intensity * o.intensity,
            highlight: self.highlight * o.highlight,
            magnification: self.magnification * o.magnification,
            blur: self.blur * o.blur,
            grow: self.grow * o.grow,
            base: self.base * o.base,
            response: self.response * o.response,
            damping: self.damping * o.damping,
            amplitude: self.amplitude * o.amplitude,
            wave_size: self.wave_size * o.wave_size,
            speed: self.speed * o.speed,
            refraction: self.refraction * o.refraction,
            dispersion: self.dispersion * o.dispersion,
            opacity: self.opacity * o.opacity,
            radius: self.radius * o.radius,
        }
    }
}

/// Veka's own look of `kind`, tuned in the Abstract Waves Studio: what a neutral tuning (clarity 0,
/// every factor 1) draws. Its clarity is added to the tuning's; its relief and internals multiply them.
fn veka(kind: ControlKind) -> (f32, f32, ControlInternals) {
    let one = ControlInternals::default();
    match kind {
        ControlKind::Button => (
            1.0,
            1.0,
            ControlInternals {
                base: 1.037,
                blur: 1.004,
                grow: 1.015,
                highlight: 3.0,
                intensity: 1.048,
                magnification: 1.004,
                ..one
            },
        ),
        ControlKind::ProminentButton => (
            0.0,
            1.0,
            ControlInternals {
                highlight: 1.511,
                ..one
            },
        ),
        ControlKind::Toggle => (
            0.0,
            0.743,
            ControlInternals {
                base: 1.004,
                blur: 1.004,
                grow: 1.004,
                highlight: 0.0,
                intensity: 1.004,
                magnification: 1.004,
                ..one
            },
        ),
        ControlKind::Slider => (
            0.0,
            1.0,
            ControlInternals {
                base: 1.004,
                blur: 1.004,
                grow: 0.75,
                highlight: 0.0,
                intensity: 0.75,
                magnification: 0.0,
                ..one
            },
        ),
        ControlKind::Menu => (
            0.801,
            1.0,
            ControlInternals {
                blur: 0.496,
                damping: 0.904,
                highlight: 1.5,
                intensity: 1.004,
                magnification: 0.993,
                response: 0.518,
                ..one
            },
        ),
        ControlKind::Popover => (
            0.801,
            1.0,
            ControlInternals {
                blur: 0.309,
                highlight: 1.5,
                response: 0.75,
                ..one
            },
        ),
        ControlKind::Sheet => (
            1.0,
            1.0,
            ControlInternals {
                blur: 0.254,
                highlight: 1.5,
                response: 0.75,
                ..one
            },
        ),
        ControlKind::TextField => (
            0.5,
            1.0,
            ControlInternals {
                blur: 1.004,
                highlight: 1.5,
                ..one
            },
        ),
        ControlKind::Tooltip => (0.794, 1.0, ControlInternals { blur: 3.0, ..one }),
        ControlKind::Stepper
        | ControlKind::SegmentedPicker
        | ControlKind::MenuButton
        | ControlKind::ScrollBar
        | ControlKind::WindowButton => (0.0, 1.0, one),
    }
}

/// How the controls of an app, or of a part of it, are adapted (see the module's documentation).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlTuning {
    all: ControlLook,
    looks: Vec<(ControlKind, ControlLook)>,
    internals: Vec<(ControlKind, ControlInternals)>,
}

impl ControlTuning {
    pub fn new() -> Self {
        Self::default()
    }

    /// The look of every control (a kind's own look, if set, replaces it).
    pub fn all(mut self, look: ControlLook) -> Self {
        self.all = look;
        self
    }

    /// The look of one kind of control.
    pub fn set(mut self, kind: ControlKind, look: ControlLook) -> Self {
        self.looks.retain(|(k, _)| *k != kind);
        self.looks.push((kind, look));
        self
    }

    /// The look of every control, as set with [`ControlTuning::all`].
    pub fn global(&self) -> ControlLook {
        self.all
    }

    /// The look of `kind`: its own, or the look of every control.
    pub fn look(&self, kind: ControlKind) -> ControlLook {
        self.looks
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(self.all, |(_, l)| *l)
    }

    /// Does `kind` have its own look?
    pub fn has_own_look(&self, kind: ControlKind) -> bool {
        self.looks.iter().any(|(k, _)| *k == kind)
    }

    /// `kind` follows the look of every control again.
    pub fn clear(mut self, kind: ControlKind) -> Self {
        self.looks.retain(|(k, _)| *k != kind);
        self
    }

    #[doc(hidden)]
    pub fn set_internals(mut self, kind: ControlKind, internals: ControlInternals) -> Self {
        self.internals.retain(|(k, _)| *k != kind);
        if internals != ControlInternals::default() {
            self.internals.push((kind, internals));
        }
        self
    }

    #[doc(hidden)]
    pub fn internals(&self, kind: ControlKind) -> ControlInternals {
        self.internals
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or_else(ControlInternals::default, |(_, i)| *i)
    }

    /// Is it Veka's look, unchanged?
    pub fn is_default(&self) -> bool {
        *self == ControlTuning::default()
    }
}

/// The tuning as the environment holds it: shared, cheap to clone.
pub(crate) type SharedTuning = Rc<ControlTuning>;

/// What a control's painting uses: the public look and the internals, combined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tune {
    /// Factors of the matter's relief, highlights, lens and blur.
    pub intensity: f32,
    pub highlight: f32,
    pub magnification: f32,
    pub blur: f32,
    /// Factor of a press's swell or stretch.
    pub grow: f32,
    /// Factor of the base's (or veil's) opacity.
    pub base: f32,
    /// 1: Veka's corners; 0: square.
    pub roundness: f32,
    /// The morph's spring.
    pub response: f32,
    pub damping: f32,
    /// Factors of the waves' height, size and speed, of the refraction, the dispersion and the matter's
    /// opacity.
    pub amplitude: f32,
    pub wave_size: f32,
    pub speed: f32,
    pub refraction: f32,
    pub dispersion: f32,
    pub opacity: f32,
    /// Factor of a surface's corner radius (the roundness included).
    pub radius: f32,
}

impl Tune {
    pub fn of(tuning: &ControlTuning, kind: ControlKind) -> Tune {
        let look = tuning.look(kind);
        let (veka_clarity, veka_relief, veka_internals) = veka(kind);
        let i = veka_internals.times(tuning.internals(kind));
        // Clarity 1: no base (the matter alone); -1: twice as dense.
        let clarity = 1.0 - (veka_clarity + look.clarity).clamp(-1.0, 1.0);
        // Bounce scales how far the spring is from critical damping (Veka's damping 0.82).
        let veka = crate::views::morph::DAMPING;
        let damping = 1.0 - (1.0 - (veka * i.damping).min(1.0)) * look.bounce;
        Tune {
            intensity: i.intensity * veka_relief * look.relief,
            highlight: i.highlight,
            magnification: i.magnification,
            blur: i.blur,
            grow: i.grow
                * if look.bounce < 1.0 {
                    0.5 + 0.5 * look.bounce
                } else {
                    1.0
                },
            base: i.base * clarity,
            roundness: look.roundness.clamp(0.0, 1.0),
            response: i.response,
            damping: damping.clamp(0.2, 1.0),
            amplitude: i.amplitude,
            wave_size: i.wave_size,
            speed: i.speed,
            refraction: i.refraction,
            dispersion: i.dispersion,
            opacity: i.opacity,
            radius: look.roundness.clamp(0.0, 1.0) * i.radius,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_vekas_look() {
        let t = Tune::of(&ControlTuning::default(), ControlKind::Stepper);
        assert_eq!(t.intensity, 1.0);
        assert_eq!(t.base, 1.0);
        assert_eq!(t.roundness, 1.0);
        assert!((t.damping - 0.82).abs() < 1e-6);
        // Veka's own look of a kind, from the studio: a clear button with strong highlights.
        let b = Tune::of(&ControlTuning::default(), ControlKind::Button);
        assert_eq!(b.base, 0.0);
        assert_eq!(b.highlight, 3.0);
        // A tuning moves from there.
        let tinted = ControlTuning::new().all(ControlLook::default().clarity(-0.5));
        assert!((Tune::of(&tinted, ControlKind::Button).base - 0.5 * 1.037).abs() < 1e-5);
    }

    #[test]
    fn a_kind_look_replaces_the_global_one() {
        let tuning = ControlTuning::new()
            .all(ControlLook::default().relief(0.5))
            .set(ControlKind::Toggle, ControlLook::default().clarity(1.0));
        assert_eq!(Tune::of(&tuning, ControlKind::Stepper).intensity, 0.5);
        let toggle = Tune::of(&tuning, ControlKind::Toggle);
        assert!((toggle.intensity - 1.004 * 0.743).abs() < 1e-5);
        assert_eq!(toggle.base, 0.0);
        assert!(tuning.has_own_look(ControlKind::Toggle));
        assert!(
            !tuning
                .clone()
                .clear(ControlKind::Toggle)
                .has_own_look(ControlKind::Toggle)
        );
    }

    #[test]
    fn bounce_moves_the_damping() {
        let none = ControlTuning::new().all(ControlLook::default().bounce(0.0));
        assert_eq!(Tune::of(&none, ControlKind::Menu).damping, 1.0);
        let veka = Tune::of(&ControlTuning::new(), ControlKind::Menu).damping;
        let more = ControlTuning::new().all(ControlLook::default().bounce(2.0));
        assert!(Tune::of(&more, ControlKind::Menu).damping < veka);
    }

    #[test]
    fn names_round_trip() {
        for k in ControlKind::ALL {
            assert_eq!(ControlKind::from_name(k.name()), Some(k));
        }
    }
}
