//! The effects of symbols, as `.symbolEffect(…)` of SwiftUI: bounce, pulse, variable color, scale,
//! appear and disappear, wiggle, rotate, breathe, draw on and off, and the replace transition.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue(count: i32, searching: bool) -> Element {
//! VStack![
//!     // Once each time `count` changes.
//!     SystemImage("bell").symbol_effect_value(SymbolEffect::bounce(), count),
//!     // As long as `searching` is true.
//!     SystemImage("wifi").symbol_effect_active(SymbolEffect::variable_color().iterative(), searching),
//!     // Always, twice as fast, the layers one after the other.
//!     SystemImage("gearshape")
//!         .symbol_effect_with(SymbolEffect::rotate(), SymbolEffectOptions::default().speed(2.0)),
//!     // A new name replaces the old one with an animation.
//!     SystemImage(if searching { "bell.slash" } else { "bell" })
//!         .content_transition_symbol(ReplaceEffect::Magic),
//! ]
//! # }
//! ```
//!
//! Layers move by themselves (`.by_layer()`, the default of bounce, pulse, appear and draw), together
//! (`.whole_symbol()`) or one after the other (`.individually()`). Rotate and wiggle by layer move only the
//! layers that have a pivot (a fan's blades, `annotations.txt` or `Layer::pivot` for an app's symbols).
//! With "reduce motion", effects keep their fades and draws but do not move.

use std::f32::consts::{PI, TAU};

use veka_foundation::{Point, Transform2D};
use veka_symbols::{Glyph, LayerStyle, Role};

/// Which way a wiggle goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum WiggleDirection {
    #[default]
    Left,
    Right,
    Up,
    Down,
    Forward,
    Backward,
    Clockwise,
    CounterClockwise,
    /// Along an angle, in degrees (0: right, 90: down).
    Angle(f32),
}

/// What an effect does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SymbolEffectKind {
    Bounce {
        down: bool,
    },
    Pulse,
    VariableColor {
        cumulative: bool,
        reversing: bool,
        hide_inactive: bool,
    },
    Scale {
        down: bool,
    },
    Appear,
    Disappear,
    Wiggle(WiggleDirection),
    Rotate {
        counter_clockwise: bool,
    },
    Breathe {
        pulse: bool,
    },
    DrawOn,
    DrawOff,
}

/// Which layers move, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectScope {
    /// The effect's own choice: by layer for bounce, pulse, appear, disappear and draw.
    #[default]
    Default,
    /// Each layer (or group of layers) a little after the one before.
    ByLayer,
    /// The whole symbol at once.
    WholeSymbol,
    /// The layers one after the other, each waiting for the end of the one before (draw).
    Individually,
}

/// An effect, built as in SwiftUI: `SymbolEffect::bounce().down().by_layer()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymbolEffect {
    pub kind: SymbolEffectKind,
    pub scope: EffectScope,
}

impl SymbolEffect {
    const fn of(kind: SymbolEffectKind) -> Self {
        SymbolEffect {
            kind,
            scope: EffectScope::Default,
        }
    }

    /// A jump up (or down) and back.
    pub fn bounce() -> Self {
        Self::of(SymbolEffectKind::Bounce { down: false })
    }
    /// Layers that fade in and out.
    pub fn pulse() -> Self {
        Self::of(SymbolEffectKind::Pulse)
    }
    /// The variable layers light up one after the other (`wifi`, `speaker.wave.3`).
    pub fn variable_color() -> Self {
        Self::of(SymbolEffectKind::VariableColor {
            cumulative: false,
            reversing: false,
            hide_inactive: false,
        })
    }
    /// Bigger (or smaller) while active.
    pub fn scale() -> Self {
        Self::of(SymbolEffectKind::Scale { down: false })
    }
    /// Shows the symbol (hidden while not active).
    pub fn appear() -> Self {
        Self::of(SymbolEffectKind::Appear)
    }
    /// Hides the symbol (hidden while active).
    pub fn disappear() -> Self {
        Self::of(SymbolEffectKind::Disappear)
    }
    /// A short shake.
    pub fn wiggle() -> Self {
        Self::of(SymbolEffectKind::Wiggle(WiggleDirection::Left))
    }
    /// A turn.
    pub fn rotate() -> Self {
        Self::of(SymbolEffectKind::Rotate {
            counter_clockwise: false,
        })
    }
    /// A slow swell.
    pub fn breathe() -> Self {
        Self::of(SymbolEffectKind::Breathe { pulse: false })
    }
    /// The strokes draw themselves (shown while active).
    pub fn draw_on() -> Self {
        Self::of(SymbolEffectKind::DrawOn)
    }
    /// The strokes erase themselves (hidden while active).
    pub fn draw_off() -> Self {
        Self::of(SymbolEffectKind::DrawOff)
    }

    pub fn by_layer(mut self) -> Self {
        self.scope = EffectScope::ByLayer;
        self
    }
    pub fn whole_symbol(mut self) -> Self {
        self.scope = EffectScope::WholeSymbol;
        self
    }
    pub fn individually(mut self) -> Self {
        self.scope = EffectScope::Individually;
        self
    }

    /// Bounce up, scale up (the default).
    pub fn up(mut self) -> Self {
        match &mut self.kind {
            SymbolEffectKind::Bounce { down } | SymbolEffectKind::Scale { down } => *down = false,
            SymbolEffectKind::Wiggle(d) => *d = WiggleDirection::Up,
            _ => {}
        }
        self
    }
    /// Bounce down, scale down.
    pub fn down(mut self) -> Self {
        match &mut self.kind {
            SymbolEffectKind::Bounce { down } | SymbolEffectKind::Scale { down } => *down = true,
            SymbolEffectKind::Wiggle(d) => *d = WiggleDirection::Down,
            _ => {}
        }
        self
    }
    fn wiggle_to(mut self, dir: WiggleDirection) -> Self {
        if let SymbolEffectKind::Wiggle(d) = &mut self.kind {
            *d = dir;
        }
        self
    }
    pub fn left(self) -> Self {
        self.wiggle_to(WiggleDirection::Left)
    }
    pub fn right(self) -> Self {
        self.wiggle_to(WiggleDirection::Right)
    }
    pub fn forward(self) -> Self {
        self.wiggle_to(WiggleDirection::Forward)
    }
    pub fn backward(self) -> Self {
        self.wiggle_to(WiggleDirection::Backward)
    }
    /// A wiggle along an angle, in degrees (0: right, 90: down).
    pub fn custom_angle(self, degrees: f32) -> Self {
        self.wiggle_to(WiggleDirection::Angle(degrees))
    }
    /// Rotate (or wiggle) clockwise.
    pub fn clockwise(mut self) -> Self {
        match &mut self.kind {
            SymbolEffectKind::Rotate { counter_clockwise } => *counter_clockwise = false,
            SymbolEffectKind::Wiggle(d) => *d = WiggleDirection::Clockwise,
            _ => {}
        }
        self
    }
    /// Rotate (or wiggle) counterclockwise.
    pub fn counter_clockwise(mut self) -> Self {
        match &mut self.kind {
            SymbolEffectKind::Rotate { counter_clockwise } => *counter_clockwise = true,
            SymbolEffectKind::Wiggle(d) => *d = WiggleDirection::CounterClockwise,
            _ => {}
        }
        self
    }
    /// Variable color: one layer lit at a time (the default).
    pub fn iterative(mut self) -> Self {
        if let SymbolEffectKind::VariableColor { cumulative, .. } = &mut self.kind {
            *cumulative = false;
        }
        self
    }
    /// Variable color: the layers stay lit until all are.
    pub fn cumulative(mut self) -> Self {
        if let SymbolEffectKind::VariableColor { cumulative, .. } = &mut self.kind {
            *cumulative = true;
        }
        self
    }
    /// Variable color: back and forth.
    pub fn reversing(mut self) -> Self {
        if let SymbolEffectKind::VariableColor { reversing, .. } = &mut self.kind {
            *reversing = true;
        }
        self
    }
    /// Variable color: the layers not lit are hidden instead of dimmed.
    pub fn hide_inactive_layers(mut self) -> Self {
        if let SymbolEffectKind::VariableColor { hide_inactive, .. } = &mut self.kind {
            *hide_inactive = true;
        }
        self
    }
    /// Breathe: the secondary layers also fade.
    pub fn pulse_variant(mut self) -> Self {
        if let SymbolEffectKind::Breathe { pulse } = &mut self.kind {
            *pulse = true;
        }
        self
    }

    /// An effect by its name as in SwiftUI, with dots: `"bounce"`, `"bounce.down.byLayer"`,
    /// `"variableColor.iterative.reversing"`, `"wiggle.clockwise"`, `"breathe.pulse"`, `"drawOn"`.
    pub fn from_name(name: &str) -> Option<Self> {
        let mut words = name.split('.');
        let mut e = match words.next()? {
            "bounce" => Self::bounce(),
            "pulse" => Self::pulse(),
            "variableColor" => Self::variable_color(),
            "scale" => Self::scale(),
            "appear" => Self::appear(),
            "disappear" => Self::disappear(),
            "wiggle" => Self::wiggle(),
            "rotate" => Self::rotate(),
            "breathe" => Self::breathe(),
            "drawOn" => Self::draw_on(),
            "drawOff" => Self::draw_off(),
            _ => return None,
        };
        for w in words {
            e = match w {
                "up" => e.up(),
                "down" => e.down(),
                "left" => e.left(),
                "right" => e.right(),
                "forward" => e.forward(),
                "backward" => e.backward(),
                "clockwise" => e.clockwise(),
                "counterClockwise" => e.counter_clockwise(),
                "iterative" => e.iterative(),
                "cumulative" => e.cumulative(),
                "reversing" => e.reversing(),
                "hideInactiveLayers" => e.hide_inactive_layers(),
                "wholeSymbol" => e.whole_symbol(),
                "dimInactiveLayers" | "nonReversing" | "plain" => e,
                "pulse" => e.pulse_variant(),
                "byLayer" => e.by_layer(),
                "individually" => e.individually(),
                _ => return None,
            };
        }
        Some(e)
    }

    /// The names `from_name` reads, for the schema.
    pub const NAMES: &'static [&'static str] = &[
        "bounce",
        "bounce.byLayer",
        "bounce.wholeSymbol",
        "bounce.up",
        "bounce.up.byLayer",
        "bounce.up.wholeSymbol",
        "bounce.down",
        "bounce.down.byLayer",
        "bounce.down.wholeSymbol",
        "pulse",
        "pulse.byLayer",
        "pulse.wholeSymbol",
        "variableColor",
        "variableColor.reversing",
        "variableColor.nonReversing",
        "variableColor.hideInactiveLayers",
        "variableColor.hideInactiveLayers.reversing",
        "variableColor.hideInactiveLayers.nonReversing",
        "variableColor.dimInactiveLayers",
        "variableColor.dimInactiveLayers.reversing",
        "variableColor.dimInactiveLayers.nonReversing",
        "variableColor.iterative",
        "variableColor.iterative.reversing",
        "variableColor.iterative.nonReversing",
        "variableColor.iterative.hideInactiveLayers",
        "variableColor.iterative.hideInactiveLayers.reversing",
        "variableColor.iterative.hideInactiveLayers.nonReversing",
        "variableColor.iterative.dimInactiveLayers",
        "variableColor.iterative.dimInactiveLayers.reversing",
        "variableColor.iterative.dimInactiveLayers.nonReversing",
        "variableColor.cumulative",
        "variableColor.cumulative.reversing",
        "variableColor.cumulative.nonReversing",
        "variableColor.cumulative.hideInactiveLayers",
        "variableColor.cumulative.hideInactiveLayers.reversing",
        "variableColor.cumulative.hideInactiveLayers.nonReversing",
        "variableColor.cumulative.dimInactiveLayers",
        "variableColor.cumulative.dimInactiveLayers.reversing",
        "variableColor.cumulative.dimInactiveLayers.nonReversing",
        "scale",
        "scale.byLayer",
        "scale.wholeSymbol",
        "scale.up",
        "scale.up.byLayer",
        "scale.up.wholeSymbol",
        "scale.down",
        "scale.down.byLayer",
        "scale.down.wholeSymbol",
        "appear",
        "appear.byLayer",
        "appear.wholeSymbol",
        "disappear",
        "disappear.byLayer",
        "disappear.wholeSymbol",
        "wiggle",
        "wiggle.byLayer",
        "wiggle.wholeSymbol",
        "wiggle.left",
        "wiggle.left.byLayer",
        "wiggle.left.wholeSymbol",
        "wiggle.right",
        "wiggle.right.byLayer",
        "wiggle.right.wholeSymbol",
        "wiggle.up",
        "wiggle.up.byLayer",
        "wiggle.up.wholeSymbol",
        "wiggle.down",
        "wiggle.down.byLayer",
        "wiggle.down.wholeSymbol",
        "wiggle.forward",
        "wiggle.forward.byLayer",
        "wiggle.forward.wholeSymbol",
        "wiggle.backward",
        "wiggle.backward.byLayer",
        "wiggle.backward.wholeSymbol",
        "wiggle.clockwise",
        "wiggle.clockwise.byLayer",
        "wiggle.clockwise.wholeSymbol",
        "wiggle.counterClockwise",
        "wiggle.counterClockwise.byLayer",
        "wiggle.counterClockwise.wholeSymbol",
        "rotate",
        "rotate.byLayer",
        "rotate.wholeSymbol",
        "rotate.clockwise",
        "rotate.clockwise.byLayer",
        "rotate.clockwise.wholeSymbol",
        "rotate.counterClockwise",
        "rotate.counterClockwise.byLayer",
        "rotate.counterClockwise.wholeSymbol",
        "breathe",
        "breathe.byLayer",
        "breathe.wholeSymbol",
        "breathe.plain",
        "breathe.plain.byLayer",
        "breathe.plain.wholeSymbol",
        "breathe.pulse",
        "breathe.pulse.byLayer",
        "breathe.pulse.wholeSymbol",
        "drawOn",
        "drawOn.byLayer",
        "drawOn.wholeSymbol",
        "drawOn.individually",
        "drawOff",
        "drawOff.byLayer",
        "drawOff.wholeSymbol",
        "drawOff.individually",
    ];

    /// Whether the effect is a state (shown, hidden, bigger) rather than a motion that plays.
    pub fn is_state(&self) -> bool {
        matches!(
            self.kind,
            SymbolEffectKind::Scale { .. }
                | SymbolEffectKind::Appear
                | SymbolEffectKind::Disappear
                | SymbolEffectKind::DrawOn
                | SymbolEffectKind::DrawOff
        )
    }

    fn scope(&self) -> EffectScope {
        match (self.scope, self.kind) {
            (EffectScope::Default, SymbolEffectKind::Bounce { .. })
            | (EffectScope::Default, SymbolEffectKind::Pulse)
            | (EffectScope::Default, SymbolEffectKind::Appear)
            | (EffectScope::Default, SymbolEffectKind::Disappear)
            | (EffectScope::Default, SymbolEffectKind::DrawOn)
            | (EffectScope::Default, SymbolEffectKind::DrawOff) => EffectScope::ByLayer,
            (EffectScope::Default, _) => EffectScope::WholeSymbol,
            (s, _) => s,
        }
    }

    /// How long one play lasts at speed 1, in seconds.
    pub fn duration(&self) -> f32 {
        match self.kind {
            SymbolEffectKind::Bounce { .. } => 0.5,
            SymbolEffectKind::Pulse => 1.0,
            SymbolEffectKind::VariableColor { .. } => 1.2,
            SymbolEffectKind::Scale { .. } => 0.3,
            SymbolEffectKind::Appear | SymbolEffectKind::Disappear => 0.35,
            SymbolEffectKind::Wiggle(_) => 0.6,
            SymbolEffectKind::Rotate { .. } => 1.0,
            SymbolEffectKind::Breathe { .. } => 1.6,
            SymbolEffectKind::DrawOn | SymbolEffectKind::DrawOff => 0.6,
        }
    }
}

/// How many times an effect plays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum EffectRepeat {
    /// The effect's own: once for a change of value, again and again while active.
    #[default]
    Default,
    /// Once, even while active.
    NonRepeating,
    /// This many times.
    Count(u32),
    /// Without end while active, with no pause.
    Continuous,
    /// This many times (`None`: without end), with a pause between, in seconds.
    Periodic { count: Option<u32>, delay: f32 },
}

/// How an effect plays, as `SymbolEffectOptions` of SwiftUI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymbolEffectOptions {
    pub speed: f32,
    pub repeat: EffectRepeat,
}

impl Default for SymbolEffectOptions {
    fn default() -> Self {
        SymbolEffectOptions {
            speed: 1.0,
            repeat: EffectRepeat::Default,
        }
    }
}

impl SymbolEffectOptions {
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed.max(0.01);
        self
    }
    pub fn repeat(mut self, count: u32) -> Self {
        self.repeat = EffectRepeat::Count(count.max(1));
        self
    }
    pub fn repeating(mut self) -> Self {
        self.repeat = EffectRepeat::Continuous;
        self
    }
    pub fn non_repeating(mut self) -> Self {
        self.repeat = EffectRepeat::NonRepeating;
        self
    }
    pub fn periodic(mut self, count: Option<u32>, delay: f32) -> Self {
        self.repeat = EffectRepeat::Periodic {
            count,
            delay: delay.max(0.0),
        };
        self
    }
}

/// When an effect plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectTrigger {
    /// While `true` (and always for `.symbol_effect(…)`).
    Active(bool),
    /// Each time the value (its hash) changes.
    Value(u64),
}

/// An effect on the symbols of a subtree, in the environment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectSpec {
    pub effect: SymbolEffect,
    pub options: SymbolEffectOptions,
    pub trigger: EffectTrigger,
}

/// How a symbol replaces another when its name changes, as `.contentTransition(.symbolEffect(.replace))`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReplaceEffect {
    /// The old one shrinks away, the new one grows in.
    #[default]
    DownUp,
    /// The old one goes up, the new one comes up from below.
    UpUp,
    /// The old one is gone at once, the new one grows in.
    OffUp,
    /// The layers both share stay; the others are replaced, and new strokes draw themselves
    /// (`bell` → `bell.slash`).
    Magic,
}

impl ReplaceEffect {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "replace" | "replace.downUp" | "replace.byLayer" | "replace.wholeSymbol" => Self::DownUp,
            "replace.upUp" => Self::UpUp,
            "replace.offUp" => Self::OffUp,
            "replace.magic" | "magic" => Self::Magic,
            _ => return None,
        })
    }

    pub const NAMES: &'static [&'static str] = &[
        "replace",
        "replace.downUp",
        "replace.upUp",
        "replace.offUp",
        "replace.magic",
    ];

    /// Seconds.
    pub const DURATION: f32 = 0.4;
}

/// How one layer is drawn in a frame of the effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerMotion {
    /// On the 24 × 24 grid.
    pub transform: Transform2D,
    pub opacity: f32,
    /// The part of its strokes drawn, from 0 to 1.
    pub trim: (f32, f32),
    /// Variable color: how lit it is (0: inactive, 1: lit); `None`: as the variable value says.
    pub lit: Option<f32>,
    /// Inactive layers are hidden instead of dimmed.
    pub hide_inactive: bool,
}

impl Default for LayerMotion {
    fn default() -> Self {
        LayerMotion {
            transform: Transform2D::IDENTITY,
            opacity: 1.0,
            trim: (0.0, 1.0),
            lit: None,
            hide_inactive: false,
        }
    }
}

impl LayerMotion {
    pub fn is_still(&self) -> bool {
        *self == LayerMotion::default()
    }

    fn combine(&mut self, other: LayerMotion) {
        self.transform = self.transform.then(&other.transform);
        self.opacity *= other.opacity;
        self.trim = (self.trim.0.max(other.trim.0), self.trim.1.min(other.trim.1));
        if other.lit.is_some() {
            self.lit = other.lit;
            self.hide_inactive = other.hide_inactive;
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `m` around `p`.
fn around(p: Point, m: Transform2D) -> Transform2D {
    Transform2D::translation(-p.x, -p.y)
        .then(&m)
        .then(&Transform2D::translation(p.x, p.y))
}

const CENTER: Point = Point::new(12.0, 12.0);
const BOTTOM: Point = Point::new(12.0, 21.0);

/// The stagger between layers of an effect by layer, in seconds at speed 1.
const STAGGER: f32 = 0.08;

/// The motion units of a glyph: layers of the same group move together.
fn units(glyph: &Glyph) -> (Vec<usize>, usize) {
    let mut unit_of = Vec::with_capacity(glyph.layers.len());
    let mut groups: Vec<u8> = Vec::new();
    let mut next = 0;
    for l in &glyph.layers {
        match l.group {
            Some(g) => {
                let i = match groups.iter().position(|x| *x == g) {
                    Some(i) => i,
                    None => {
                        groups.push(g);
                        usize::MAX
                    }
                };
                if i == usize::MAX {
                    unit_of.push(next);
                    next += 1;
                } else {
                    // The unit of the first layer of that group.
                    let first = glyph
                        .layers
                        .iter()
                        .position(|o| o.group == Some(g))
                        .map(|k| unit_of[k])
                        .unwrap_or(next);
                    unit_of.push(first);
                }
            }
            None => {
                unit_of.push(next);
                next += 1;
            }
        }
    }
    (unit_of, next.max(1))
}

/// How long the whole effect takes once on `glyph`, with its stagger, in seconds at speed 1.
pub fn play_length(effect: &SymbolEffect, glyph: &Glyph) -> f32 {
    let (_, n) = units(glyph);
    match effect.scope() {
        EffectScope::ByLayer => effect.duration() + STAGGER * (n.saturating_sub(1)) as f32,
        EffectScope::Individually => effect.duration() * 0.6 * n as f32,
        _ => effect.duration(),
    }
}

/// The motion of every layer of `glyph` for `effect` at `time` seconds into one play (scaled by the
/// speed already), or, for a state effect, at `amount` of its state (0 off, 1 on). `still`: with "reduce
/// motion", nothing moves.
pub fn motion(effect: &SymbolEffect, glyph: &Glyph, time: f32, amount: f32, still: bool) -> Vec<LayerMotion> {
    let (unit_of, n) = units(glyph);
    let scope = effect.scope();
    let d = effect.duration();
    let has_pivots = glyph.layers.iter().any(|l| l.pivot.is_some());
    let has_secondary = glyph.layers.iter().any(|l| l.role != Role::Primary);
    let variable: Vec<usize> = {
        let v: Vec<usize> = (0..glyph.layers.len())
            .filter(|&k| glyph.layers[k].variable.is_some())
            .collect();
        if v.is_empty() {
            (0..glyph.layers.len()).collect()
        } else {
            let mut v = v;
            v.sort_by_key(|&k| glyph.layers[k].variable);
            v
        }
    };
    glyph
        .layers
        .iter()
        .enumerate()
        .map(|(k, layer)| {
            let unit = unit_of[k];
            // This layer's progress, 0 to 1.
            let p = match scope {
                EffectScope::ByLayer => (time - STAGGER * unit as f32) / d,
                EffectScope::Individually => {
                    let total = d * 0.6 * n as f32;
                    (time / total) * n as f32 - unit as f32
                }
                _ => time / d,
            }
            .clamp(0.0, 1.0);
            // A state's amount, by layer as well.
            let a = match scope {
                EffectScope::ByLayer => {
                    let spread = STAGGER * (n.saturating_sub(1)) as f32 / d;
                    ((amount * (1.0 + spread)) - spread * unit as f32 / (n.max(2) - 1).max(1) as f32)
                        .clamp(0.0, 1.0)
                }
                EffectScope::Individually => (amount * n as f32 - unit as f32).clamp(0.0, 1.0),
                _ => amount.clamp(0.0, 1.0),
            };
            let mut m = LayerMotion::default();
            match effect.kind {
                SymbolEffectKind::Bounce { down } => {
                    let bump = (PI * p).sin() * (1.0 - 0.35 * p);
                    let dy = if down { 3.0 } else { -4.0 } * bump;
                    let squash = 1.0 - 0.07 * (TAU * p).sin().max(0.0) * if down { -1.0 } else { 1.0 };
                    m.transform = around(BOTTOM, Transform2D::scale(1.0 / squash.max(0.5), squash))
                        .then(&Transform2D::translation(0.0, dy));
                }
                SymbolEffectKind::Pulse => {
                    let affected =
                        !has_secondary || layer.role != Role::Primary || scope == EffectScope::WholeSymbol;
                    if affected {
                        m.opacity = 1.0 - 0.7 * (PI * p).sin().powi(2);
                    }
                }
                SymbolEffectKind::VariableColor {
                    cumulative,
                    reversing,
                    hide_inactive,
                } => {
                    if let Some(i) = variable.iter().position(|&v| v == k) {
                        let count = variable.len() as f32;
                        let q = if reversing {
                            1.0 - (1.0 - 2.0 * (time / d).fract()).abs()
                        } else {
                            (time / d).fract()
                        };
                        let step = q * (count + 1.0);
                        let lit = if cumulative {
                            ((step - i as f32).clamp(0.0, 1.0) > 0.0) as u8 as f32
                        } else {
                            let dist = (step - 1.0 - i as f32).abs();
                            (1.0 - dist).clamp(0.0, 1.0)
                        };
                        m.lit = Some(lit);
                        m.hide_inactive = hide_inactive;
                    }
                }
                SymbolEffectKind::Scale { down } => {
                    let s = 1.0 + if down { -0.18 } else { 0.2 } * smooth(a);
                    m.transform = around(CENTER, Transform2D::scale(s, s));
                }
                SymbolEffectKind::Appear | SymbolEffectKind::Disappear => {
                    // `a`: how shown it is.
                    let shown = if effect.kind == SymbolEffectKind::Appear {
                        a
                    } else {
                        1.0 - a
                    };
                    let s = 1.0 - 0.6 * (1.0 - smooth(shown));
                    m.transform = around(CENTER, Transform2D::scale(s, s));
                    m.opacity = smooth(shown);
                }
                SymbolEffectKind::Wiggle(dir) => {
                    let w = (2.0 * TAU * p).sin() * (1.0 - p);
                    let moves = scope != EffectScope::ByLayer || !has_pivots || layer.pivot.is_some();
                    if moves {
                        let pivot = if scope == EffectScope::ByLayer {
                            layer.pivot.unwrap_or(CENTER)
                        } else {
                            CENTER
                        };
                        m.transform = match dir {
                            WiggleDirection::Clockwise | WiggleDirection::Forward => {
                                around(pivot, Transform2D::rotation(0.3 * w))
                            }
                            WiggleDirection::CounterClockwise | WiggleDirection::Backward => {
                                around(pivot, Transform2D::rotation(-0.3 * w))
                            }
                            other => {
                                let angle: f32 = match other {
                                    WiggleDirection::Left => 180.0,
                                    WiggleDirection::Right => 0.0,
                                    WiggleDirection::Up => 270.0,
                                    WiggleDirection::Down => 90.0,
                                    WiggleDirection::Angle(a) => a,
                                    _ => 0.0,
                                };
                                let (s, c) = angle.to_radians().sin_cos();
                                Transform2D::translation(3.0 * w * c, 3.0 * w * s)
                            }
                        };
                    }
                }
                SymbolEffectKind::Rotate { counter_clockwise } => {
                    let moves = scope != EffectScope::ByLayer || !has_pivots || layer.pivot.is_some();
                    if moves {
                        let pivot = if scope == EffectScope::ByLayer {
                            layer.pivot.unwrap_or(CENTER)
                        } else {
                            CENTER
                        };
                        let turn = TAU * smooth(p) * if counter_clockwise { -1.0 } else { 1.0 };
                        m.transform = around(pivot, Transform2D::rotation(turn));
                    }
                }
                SymbolEffectKind::Breathe { pulse } => {
                    let b = (PI * p).sin().powi(2);
                    let s = 1.0 + 0.15 * b;
                    m.transform = around(CENTER, Transform2D::scale(s, s));
                    if pulse && layer.role != Role::Primary {
                        m.opacity = 1.0 - 0.65 * b;
                    }
                }
                SymbolEffectKind::DrawOn | SymbolEffectKind::DrawOff => {
                    let shown = if effect.kind == SymbolEffectKind::DrawOn {
                        a
                    } else {
                        1.0 - a
                    };
                    match layer.style {
                        LayerStyle::Stroke | LayerStyle::Gap { .. } => {
                            m.trim = if effect.kind == SymbolEffectKind::DrawOn {
                                (0.0, smooth(shown))
                            } else {
                                (1.0 - smooth(shown), 1.0)
                            };
                        }
                        _ => m.opacity = smooth(shown),
                    }
                }
            }
            if still {
                m.transform = Transform2D::IDENTITY;
            }
            m
        })
        .collect()
}

/// The motions of a replace at `p` (0 to 1): the old symbol's layers, then the new one's.
pub fn replace_motion(
    style: ReplaceEffect,
    old: &Glyph,
    new: &Glyph,
    p: f32,
    still: bool,
) -> (Vec<LayerMotion>, Vec<LayerMotion>) {
    let out = |q: f32, up: bool| {
        let q = smooth(q);
        let mut m = LayerMotion {
            opacity: 1.0 - q,
            ..Default::default()
        };
        if !still {
            let s = 1.0 - 0.6 * q;
            m.transform = around(CENTER, Transform2D::scale(s, s));
            if up {
                m.transform = m.transform.then(&Transform2D::translation(0.0, -6.0 * q));
            }
        }
        m
    };
    let into = |q: f32, from_below: bool| {
        let q = smooth(q);
        let mut m = LayerMotion {
            opacity: q,
            ..Default::default()
        };
        if !still {
            let s = 1.0 - 0.6 * (1.0 - q);
            m.transform = around(CENTER, Transform2D::scale(s, s));
            if from_below {
                m.transform = m.transform.then(&Transform2D::translation(0.0, 6.0 * (1.0 - q)));
            }
        }
        m
    };
    // The old leaves in the first 60 %, the new comes in the last 70 %.
    let (po, pn) = ((p / 0.6).clamp(0.0, 1.0), ((p - 0.3) / 0.7).clamp(0.0, 1.0));
    match style {
        ReplaceEffect::DownUp => (
            old.layers.iter().map(|_| out(po, false)).collect(),
            new.layers.iter().map(|_| into(pn, false)).collect(),
        ),
        ReplaceEffect::UpUp => (
            old.layers.iter().map(|_| out(po, true)).collect(),
            new.layers.iter().map(|_| into(pn, true)).collect(),
        ),
        ReplaceEffect::OffUp => (
            old.layers
                .iter()
                .map(|_| LayerMotion {
                    opacity: 0.0,
                    ..Default::default()
                })
                .collect(),
            new.layers.iter().map(|_| into(p, false)).collect(),
        ),
        ReplaceEffect::Magic => {
            let shared =
                |l: &veka_symbols::Layer, others: &Glyph| others.layers.iter().any(|o| o.path == l.path);
            let olds = old
                .layers
                .iter()
                .map(|l| {
                    if shared(l, new) {
                        // Drawn by the new symbol.
                        LayerMotion {
                            opacity: 0.0,
                            ..Default::default()
                        }
                    } else {
                        out(po, false)
                    }
                })
                .collect();
            let news = new
                .layers
                .iter()
                .map(|l| {
                    if shared(l, old) {
                        LayerMotion::default()
                    } else if matches!(l.style, LayerStyle::Stroke | LayerStyle::Gap { .. }) {
                        LayerMotion {
                            trim: (0.0, smooth(pn)),
                            ..Default::default()
                        }
                    } else {
                        into(pn, false)
                    }
                })
                .collect();
            (olds, news)
        }
    }
}

/// One frame of all the effects on a glyph.
pub(crate) fn combine(frames: impl IntoIterator<Item = Vec<LayerMotion>>, layers: usize) -> Vec<LayerMotion> {
    let mut out = vec![LayerMotion::default(); layers];
    for f in frames {
        for (o, m) in out.iter_mut().zip(f) {
            o.combine(m);
        }
    }
    out
}

// --- Playing ---------------------------------------------------------------------------------------

/// The pause between two plays of an effect repeated while active, in seconds at speed 1.
fn default_delay(effect: &SymbolEffect) -> f32 {
    match effect.kind {
        SymbolEffectKind::Bounce { .. } | SymbolEffectKind::Wiggle(_) => 0.35,
        _ => 0.0,
    }
}

/// One effect on one symbol, as it plays.
#[derive(Clone, Debug, Default)]
struct Run {
    spec: Option<EffectSpec>,
    last_value: Option<u64>,
    /// A play starts at the next frame.
    pending: bool,
    /// When the plays started.
    start: Option<f64>,
    /// The play after which it stops (the effect stopped being active).
    stop_after: Option<u32>,
    /// Seconds into the current play, at speed 1.
    local: f32,
    /// A state's amount, 0 (off) to 1 (on).
    amount: f32,
    last_tick: Option<f64>,
}

impl Run {
    fn new(spec: EffectSpec) -> Self {
        let mut run = Run {
            spec: Some(spec),
            ..Default::default()
        };
        match spec.trigger {
            EffectTrigger::Value(v) => run.last_value = Some(v),
            EffectTrigger::Active(on) => {
                if spec.effect.is_state() {
                    // A state shown from the start is not animated in.
                    run.amount = on as u8 as f32;
                } else {
                    run.pending = on;
                }
            }
        }
        run
    }

    /// A state effect that follows `isActive`, rather than a motion that plays.
    fn follows_state(&self) -> bool {
        self.spec
            .is_some_and(|s| s.effect.is_state() && matches!(s.trigger, EffectTrigger::Active(_)))
    }

    fn update(&mut self, spec: EffectSpec) {
        if !self.busy() {
            // Idle until now: the next frame starts from here, not from the last one.
            self.last_tick = None;
        }
        match spec.trigger {
            EffectTrigger::Value(v) => {
                if self.last_value != Some(v) {
                    self.pending = true;
                    self.stop_after = None;
                }
                self.last_value = Some(v);
            }
            EffectTrigger::Active(on) => {
                if on {
                    self.stop_after = None;
                    if !spec.effect.is_state() && self.start.is_none() {
                        self.pending = true;
                    }
                } else {
                    self.pending = false;
                }
            }
        }
        self.spec = Some(spec);
    }

    fn busy(&self) -> bool {
        if self.pending || self.start.is_some() {
            return true;
        }
        match self.spec {
            Some(s) if self.follows_state() => {
                let target = matches!(s.trigger, EffectTrigger::Active(true)) as u8 as f32;
                self.amount != target
            }
            _ => false,
        }
    }

    /// Brings the run to `now`; whether it still moves.
    fn tick(&mut self, now: f64, glyph: &Glyph) -> bool {
        let Some(spec) = self.spec else { return false };
        let dt = (now - self.last_tick.unwrap_or(now)).max(0.0) as f32;
        self.last_tick = Some(now);
        let speed = spec.options.speed.max(0.01);
        if self.follows_state() {
            let target = matches!(spec.trigger, EffectTrigger::Active(true)) as u8 as f32;
            let step = dt * speed / spec.effect.duration();
            self.amount = if self.amount < target {
                (self.amount + step).min(target)
            } else {
                (self.amount - step).max(target)
            };
            return self.amount != target;
        }
        if self.pending {
            self.pending = false;
            self.start = Some(now);
        }
        let Some(start) = self.start else { return false };
        let len = play_length(&spec.effect, glyph);
        let by_value = matches!(spec.trigger, EffectTrigger::Value(_));
        let (limit, delay) = match spec.options.repeat {
            EffectRepeat::Default if by_value => (Some(1), 0.0),
            EffectRepeat::Default => (None, default_delay(&spec.effect)),
            EffectRepeat::NonRepeating => (Some(1), 0.0),
            EffectRepeat::Count(n) => (Some(n.max(1)), default_delay(&spec.effect)),
            EffectRepeat::Continuous => (None, 0.0),
            EffectRepeat::Periodic { count, delay } => (count, delay),
        };
        let t = ((now - start) as f32 * speed).max(0.0);
        let period = (len + delay).max(1e-3);
        let index = (t / period).floor() as u32;
        if matches!(spec.trigger, EffectTrigger::Active(false)) && self.stop_after.is_none() {
            self.stop_after = Some(index + 1);
        }
        let limit = match (limit, self.stop_after) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if limit.is_some_and(|l| index >= l) {
            self.start = None;
            self.local = 0.0;
            self.amount = 0.0;
            return false;
        }
        self.local = (t - index as f32 * period).min(len);
        if spec.effect.is_state() {
            let x = self.local / len.max(1e-3);
            self.amount = match spec.effect.kind {
                // Played by a value, appear and draw on show the symbol coming in.
                SymbolEffectKind::Appear | SymbolEffectKind::DrawOn => x,
                // The others go on, then off again.
                _ => (PI * x).sin(),
            };
        }
        true
    }

    fn frame(&self, glyph: &Glyph, still: bool) -> Option<Vec<LayerMotion>> {
        let spec = self.spec?;
        if self.follows_state() {
            return Some(motion(&spec.effect, glyph, 0.0, self.amount, still));
        }
        self.start?;
        Some(motion(&spec.effect, glyph, self.local, self.amount, still))
    }
}

/// The effects and the replace transition of one symbol, as they play.
#[derive(Default)]
pub(crate) struct Effects {
    runs: Vec<Run>,
    glyph: Option<std::sync::Arc<Glyph>>,
    old: Option<std::sync::Arc<Glyph>>,
    replace: ReplaceEffect,
    replace_pending: bool,
    replace_start: Option<f64>,
    replace_p: f32,
}

/// What a symbol draws in a frame of its effects.
pub(crate) struct Frame {
    pub motions: Option<Vec<LayerMotion>>,
    /// The symbol being replaced, and its motions.
    pub old: Option<(std::sync::Arc<Glyph>, Vec<LayerMotion>)>,
}

impl Effects {
    /// At layout: takes the effects of the environment and the symbol shown; whether frames are needed.
    pub fn layout(
        &mut self,
        specs: &[EffectSpec],
        glyph: Option<std::sync::Arc<Glyph>>,
        transition: Option<ReplaceEffect>,
    ) -> bool {
        self.runs.truncate(specs.len());
        for (k, spec) in specs.iter().enumerate() {
            match self.runs.get_mut(k) {
                Some(run)
                    if run
                        .spec
                        .is_some_and(|s| s.effect == spec.effect && s.options == spec.options) =>
                {
                    run.update(*spec)
                }
                Some(run) => *run = Run::new(*spec),
                None => self.runs.push(Run::new(*spec)),
            }
        }
        let same = match (&self.glyph, &glyph) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            if let (Some(prev), Some(style), Some(_)) = (self.glyph.take(), transition, glyph.as_ref()) {
                self.old = Some(prev);
                self.replace = style;
                self.replace_pending = true;
                self.replace_p = 0.0;
            }
            self.glyph = glyph;
        }
        self.replace_pending || self.replace_start.is_some() || self.runs.iter().any(Run::busy)
    }

    /// A frame at `now`; whether it still moves.
    pub fn tick(&mut self, now: f64) -> bool {
        let Some(glyph) = self.glyph.clone() else {
            return false;
        };
        let mut active = false;
        for run in &mut self.runs {
            active |= run.tick(now, &glyph);
        }
        if self.replace_pending {
            self.replace_pending = false;
            self.replace_start = Some(now);
        }
        if let Some(start) = self.replace_start {
            self.replace_p = ((now - start) as f32 / ReplaceEffect::DURATION).clamp(0.0, 1.0);
            if self.replace_p >= 1.0 {
                self.replace_start = None;
                self.old = None;
            } else {
                active = true;
            }
        }
        active
    }

    /// How `glyph` (the symbol shown) is drawn now.
    pub fn frame(&self, glyph: &Glyph, still: bool) -> Frame {
        let layers = glyph.layers.len();
        let mut frames: Vec<Vec<LayerMotion>> =
            self.runs.iter().filter_map(|r| r.frame(glyph, still)).collect();
        let mut old = None;
        if let Some(prev) = &self.old {
            let (o, n) = replace_motion(self.replace, prev, glyph, self.replace_p, still);
            frames.push(n);
            old = Some((prev.clone(), o));
        }
        let motions = (!frames.is_empty())
            .then(|| combine(frames, layers))
            .filter(|m| old.is_some() || m.iter().any(|l| !l.is_still()));
        Frame { motions, old }
    }
}
