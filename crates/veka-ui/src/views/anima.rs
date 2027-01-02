//! Anima in views: animatable visual modifiers (`opacity`, `offset`, `scale_effect`, `rotation_effect`),
//! `.animation(spec, value)`, `.transition()`, and the animatable values of paints.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use veka_anima::{AnimatableData, AnimatableReader, Animation, Transition};
use veka_colora::{Gradient, Ink, Paint, UnitPoint};
use veka_foundation::{Color, Rect, Transform2D};
use veka_graphics::{CornerRadii, DrawCommand, Shape};

use crate::element::{Action, Element};
use crate::env::Environment;
use crate::primitive::{PaintCx, Primitive};

// --- Peintures animables -----------------------------------------------------------------------

fn push_unit(d: &mut AnimatableData, p: UnitPoint) {
    d.push(p.x).push(p.y);
}

fn read_unit(r: &mut AnimatableReader<'_>) -> UnitPoint {
    UnitPoint::new(r.f32(), r.f32())
}

fn push_gradient(d: &mut AnimatableData, g: &Gradient) {
    d.mark(g.stops.len() as u64).mark(g.space as u64);
    for s in &g.stops {
        d.push_color(s.ink.color().unwrap_or(Color::Clear))
            .push(s.location);
    }
}

fn read_gradient(g: &mut Gradient, r: &mut AnimatableReader<'_>) {
    for s in &mut g.stops {
        s.ink = Ink::Color(r.color());
        s.location = r.f32();
    }
}

/// The animatable values of a **resolved** paint (without tokens): colors, stops, points.
pub(crate) fn push_paint(d: &mut AnimatableData, p: &Paint) {
    match p {
        Paint::Solid(c) => {
            d.mark(1).push_color(*c);
        }
        Paint::Linear(l) => {
            d.mark(2);
            push_gradient(d, &l.gradient);
            push_unit(d, l.start);
            push_unit(d, l.end);
        }
        Paint::Radial(g) => {
            d.mark(3);
            push_gradient(d, &g.gradient);
            push_unit(d, g.center);
            d.push(g.start_radius).push(g.end_radius);
        }
        Paint::Elliptical(g) => {
            d.mark(4);
            push_gradient(d, &g.gradient);
            push_unit(d, g.center);
            d.push(g.start_fraction).push(g.end_fraction);
        }
        Paint::Angular(g) => {
            d.mark(5);
            push_gradient(d, &g.gradient);
            push_unit(d, g.center);
            d.push(g.start_angle).push(g.end_angle);
        }
        Paint::Mesh(m) => {
            d.mark(6)
                .mark(m.width as u64)
                .mark(m.height as u64)
                .mark(m.space as u64);
            for p in &m.points {
                push_unit(d, p.position);
                d.push_color(p.ink.color().unwrap_or(Color::Clear));
            }
        }
        Paint::Token(..) => {
            d.mark(7);
        }
    }
}

/// Reads a paint written by [`push_paint`] back; `template` gives its shape (the target).
pub(crate) fn read_paint(template: &Paint, r: &mut AnimatableReader<'_>) -> Paint {
    let mut p = template.clone();
    match &mut p {
        Paint::Solid(c) => *c = r.color(),
        Paint::Linear(l) => {
            read_gradient(&mut l.gradient, r);
            l.start = read_unit(r);
            l.end = read_unit(r);
        }
        Paint::Radial(g) => {
            read_gradient(&mut g.gradient, r);
            g.center = read_unit(r);
            g.start_radius = r.f32();
            g.end_radius = r.f32();
        }
        Paint::Elliptical(g) => {
            read_gradient(&mut g.gradient, r);
            g.center = read_unit(r);
            g.start_fraction = r.f32();
            g.end_fraction = r.f32();
        }
        Paint::Angular(g) => {
            read_gradient(&mut g.gradient, r);
            g.center = read_unit(r);
            g.start_angle = r.f32();
            g.end_angle = r.f32();
        }
        Paint::Mesh(m) => {
            for p in &mut m.points {
                p.position = read_unit(r);
                p.ink = Ink::Color(r.color());
            }
        }
        Paint::Token(..) => {}
    }
    p
}

/// The radii of a shape (the others have nothing to animate).
pub(crate) fn push_shape(d: &mut AnimatableData, s: &Shape) {
    match s {
        Shape::Rectangle => d.mark(20),
        Shape::RoundedRectangle(r) => d
            .mark(21)
            .push(r.top_left)
            .push(r.top_right)
            .push(r.bottom_right)
            .push(r.bottom_left),
        Shape::Capsule => d.mark(22),
        Shape::Circle => d.mark(23),
        Shape::Ellipse => d.mark(24),
    };
}

pub(crate) fn read_shape(template: Shape, r: &mut AnimatableReader<'_>) -> Shape {
    match template {
        Shape::RoundedRectangle(_) => Shape::RoundedRectangle(CornerRadii {
            top_left: r.f32().max(0.0),
            top_right: r.f32().max(0.0),
            bottom_right: r.f32().max(0.0),
            bottom_left: r.f32().max(0.0),
        }),
        s => s,
    }
}

// --- Modifiers visuels -------------------------------------------------------------------------

fn paint_with(cx: &mut PaintCx<'_>, before: DrawCommand, after: DrawCommand) {
    cx.list().push(before);
    cx.paint_children();
    cx.list().push(after);
}

fn paint_moved(cx: &mut PaintCx<'_>, t: Option<Transform2D>) {
    match t {
        Some(t) => paint_with(cx, DrawCommand::PushTransform(t), DrawCommand::PopTransform),
        None => cx.paint_children(),
    }
}

fn around_center(rect: Rect, m: Transform2D) -> Transform2D {
    let c = rect.center();
    Transform2D::translation(-c.x, -c.y)
        .then(&m)
        .then(&Transform2D::translation(c.x, c.y))
}

macro_rules! visual {
    ($t:ident, $name:literal, [$($f:ident),*]) => {
        impl $t {
            fn data(&self) -> AnimatableData {
                let mut d = AnimatableData::new();
                d.mark(value_key(&$name));
                $(d.push(self.$f);)*
                d
            }
        }
    };
}

/// Opacity of the content (0 to 1). Does not do the layout again.
#[derive(Clone, Debug, PartialEq)]
pub struct OpacityPrim {
    pub opacity: f32,
}
visual!(OpacityPrim, "opacity", [opacity]);

impl Primitive for OpacityPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "opacity"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let o = self.opacity.clamp(0.0, 1.0);
        if o >= 1.0 {
            cx.paint_children();
        } else if o > 0.0 {
            paint_with(cx, DrawCommand::PushLayer { opacity: o }, DrawCommand::PopLayer);
        }
    }

    fn animatable(&self, _env: &Environment) -> Option<AnimatableData> {
        Some(self.data())
    }

    fn with_animatable(&self, _env: &Environment, data: &AnimatableData) -> Option<Rc<dyn Primitive>> {
        let mut r = data.reader();
        Some(Rc::new(OpacityPrim { opacity: r.f32() }))
    }
}

/// Offset of the content, in points (its place in the layout does not move). The pointer finds it where it is
/// drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct OffsetPrim {
    pub x: f32,
    pub y: f32,
}
visual!(OffsetPrim, "offset", [x, y]);

impl Primitive for OffsetPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "offset"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        paint_moved(cx, self.content_transform(rect));
    }

    fn content_transform(&self, _rect: Rect) -> Option<Transform2D> {
        (self.x != 0.0 || self.y != 0.0).then(|| Transform2D::translation(self.x, self.y))
    }

    fn animatable(&self, _env: &Environment) -> Option<AnimatableData> {
        Some(self.data())
    }

    fn with_animatable(&self, _env: &Environment, data: &AnimatableData) -> Option<Rc<dyn Primitive>> {
        let mut r = data.reader();
        Some(Rc::new(OffsetPrim {
            x: r.f32(),
            y: r.f32(),
        }))
    }
}

/// Scale of the content around its center.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleEffectPrim {
    pub x: f32,
    pub y: f32,
}
visual!(ScaleEffectPrim, "scaleEffect", [x, y]);

impl Primitive for ScaleEffectPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "scaleEffect"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        paint_moved(cx, self.content_transform(rect));
    }

    fn content_transform(&self, rect: Rect) -> Option<Transform2D> {
        (self.x != 1.0 || self.y != 1.0).then(|| around_center(rect, Transform2D::scale(self.x, self.y)))
    }

    fn animatable(&self, _env: &Environment) -> Option<AnimatableData> {
        Some(self.data())
    }

    fn with_animatable(&self, _env: &Environment, data: &AnimatableData) -> Option<Rc<dyn Primitive>> {
        let mut r = data.reader();
        Some(Rc::new(ScaleEffectPrim {
            x: r.f32(),
            y: r.f32(),
        }))
    }
}

/// Rotation of the content around its center, in degrees (clockwise).
#[derive(Clone, Debug, PartialEq)]
pub struct RotationPrim {
    pub degrees: f32,
}
visual!(RotationPrim, "rotationEffect", [degrees]);

impl Primitive for RotationPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "rotationEffect"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        paint_moved(cx, self.content_transform(rect));
    }

    fn content_transform(&self, rect: Rect) -> Option<Transform2D> {
        (self.degrees != 0.0).then(|| around_center(rect, Transform2D::rotation(self.degrees.to_radians())))
    }

    fn animatable(&self, _env: &Environment) -> Option<AnimatableData> {
        Some(self.data())
    }

    fn with_animatable(&self, _env: &Environment, data: &AnimatableData) -> Option<Rc<dyn Primitive>> {
        let mut r = data.reader();
        Some(Rc::new(RotationPrim { degrees: r.f32() }))
    }
}

// --- Animation and transition ------------------------------------------------------------------

/// `.animation(spec, value)`: when `value` changes, the subtree animates with `spec`.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationPrim {
    pub duration: Option<crate::DurationToken>,
    pub spec: Option<Animation>,
    /// Fingerprint of the watched value.
    pub value: u64,
}

impl Primitive for AnimationPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "animation"
    }
}

/// `.transition(t)`: how the view comes in and goes out when it is animated.
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionPrim {
    pub transition: Transition,
}

impl Primitive for TransitionPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "transition"
    }
}

/// `.matched_geometry_effect(id)`: when a view with `key` appears while another one with the same key
/// disappears, the new one starts from the place of the old one.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchedGeometryPrim {
    pub key: u64,
}

impl Primitive for MatchedGeometryPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "matchedGeometryEffect"
    }
}

/// `.on_animation_end(f)`: `f` is called when the animations of this subtree are over.
#[derive(Debug)]
pub struct AnimationEndPrim {
    pub action: Action,
}

impl Primitive for AnimationEndPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onAnimationEnd"
    }
}

/// `.on_appear(f)`: `f` is called when the view enters the interface.
#[derive(Debug)]
pub struct OnAppearPrim {
    pub action: Action,
}

impl Primitive for OnAppearPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onAppear"
    }
}

/// `.on_close_request(f)`: `f` is called when the user wants to close the window; the window stays open until
/// a `dismiss_window()`.
#[derive(Debug)]
pub struct OnCloseRequestPrim {
    pub action: Action,
}

impl Primitive for OnCloseRequestPrim {
    fn name(&self) -> &'static str {
        "onCloseRequest"
    }
}

/// `.on_change(value, f)`: `f` is called when the fingerprint of the value changes (not when it first shows).
#[derive(Debug)]
pub struct OnChangePrim {
    pub key: u64,
    pub action: Action,
}

impl Primitive for OnChangePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onChange"
    }
}

/// The fingerprint of a value (for `.animation`).
pub fn value_key(value: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

impl Element {
    /// Opacity (0 to 1), animatable.
    pub fn opacity(self, opacity: f32) -> Element {
        self.wrap(OpacityPrim { opacity })
    }

    /// Moves the drawing by (x, y) points, without changing the layout. Animatable.
    pub fn offset(self, x: f32, y: f32) -> Element {
        self.wrap(OffsetPrim { x, y })
    }

    /// Enlarges or shrinks the drawing around its center, without changing the layout. Animatable.
    pub fn scale_effect(self, scale: f32) -> Element {
        self.scale_effect_xy(scale, scale)
    }

    pub fn scale_effect_xy(self, x: f32, y: f32) -> Element {
        self.wrap(ScaleEffectPrim { x, y })
    }

    /// Turns the drawing around its center (degrees, clockwise), without changing the layout. Animatable.
    pub fn rotation_effect(self, degrees: f32) -> Element {
        self.wrap(RotationPrim { degrees })
    }

    /// Animates this subtree with `spec` each time `value` changes, even outside `with_animation`. `None`: do
    /// not animate (even in a `with_animation`).
    pub fn animation(self, spec: impl Into<Option<Animation>>, value: impl Hash) -> Element {
        self.wrap(AnimationPrim {
            spec: spec.into(),
            duration: None,
            value: value_key(&value),
        })
    }

    /// Resolve a timed animation's duration in the local theme.
    pub fn animation_duration(
        self,
        spec: Animation,
        duration: crate::DurationToken,
        value: impl Hash,
    ) -> Element {
        self.wrap(AnimationPrim {
            spec: Some(spec),
            duration: Some(duration),
            value: value_key(&value),
        })
    }
    /// How the view enters the tree and leaves it during an animation (fade by default).
    pub fn transition(self, transition: Transition) -> Element {
        self.wrap(TransitionPrim { transition })
    }

    /// Animates this subtree normally even if the system asks to reduce motion (to keep for motion that has a
    /// meaning, such as a gauge).
    pub fn ignore_reduce_motion(self) -> Element {
        self.wrap(super::EnvModifier::IgnoreReduceMotion)
    }

    /// Quality of the backdrop effects (blur, glass, materials) of this subtree.
    pub fn backdrop_quality(self, quality: crate::env::BackdropQuality) -> Element {
        self.wrap(super::EnvModifier::BackdropQuality(quality))
    }

    /// How the controls of this subtree are drawn: Abstract Waves (the default) or the classic look.
    pub fn control_style(self, style: crate::env::ControlStyle) -> Element {
        self.wrap(super::EnvModifier::ControlStyle(style))
    }

    /// How the controls of this subtree are adapted in Abstract Waves: their clarity, relief, roundness
    /// and bounce, for all of them or one kind (see [`crate::ControlTuning`]).
    pub fn control_tuning(self, tuning: crate::ControlTuning) -> Element {
        self.wrap(super::EnvModifier::ControlTuning(std::rc::Rc::new(tuning)))
    }

    /// The style of the buttons of this subtree, like SwiftUI's `.buttonStyle`: automatic (calm),
    /// prominent (the screen's main action, colored) or plain (no background).
    pub fn button_style(self, style: super::ButtonStyle) -> Element {
        self.wrap(super::EnvModifier::ButtonStyle(style))
    }

    /// Links this view to the other views with the same `id`: when one disappears and another one appears in
    /// the same animation, the new one starts from the place and size of the old one (which is removed at
    /// once). As SwiftUI's `matchedGeometryEffect`, without a namespace.
    pub fn matched_geometry_effect(self, id: impl Hash) -> Element {
        self.wrap(MatchedGeometryPrim { key: value_key(&id) })
    }

    /// Calls `f` when the view enters the interface, as SwiftUI's `.onAppear`.
    pub fn on_appear(self, f: impl FnMut() + 'static) -> Element {
        self.wrap(OnAppearPrim {
            action: Action::new(f),
        })
    }

    /// Calls `f` when the user asks to close the window (close button, ⌘W, ⌘Q, Alt+F4) and keeps it open: `f`
    /// decides, and calls `dismiss_window()` to close for good.
    pub fn on_close_request(self, f: impl FnMut() + 'static) -> Element {
        self.wrap(OnCloseRequestPrim {
            action: Action::new(f),
        })
    }

    /// Calls `f` when `value` changes, as SwiftUI's `.onChange(of:)` (not when it first shows). `f` is
    /// created with the new value: it can capture it.
    pub fn on_change(self, value: impl Hash, f: impl FnMut() + 'static) -> Element {
        self.wrap(OnChangePrim {
            key: value_key(&value),
            action: Action::new(f),
        })
    }

    /// Calls `f` when the animations of this subtree (layout, values, entrances and exits) end.
    pub fn on_animation_end(self, f: impl FnMut() + 'static) -> Element {
        self.wrap(AnimationEndPrim {
            action: Action::new(f),
        })
    }
}
