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
//! defaults. With the defaults, the controls look exactly as without a tuning.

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
}

impl ControlKind {
    /// Every kind, in the order of the studio.
    pub const ALL: [ControlKind; 13] = [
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
}

impl Default for ControlLook {
    fn default() -> Self {
        ControlLook {
            clarity: 0.0,
            relief: 1.0,
            roundness: 1.0,
            bounce: 1.0,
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
        }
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
}

impl Tune {
    pub fn of(tuning: &ControlTuning, kind: ControlKind) -> Tune {
        let look = tuning.look(kind);
        let i = tuning.internals(kind);
        // Clarity 1: no base (the matter alone); -1: twice as dense.
        let clarity = 1.0 - look.clarity.clamp(-1.0, 1.0);
        // Bounce scales how far the spring is from critical damping (Veka's damping 0.82).
        let veka = crate::views::morph::DAMPING;
        let damping = 1.0 - (1.0 - (veka * i.damping).min(1.0)) * look.bounce;
        Tune {
            intensity: i.intensity * look.relief,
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_vekas_look() {
        let t = Tune::of(&ControlTuning::default(), ControlKind::Button);
        assert_eq!(t.intensity, 1.0);
        assert_eq!(t.base, 1.0);
        assert_eq!(t.roundness, 1.0);
        assert!((t.damping - 0.82).abs() < 1e-6);
    }

    #[test]
    fn a_kind_look_replaces_the_global_one() {
        let tuning = ControlTuning::new()
            .all(ControlLook::default().relief(0.5))
            .set(ControlKind::Toggle, ControlLook::default().clarity(1.0));
        assert_eq!(Tune::of(&tuning, ControlKind::Button).intensity, 0.5);
        let toggle = Tune::of(&tuning, ControlKind::Toggle);
        assert_eq!(toggle.intensity, 1.0);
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
        let more = ControlTuning::new().all(ControlLook::default().bounce(2.0));
        assert!(Tune::of(&more, ControlKind::Menu).damping < 0.82);
    }

    #[test]
    fn names_round_trip() {
        for k in ControlKind::ALL {
            assert_eq!(ControlKind::from_name(k.name()), Some(k));
        }
    }
}
