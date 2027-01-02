//! Les contrôles (manques du hub, PR 1) : `Toggle`, `Slider`, `Stepper`, `Picker` et `Divider`, avec les
//! noms et le comportement de SwiftUI. Chacun lit et écrit un état par un [`Bind`].

use std::any::Any;
use std::ops::RangeInclusive;
use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::{Color, Point, Rect, Size};
use veka_graphics::{CornerRadii, Shape};

use crate::element::{Action, Element};
use crate::primitive::{
    EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TickResult,
};
use crate::state::State;

/// Un état lu et écrit par un contrôle : un `State`, ou deux fonctions (le `.vk`, le C).
pub struct Bind<T> {
    pub get: Rc<dyn Fn() -> T>,
    pub set: Rc<dyn Fn(T)>,
}

impl<T> Clone for Bind<T> {
    fn clone(&self) -> Self {
        Bind {
            get: self.get.clone(),
            set: self.set.clone(),
        }
    }
}

impl<T> Bind<T> {
    pub fn new(get: impl Fn() -> T + 'static, set: impl Fn(T) + 'static) -> Self {
        Bind {
            get: Rc::new(get),
            set: Rc::new(set),
        }
    }
}

impl<T: Clone + PartialEq + 'static> From<State<T>> for Bind<T> {
    fn from(s: State<T>) -> Self {
        Bind::new(
            move || s.get(),
            move |v| {
                if s.is_alive() && s.try_with(|old| *old != v).unwrap_or(false) {
                    s.set(v);
                }
            },
        )
    }
}

/// Espace entre le libellé d'un contrôle et le contrôle.
pub(super) const LABEL_GAP: f32 = 12.0;
/// Vitesse des petites animations des contrôles (fraction du chemin par seconde, environ).
const SPEED: f32 = 14.0;

/// Avance `x` vers `target` (une détente douce, pour l'interrupteur et le segment choisi).
pub(super) fn approach(x: &mut f32, target: f32, dt: f32) -> bool {
    let k = 1.0 - (-SPEED * dt).exp();
    *x += (target - *x) * k;
    if (target - *x).abs() < 0.002 {
        *x = target;
        false
    } else {
        true
    }
}

/// Moves `r` toward `to` quickly (a highlight that slides to another line, or to another day). Returns
/// whether it still moves.
pub(super) fn glide(r: &mut Rect, to: Rect, dt: f32) -> bool {
    let k = 1.0 - (-28.0 * dt).exp();
    let lerp = |a: f32, b: f32| a + (b - a) * k;
    *r = Rect::new(
        lerp(r.x(), to.x()),
        lerp(r.y(), to.y()),
        lerp(r.width(), to.width()),
        lerp(r.height(), to.height()),
    );
    let far = |a: f32, b: f32| (a - b).abs() > 0.25;
    far(r.x(), to.x()) || far(r.y(), to.y()) || far(r.width(), to.width()) || far(r.height(), to.height())
}

/// Assombrit une couleur (survol, appui).
fn darken(c: Color, amount: f32) -> Color {
    c.mix(Color::Black.with_alpha(c.a), amount)
}

/// Mesure le libellé (premier enfant) et place le contrôle de taille `control` à droite. Comme SwiftUI, le
/// contrôle prend toute la largeur proposée quand il a un libellé.
pub(super) fn labeled_size(cx: &mut LayoutCx<'_>, p: Proposal, control: Size) -> Size {
    let label = cx.children().first().copied();
    if cx.env().form_label_column {
        // The label is in the form's column, outside this rectangle.
        let ls = label.map_or(Size::ZERO, |c| cx.measure(c, Proposal::IDEAL));
        return Size::new(control.width, ls.height.max(control.height));
    }
    let ls = label.map_or(Size::ZERO, |c| {
        cx.measure(
            c,
            Proposal::new(p.width.map(|w| (w - control.width - LABEL_GAP).max(0.0)), None),
        )
    });
    let has_label = ls.width > 0.0;
    let ideal = if has_label {
        ls.width + LABEL_GAP + control.width
    } else {
        control.width
    };
    let width = match p.width {
        Some(w) if has_label && w.is_finite() => w.max(control.width),
        _ => ideal,
    };
    Size::new(width, ls.height.max(control.height))
}

/// Place le libellé à gauche ; rend le rectangle du contrôle, à droite.
pub(super) fn labeled_place(cx: &mut LayoutCx<'_>, rect: Rect, control: Size) -> Rect {
    if cx.env().form_label_column {
        // The control on the left; the label right-aligned just before it, in the form's column.
        let c = Rect::new(
            rect.x(),
            rect.y() + (rect.height() - control.height) * 0.5,
            control.width,
            control.height,
        );
        if let Some(&label) = cx.children().first() {
            let s = cx.measure(label, Proposal::IDEAL);
            let at = Point::new(
                rect.x() - LABEL_GAP - s.width,
                rect.y() + (rect.height() - s.height) * 0.5,
            );
            cx.place(label, Rect::new(at.x, at.y, s.width, s.height));
        }
        return c;
    }
    let c = Rect::new(
        rect.max_x() - control.width,
        rect.y() + (rect.height() - control.height) * 0.5,
        control.width,
        control.height,
    );
    if let Some(&label) = cx.children().first() {
        let w = (rect.width() - control.width - LABEL_GAP).max(0.0);
        let s = cx.measure(label, Proposal::new(Some(w), None));
        cx.place(
            label,
            Rect::new(
                rect.x(),
                rect.y() + (rect.height() - s.height) * 0.5,
                s.width.min(w),
                s.height,
            ),
        );
    }
    c
}

// --- Toggle ------------------------------------------------------------------------------------------

/// A switch: in Abstract Waves a wide track with a capsule for a knob, as Liquid Glass's; the classic one
/// has a round knob.
fn switch_size(env: &crate::env::Environment) -> Size {
    let k = env.control_size.scale();
    if env.waves_controls() {
        Size::new(48.0 * k, 24.0 * k)
    } else {
        Size::new(38.0 * k, 22.0 * k)
    }
}

/// How wide a switch's knob is for its height, in Abstract Waves.
pub(super) const KNOB_RATIO: f32 = 1.4;

/// How far a switch's knob travels from off to on (points).
fn switch_travel(env: &crate::env::Environment) -> f32 {
    let s = switch_size(env);
    let ratio = if env.waves_controls() { KNOB_RATIO } else { 1.0 };
    s.width - 4.0 - (s.height - 4.0) * ratio
}

/// Un interrupteur avec son libellé, comme `Toggle` de SwiftUI : `Toggle("Wi-Fi", wifi)`.
#[allow(non_snake_case)]
pub fn Toggle(label: impl Into<String>, is_on: impl Into<Bind<bool>>) -> Element {
    let label = label.into();
    Element::new(
        TogglePrim {
            is_on: is_on.into(),
            mixed: false,
        },
        vec![crate::views::Text(label)],
    )
}

/// Le primitive de `Toggle` : le libellé est son enfant, l'interrupteur est dessiné.
#[derive(Clone)]
pub struct TogglePrim {
    pub is_on: Bind<bool>,
    /// Neither on nor off (`.toggle_mixed(true)`): the knob in the middle with a dash.
    pub mixed: bool,
}

impl std::fmt::Debug for TogglePrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Toggle({})", (self.is_on.get)())
    }
}

/// L'état d'un interrupteur : la position affichée du bouton rond (0 éteint, 1 allumé) pendant
/// l'animation.
#[derive(Default)]
pub struct ToggleState {
    shown: f32,
    animating: bool,
    last: Option<f64>,
    hovered: bool,
    pressed: bool,
    /// Abstract Waves: how far the knob is stretched by the press (0 to 1).
    stretch: f32,
    /// Where the press began and the knob's place then: a press that moves drags the knob.
    press: Option<(f32, f32)>,
    /// The knob follows the pointer (`shown`); released, it goes to the nearer side.
    dragging: bool,
    /// Abstract Waves: the knob as a drop of matter along its travel (points), stretched by its speed.
    jelly: super::jelly::Jelly,
}

/// In a right-to-left interface, what a control draws itself (a track, a knob) is mirrored around
/// `rect`: pushes the mirror and returns `true` (give it to [`rtl_unmirror`]). Its texts are placed by
/// the layout, never mirrored.
pub(crate) fn rtl_mirror(cx: &mut PaintCx<'_>, rect: Rect) -> bool {
    if cx.env().layout_direction != crate::LayoutDirection::RightToLeft {
        return false;
    }
    let t = veka_foundation::Transform2D {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 2.0 * rect.center().x,
        ty: 0.0,
    };
    cx.list().push(veka_graphics::DrawCommand::PushTransform(t));
    true
}

/// Ends [`rtl_mirror`].
pub(crate) fn rtl_unmirror(cx: &mut PaintCx<'_>, mirrored: bool) {
    if mirrored {
        cx.list().push(veka_graphics::DrawCommand::PopTransform);
    }
}

/// Where a part of a control drawn mirrored (right to left) shows: `part` mirrored in `rect`.
fn on_screen(env: &crate::env::Environment, rect: Rect, part: Rect) -> Rect {
    if env.layout_direction != crate::LayoutDirection::RightToLeft {
        return part;
    }
    Rect::new(
        2.0 * rect.center().x - part.max_x(),
        part.y(),
        part.width(),
        part.height(),
    )
}

/// A pointer event as the control sees it when it draws itself mirrored (right to left).
pub(crate) fn rtl_event(env: &crate::env::Environment, rect: Rect, event: PointerEvent) -> PointerEvent {
    if env.layout_direction != crate::LayoutDirection::RightToLeft {
        return event;
    }
    let flip = |p: Point| Point::new(2.0 * rect.center().x - p.x, p.y);
    match event {
        PointerEvent::Move { position, inside } => PointerEvent::Move {
            position: flip(position),
            inside,
        },
        PointerEvent::Down { position } => PointerEvent::Down {
            position: flip(position),
        },
        PointerEvent::Up { position, inside } => PointerEvent::Up {
            position: flip(position),
            inside,
        },
        other => other,
    }
}

impl Primitive for TogglePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let mut info = crate::access::AccessInfo::clickable(accesskit::Role::Switch);
        info.toggled = Some(if self.mixed {
            accesskit::Toggled::Mixed
        } else if (self.is_on.get)() {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        });
        Some(info)
    }

    fn name(&self) -> &'static str {
        "Toggle"
    }

    fn form_label(&self) -> bool {
        true
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        crate::views::ControlSize::apply(env);
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::new(ToggleState {
            shown: if (self.is_on.get)() { 1.0 } else { 0.0 },
            ..Default::default()
        })
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let switch = switch_size(cx.env());
        labeled_size(cx, p, switch)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let switch = switch_size(cx.env());
        labeled_place(cx, rect, switch);
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let mirrored = rtl_mirror(cx, rect);
        let on = (self.is_on.get)();
        let mixed = self.mixed;
        let st = cx.state::<ToggleState>();
        let t = if st.dragging {
            st.shown
        } else if mixed {
            0.5
        } else if st.animating {
            st.shown
        } else if on {
            1.0
        } else {
            0.0
        };
        let (hovered, pressed) = (st.hovered, st.pressed);
        let env = cx.env().clone();
        let switch = switch_size(&env);
        let track = Rect::new(
            rect.max_x() - switch.width,
            rect.y() + (rect.height() - switch.height) * 0.5,
            switch.width,
            switch.height,
        );
        // Mixed: a dash on the knob, in the middle of the track.
        let dash = |cx: &mut PaintCx<'_>| {
            if mixed {
                let c = track.center();
                let d = Rect::new(c.x - 5.0, c.y - 1.0, 10.0, 2.0);
                cx.list().fill(Shape::Capsule, d, Color::Black.with_alpha(0.55));
            }
        };
        if env.waves_controls() {
            let stretch = st.stretch;
            let moving = st.animating || st.dragging;
            let (scale, pivot) = if moving {
                (st.jelly.scale().0, st.jelly.pivot())
            } else {
                (1.0, 0.0)
            };
            super::waves_controls::toggle(cx, track, t, stretch, scale, pivot);
            dash(cx);
            rtl_unmirror(cx, mirrored);
            cx.paint_children();
            return;
        }
        let off = env.color(&Paint::from(Token::ToggleBackground));
        let off = if off.a == 0.0 {
            env.color(&Paint::from(Token::Fill))
        } else {
            off
        };
        let accent = env.color(&Paint::from(Token::ToggleAccent));
        let state = super::button::control_state(env.disabled, pressed, hovered, false);
        let themed = (
            env.state_color(&Token::ToggleBackground, state),
            env.state_color(&Token::ToggleAccent, state),
        );
        let mut fill = off.mix(accent, t);
        if themed.0.is_some() || themed.1.is_some() {
            fill = themed.0.unwrap_or(off).mix(themed.1.unwrap_or(accent), t);
        } else if pressed {
            fill = darken(fill, 0.15);
        } else if hovered {
            fill = darken(fill, 0.06);
        }
        cx.list().fill(Shape::Capsule, track, fill);
        let d = switch.height - 4.0;
        let x = track.x() + 2.0 + (switch.width - 4.0 - d) * t;
        let knob = Rect::new(x, track.y() + 2.0, d, d);
        cx.list().fill(
            Shape::Circle,
            knob.inset(veka_foundation::Insets::all(-0.5)),
            Color::Black.with_alpha(0.12),
        );
        cx.list().fill(Shape::Circle, knob, Color::White);
        dash(cx);
        rtl_unmirror(cx, mirrored);
        cx.paint_children();
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let event = rtl_event(cx.env(), cx.rect(), event);
        let reduce = cx.env().reduce_motion && !cx.env().ignore_reduce_motion;
        let disabled = cx.env().disabled;
        // How far the knob travels from off to on.
        let travel = switch_travel(cx.env());
        let st = cx.state::<ToggleState>();
        let mut r = EventResult {
            handled: true,
            ..Default::default()
        };
        match event {
            PointerEvent::Move { inside, position } => {
                r.repaint = st.hovered != inside || st.pressed;
                st.hovered = inside;
                // A press that moves drags the knob, as a slider; it goes where the pointer goes.
                if let Some((x0, t0)) = st.press
                    && !disabled
                    && (st.dragging || (position.x - x0).abs() >= 3.0)
                {
                    st.dragging = true;
                    st.shown = (t0 + (position.x - x0) / travel).clamp(0.0, 1.0);
                    r.repaint = true;
                }
            }
            PointerEvent::Down { position } => {
                let t0 = if self.mixed {
                    0.5
                } else if st.animating {
                    st.shown
                } else if (self.is_on.get)() {
                    1.0
                } else {
                    0.0
                };
                st.press = Some((position.x, t0));
                st.dragging = false;
                st.pressed = true;
                r.repaint = true;
                // The knob stretches under the press (Abstract Waves).
                st.last = None;
                r.animate = !reduce;
            }
            PointerEvent::Up { inside, .. } => {
                st.pressed = false;
                st.press = None;
                r.repaint = true;
                r.animate = !reduce;
                if std::mem::take(&mut st.dragging) {
                    // Released after a drag: the knob goes to the nearer side, from where it is.
                    let on = st.shown >= 0.5;
                    st.animating = !reduce;
                    st.last = None;
                    if self.mixed || on != (self.is_on.get)() {
                        let set = self.is_on.set.clone();
                        r.action = Some(crate::element::Action::new(move || set(on)));
                    }
                } else if inside {
                    let on = (self.is_on.get)();
                    if self.mixed {
                        st.shown = 0.5;
                    } else if !st.animating {
                        st.shown = if on { 1.0 } else { 0.0 };
                    }
                    st.animating = !reduce;
                    st.last = None;
                    r.animate = !reduce;
                    let set = self.is_on.set.clone();
                    r.action = Some(crate::element::Action::new(move || set(!on)));
                }
            }
            PointerEvent::Leave => {
                r.repaint = st.hovered;
                st.hovered = false;
            }
        }
        r
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let target = if (self.is_on.get)() { 1.0 } else { 0.0 };
        let waves = cx.env().waves_controls();
        let reduce = cx.env().reduces_motion();
        let travel = switch_travel(cx.env());
        let st = cx.state::<ToggleState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        // While dragged, the knob is where the pointer is.
        let moving = if waves && !reduce {
            // Abstract Waves: the knob is a drop that travels on a spring, stretched by its speed around
            // a pivot that leads its motion (see `jelly`).
            let style = super::jelly::JellyStyle::KNOB;
            if !st.jelly.placed() || !(st.animating || st.dragging) {
                st.jelly.place(st.shown * travel);
            }
            let to = if st.dragging { st.shown } else { target } * travel;
            let m = st.jelly.step(&style, to, st.dragging, 0.0, dt);
            if !st.dragging {
                st.shown = st.jelly.pos() / travel;
            }
            st.animating && m
        } else {
            st.animating && !st.dragging && approach(&mut st.shown, target, dt)
        };
        st.animating = moving || (st.animating && st.dragging);
        let stretch = if st.pressed { 1.0 } else { 0.0 };
        let stretching = approach(&mut st.stretch, stretch, dt);
        let active = moving || stretching;
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }
}

// --- Slider ------------------------------------------------------------------------------------------

const SLIDER_HEIGHT: f32 = 22.0;
const SLIDER_WIDTH: f32 = 200.0;
const KNOB: f32 = 20.0;

/// Une glissière, comme `Slider` de SwiftUI : `Slider(volume, 0.0..=1.0)`. Elle prend la largeur proposée.
#[allow(non_snake_case)]
pub fn Slider(value: impl Into<Bind<f64>>, range: RangeInclusive<f64>) -> Element {
    Element::new(
        SliderPrim {
            value: value.into(),
            lo: *range.start(),
            hi: *range.end(),
            step: None,
            click_to_edit: None,
        },
        Vec::new(),
    )
}

/// Le primitive de `Slider`.
#[derive(Clone)]
pub struct SliderPrim {
    pub value: Bind<f64>,
    pub lo: f64,
    pub hi: f64,
    /// `.step` : la valeur va de `step` en `step` depuis `lo`.
    pub step: Option<f64>,
    /// `.exact_entry(true)`: a click that does not move calls it (to type the value) instead of moving the
    /// knob; dragging still moves it.
    pub click_to_edit: Option<Rc<dyn Fn()>>,
}

impl std::fmt::Debug for SliderPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Slider({} in {}..={})", (self.value.get)(), self.lo, self.hi)
    }
}

impl SliderPrim {
    fn fraction(&self) -> f32 {
        if self.hi <= self.lo {
            return 0.0;
        }
        (((self.value.get)() - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0) as f32
    }

    fn value_at(&self, rect: Rect, x: f32) -> f64 {
        let usable = (rect.width() - KNOB).max(1.0);
        let f = ((x - rect.x() - KNOB * 0.5) / usable).clamp(0.0, 1.0) as f64;
        let mut v = self.lo + f * (self.hi - self.lo);
        if let Some(s) = self.step.filter(|s| *s > 0.0) {
            v = self.lo + ((v - self.lo) / s).round() * s;
        }
        v.clamp(self.lo.min(self.hi), self.hi.max(self.lo))
    }
}

/// L'état d'une glissière : on la tient.
#[derive(Default)]
pub struct SliderState {
    dragging: bool,
    hovered: bool,
    /// `.exact_entry`: where the press started, until the pointer moves.
    press: Option<Point>,
    /// Abstract Waves: the knob as a drop of matter (where it is, its stretch, its swell), the last tick,
    /// whether it is animated, and whether it is still catching up with the pointer after a press.
    jelly: super::jelly::Jelly,
    last: Option<f64>,
    ticking: bool,
    catching: bool,
}

impl Primitive for SliderPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let step = crate::access::default_step(self.lo, self.hi, self.step);
        let mut info = crate::access::AccessInfo::new(accesskit::Role::Slider)
            .action(accesskit::Action::Increment)
            .action(accesskit::Action::Decrement)
            .action(accesskit::Action::SetValue);
        info.numeric = Some(((self.value.get)(), self.lo, self.hi, step));
        info.leaf = true;
        Some(info)
    }

    fn accessibility_request(
        &self,
        _: &dyn std::any::Any,
        request: &crate::access::AccessRequest,
    ) -> Option<crate::Action> {
        let step = crate::access::default_step(self.lo, self.hi, self.step);
        let v = crate::access::adjusted((self.value.get)(), request, step)?.clamp(self.lo, self.hi);
        let set = self.value.set.clone();
        Some(crate::Action::new(move || set(v)))
    }

    fn name(&self) -> &'static str {
        "Slider"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<SliderState>::default()
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let w = match p.width {
            Some(w) if w.is_finite() => w.max(KNOB * 2.0),
            _ => SLIDER_WIDTH,
        };
        Size::new(w, SLIDER_HEIGHT)
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let mirrored = rtl_mirror(cx, rect);
        let env = cx.env().clone();
        let st = cx.state::<SliderState>();
        let (dragging, hovered) = (st.dragging, st.hovered);
        let f = self.fraction();
        let cy = rect.y() + rect.height() * 0.5;
        let track = Rect::new(
            rect.x() + KNOB * 0.5,
            cy - 2.0,
            (rect.width() - KNOB).max(0.0),
            4.0,
        );
        let bg = env.color(&Paint::from(Token::SliderBackground));
        let bg = if bg.a == 0.0 {
            env.color(&Paint::from(Token::Fill))
        } else {
            bg
        };
        if env.waves_controls() {
            let at = track.x() + track.width() * f;
            let st = cx.state::<SliderState>();
            // At rest (or moved by its value), the drop sits on the value.
            let (x, grow, scale, pivot) = if st.ticking {
                (
                    st.jelly.pos(),
                    st.jelly.lift(),
                    st.jelly.scale(),
                    st.jelly.pivot(),
                )
            } else {
                (at, 0.0, (1.0, 1.0), 0.0)
            };
            super::waves_controls::slider(cx, track, x, grow, scale, pivot);
            rtl_unmirror(cx, mirrored);
            return;
        }
        let state = super::button::control_state(env.disabled, dragging, hovered, false);
        let bg = env.state_color(&Token::SliderBackground, state).unwrap_or(bg);
        cx.list().fill(Shape::Capsule, track, bg);
        let x = track.x() + track.width() * f;
        let filled = Rect::new(track.x(), track.y(), x - track.x(), track.height());
        cx.list().fill(
            Shape::Capsule,
            filled,
            env.state_color(&Token::SliderAccent, state)
                .unwrap_or_else(|| env.color(&Paint::from(Token::SliderAccent))),
        );
        let knob = Rect::new(x - KNOB * 0.5, cy - KNOB * 0.5, KNOB, KNOB);
        let shade = if dragging {
            0.38
        } else if hovered {
            0.32
        } else {
            0.26
        };
        // A soft shadow under the knob, then a ring: a white knob stays visible on a light window.
        cx.list().fill(
            Shape::Circle,
            Rect::new(knob.x(), knob.y() + 1.0, KNOB, KNOB).inset(veka_foundation::Insets::all(-1.0)),
            Color::Black.with_alpha(0.12),
        );
        cx.list().fill(
            Shape::Circle,
            knob.inset(veka_foundation::Insets::all(-1.0)),
            Color::Black.with_alpha(shade),
        );
        // The theme's `SliderKnob.Hovered`, `.Pressed`, `.Disabled`; otherwise Veka's shade.
        let k = match env.state_color(&Token::SliderKnob, state) {
            Some(k) => k,
            None => {
                let mut k = env.color(&Paint::from(Token::SliderKnob));
                if k.a == 0.0 {
                    k = Color::White;
                }
                if dragging {
                    k = darken(k, 0.06);
                }
                k
            }
        };
        cx.list().fill(Shape::Circle, knob, k);
        rtl_unmirror(cx, mirrored);
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let rect = cx.rect();
        let at = rect.x() + KNOB * 0.5 + (rect.width() - KNOB).max(0.0) * self.fraction();
        let reduce = cx.env().reduces_motion();
        let st = cx.state::<SliderState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        let lift = if st.dragging { 1.0 } else { 0.0 };
        let active = if reduce {
            st.jelly.place(at);
            st.jelly.set_lift(lift);
            false
        } else {
            // After a press, the knob travels to the pointer on its spring, then sticks to it.
            if st.catching && (st.jelly.pos() - at).abs() < 2.0 {
                st.catching = false;
            }
            let stick = st.dragging && !st.catching;
            let style = super::jelly::JellyStyle::KNOB;
            st.jelly.step(&style, at, stick, lift, dt) || st.dragging
        };
        st.ticking = active;
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let event = rtl_event(cx.env(), cx.rect(), event);
        let rect = cx.rect();
        let animate = cx.env().waves_controls() && !cx.env().reduces_motion();
        let rest_x = rect.x() + KNOB * 0.5 + (rect.width() - KNOB).max(0.0) * self.fraction();
        let st = cx.state::<SliderState>();
        let was_dragging = st.dragging;
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        let mut set_at = |p: Point| {
            let v = self.value_at(rect, p.x);
            let set = self.value.set.clone();
            r.action = Some(crate::element::Action::new(move || set(v)));
        };
        match event {
            PointerEvent::Down { position } if self.click_to_edit.is_some() => {
                // The value stays until the pointer moves: a click without moving types the value.
                st.press = Some(position);
            }
            PointerEvent::Down { position } => {
                st.dragging = true;
                set_at(position);
            }
            PointerEvent::Move { position, inside } => {
                st.hovered = inside;
                if let Some(p) = st.press
                    && (position.x - p.x).hypot(position.y - p.y) >= 3.0
                {
                    st.press = None;
                    st.dragging = true;
                }
                if st.dragging {
                    set_at(position);
                }
            }
            PointerEvent::Up { position, inside } => {
                if st.press.take().is_some() {
                    if inside && let Some(f) = self.click_to_edit.clone() {
                        r.action = Some(crate::element::Action::new(move || f()));
                    }
                } else if st.dragging {
                    set_at(position);
                }
                st.dragging = false;
                st.hovered = inside;
            }
            PointerEvent::Leave => st.hovered = false,
        }
        if st.dragging != was_dragging {
            if st.dragging {
                st.catching = true;
                if !st.ticking {
                    // The drop leaves from where the knob is drawn.
                    st.jelly.place(rest_x);
                    st.jelly.set_lift(0.0);
                }
            }
            if animate {
                st.last = None;
                st.ticking = true;
                r.animate = true;
            }
        }
        r
    }
}

impl Element {
    /// La valeur d'une glissière va de `step` en `step` (`Slider(…).step(5.0)`).
    pub fn step(self, step: f64) -> Element {
        self.map_primitive(move |s: SliderPrim| SliderPrim {
            step: Some(step),
            ..s
        })
        .unwrap_or_else(|e| e)
    }
}

impl Element {
    /// A toggle that is neither on nor off, as for a selection whose items differ: the knob sits in the
    /// middle with a dash. A click still sets the opposite of the bound value; the host clears the mixed
    /// state when it has one value again. Put it on a `Toggle`.
    pub fn toggle_mixed(self, mixed: bool) -> Element {
        self.map_primitive(|t: TogglePrim| TogglePrim { mixed, ..t })
            .unwrap_or_else(|e| e)
    }

    /// A slider whose value can also be typed, as in a game editor's inspector: a click that does not move
    /// opens a number field in its place (Enter or a click elsewhere keeps the value typed, Escape goes back
    /// to the value before); dragging still moves the knob. Put it on a `Slider`.
    pub fn exact_entry(self, on: bool) -> Element {
        if !on {
            return self;
        }
        let mut found = None;
        let e = self
            .map_primitive(|s: SliderPrim| {
                found = Some(s.clone());
                s
            })
            .unwrap_or_else(|e| e);
        let Some(s) = found else {
            return e;
        };
        crate::element::component(move || {
            let editing = State::new(false);
            let focus = State::new(false);
            // The field told it took the focus: its end closes it.
            let started = State::new(false);
            if editing.get() {
                let mut format = super::NumberFormat::number().range(s.lo.min(s.hi)..=s.hi.max(s.lo));
                if let Some(step) = s.step.filter(|st| *st > 0.0 && *st < 1.0) {
                    format = format.precision((-step.log10()).ceil().clamp(0.0, 6.0) as u8);
                }
                let value = s.value.clone();
                super::text_field::value_field(String::new(), value, format)
                    .on_submit(move || editing.set(false))
                    .on_cancel(move || editing.set(false))
                    .focused(focus)
                    .on_editing_changed(move |on| {
                        if on {
                            started.set(true);
                        } else if started.get() {
                            started.set(false);
                            editing.set(false);
                        }
                    })
            } else {
                Element::new(
                    SliderPrim {
                        click_to_edit: Some(Rc::new(move || {
                            editing.set(true);
                            focus.set(true);
                        })),
                        ..s.clone()
                    },
                    Vec::new(),
                )
            }
        })
    }
}

// --- Stepper -----------------------------------------------------------------------------------------

/// A stepper's two buttons, each as wide as it is high.
fn stepper_size(env: &crate::env::Environment) -> Size {
    let h = env.control_size.height();
    Size::new(2.0 * h, h)
}

/// Le premier pas répété quand on garde le bouton appuyé, puis l'intervalle.
const REPEAT_DELAY: f64 = 0.45;
const REPEAT_EVERY: f64 = 0.08;

/// Deux boutons − et + avec un libellé, comme `Stepper` de SwiftUI :
/// `Stepper(format!("Quantité : {n}"), n, 0..=10)`. Garder un bouton appuyé répète le pas.
#[allow(non_snake_case)]
pub fn Stepper(label: impl Into<String>, value: impl Into<Bind<i64>>, range: RangeInclusive<i64>) -> Element {
    let v = value.into();
    let value = Bind::new(
        {
            let g = v.get.clone();
            move || g() as f64
        },
        move |x: f64| (v.set)(x.round() as i64),
    );
    Element::new(
        StepperPrim {
            value,
            lo: *range.start() as f64,
            hi: *range.end() as f64,
            step: 1.0,
        },
        vec![crate::views::Text(Into::<String>::into(label))],
    )
}

/// Le primitive de `Stepper` : le libellé est son enfant, les boutons sont dessinés.
#[derive(Clone)]
pub struct StepperPrim {
    pub value: Bind<f64>,
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
}

impl std::fmt::Debug for StepperPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stepper({})", (self.value.get)())
    }
}

/// L'état d'un stepper : le bouton tenu (-1 ou 1) et le prochain pas répété.
#[derive(Default)]
pub struct StepperState {
    held: i8,
    next: f64,
    hovered: i8,
    /// Abstract Waves: the held half reaching toward the pointer, which half it was, the pointer, and the
    /// last tick.
    drop: super::jelly::PressDrop,
    side: i8,
    pointer: Point,
    last: Option<f64>,
}

impl StepperPrim {
    fn buttons(env: &crate::env::Environment, rect: Rect) -> Rect {
        let s = stepper_size(env);
        Rect::new(
            rect.max_x() - s.width,
            rect.y() + (rect.height() - s.height) * 0.5,
            s.width,
            s.height,
        )
    }

    /// The button of `b` (see [`StepperPrim::buttons`]) at `p`.
    fn side(b: Rect, p: Point) -> i8 {
        if !b.contains(p) {
            0
        } else if p.x < b.x() + b.width() * 0.5 {
            -1
        } else {
            1
        }
    }

    /// La valeur après un pas dans la direction `dir`, ou `None` au bord.
    fn stepped(&self, dir: i8) -> Option<f64> {
        let v = (self.value.get)();
        let n = (v + self.step * dir as f64).clamp(self.lo, self.hi);
        (n != v).then_some(n)
    }

    /// The − and + signs, paler at the end of the range, and the separator.
    fn paint_signs(&self, cx: &mut PaintCx<'_>, env: &crate::env::Environment, b: Rect) {
        let half = b.width() * 0.5;
        let k = env.control_size.scale();
        let (long, thick) = (12.0 * k, 1.75 * k);
        for (dir, x) in [(-1i8, b.x()), (1, b.x() + half)] {
            let seg = Rect::new(x, b.y(), half, b.height());
            let mut fg = env.color(&env.foreground);
            if self.stepped(dir).is_none() {
                fg = fg.with_alpha(fg.a * 0.3);
            }
            let sign = Rect::new(seg.x(), seg.y(), seg.width(), seg.height());
            cx.list()
                .fill(Shape::Capsule, sign.centered(Size::new(long, thick)), fg);
            if dir > 0 {
                cx.list()
                    .fill(Shape::Capsule, sign.centered(Size::new(thick, long)), fg);
            }
        }
        let sep = env.color(&Paint::from(Token::Separator));
        cx.list().fill(
            Shape::Rectangle,
            Rect::new(
                b.x() + half - 0.5,
                b.y() + b.height() * 0.25,
                1.0,
                b.height() * 0.5,
            ),
            sep,
        );
    }

    fn step_action(&self, dir: i8) -> Option<crate::element::Action> {
        let n = self.stepped(dir)?;
        let set = self.value.set.clone();
        Some(crate::element::Action::new(move || set(n)))
    }
}

impl Primitive for StepperPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let mut info = crate::access::AccessInfo::new(accesskit::Role::SpinButton)
            .action(accesskit::Action::Increment)
            .action(accesskit::Action::Decrement)
            .action(accesskit::Action::SetValue);
        info.numeric = Some(((self.value.get)(), self.lo, self.hi, self.step));
        info.leaf = true;
        Some(info)
    }

    fn accessibility_request(
        &self,
        _: &dyn std::any::Any,
        request: &crate::access::AccessRequest,
    ) -> Option<crate::Action> {
        let v = crate::access::adjusted((self.value.get)(), request, self.step)?.clamp(self.lo, self.hi);
        let set = self.value.set.clone();
        Some(crate::Action::new(move || set(v)))
    }

    fn name(&self) -> &'static str {
        "Stepper"
    }

    fn form_label(&self) -> bool {
        true
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        crate::views::ControlSize::apply(env);
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<StepperState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let size = stepper_size(cx.env());
        labeled_size(cx, p, size)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let size = stepper_size(cx.env());
        labeled_place(cx, rect, size);
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let mirrored = rtl_mirror(cx, rect);
        let env = cx.env().clone();
        let st = cx.state::<StepperState>();
        let (held, hovered) = (st.held, st.hovered);
        let b = Self::buttons(&env, rect);
        if env.waves_controls() {
            let (drop, side) = {
                let st = cx.state::<StepperState>();
                (st.drop, st.side)
            };
            super::waves_controls::stepper(cx, b, held, hovered, &drop, side);
            self.paint_signs(cx, &env, b);
            rtl_unmirror(cx, mirrored);
            cx.paint_children();
            return;
        }
        let bg = env.color(&Paint::from(Token::ButtonBackground));
        let bg = if bg.a == 0.0 {
            env.color(&Paint::from(Token::Fill))
        } else {
            bg
        };
        let half = b.width() * 0.5;
        for (dir, x) in [(-1i8, b.x()), (1, b.x() + half)] {
            let seg = Rect::new(x, b.y(), half, b.height());
            let r = 6.0;
            let radii = if dir < 0 {
                CornerRadii {
                    top_left: r,
                    bottom_left: r,
                    top_right: 0.0,
                    bottom_right: 0.0,
                }
            } else {
                CornerRadii {
                    top_left: 0.0,
                    bottom_left: 0.0,
                    top_right: r,
                    bottom_right: r,
                }
            };
            let fill = if held == dir {
                darken(bg, 0.2)
            } else if hovered == dir {
                darken(bg, 0.08)
            } else {
                bg
            };
            cx.list().fill(Shape::RoundedRectangle(radii), seg, fill);
            // Le signe, plus pâle au bord.
            let mut fg = env.color(&env.foreground);
            if self.stepped(dir).is_none() {
                fg = fg.with_alpha(fg.a * 0.3);
            }
            let c = seg.center();
            cx.list()
                .fill(Shape::Rectangle, Rect::new(c.x - 5.0, c.y - 0.75, 10.0, 1.5), fg);
            if dir > 0 {
                cx.list()
                    .fill(Shape::Rectangle, Rect::new(c.x - 0.75, c.y - 5.0, 1.5, 10.0), fg);
            }
        }
        let sep = env.color(&Paint::from(Token::Separator));
        cx.list().fill(
            Shape::Rectangle,
            Rect::new(b.x() + half - 0.5, b.y() + 4.0, 1.0, b.height() - 8.0),
            sep,
        );
        rtl_unmirror(cx, mirrored);
        cx.paint_children();
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let event = rtl_event(cx.env(), cx.rect(), event);
        let b = Self::buttons(cx.env(), cx.rect());
        let now = cx.now();
        let st = cx.state::<StepperState>();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        match event {
            PointerEvent::Down { position } => {
                let side = Self::side(b, position);
                if side == 0 {
                    r.handled = false;
                    return r;
                }
                st.held = side;
                st.side = side;
                st.pointer = position;
                st.last = None;
                st.next = now + REPEAT_DELAY;
                r.action = self.step_action(side);
                r.animate = true;
            }
            PointerEvent::Move { position, .. } => {
                st.pointer = position;
                st.hovered = Self::side(b, position);
                if st.held != 0 && Self::side(b, position) != st.held {
                    st.held = 0;
                }
            }
            PointerEvent::Up { .. } => st.held = 0,
            PointerEvent::Leave => {
                st.hovered = 0;
                st.held = 0;
            }
        }
        r
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let rect = cx.rect();
        let waves = cx.env().waves_controls() && !cx.env().reduces_motion();
        let b = Self::buttons(cx.env(), rect);
        let st = cx.state::<StepperState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        // Abstract Waves: the held half reaches toward the pointer, and wobbles back once let go.
        let half = Rect::new(
            if st.side < 0 {
                b.x()
            } else {
                b.x() + b.width() * 0.5
            },
            b.y(),
            b.width() * 0.5,
            b.height(),
        );
        let pressing = waves && st.drop.step_at(st.held != 0, st.pointer, half, dt);
        if st.held == 0 {
            return TickResult {
                repaint: pressing,
                active: pressing,
                ..Default::default()
            };
        }
        let mut action = None;
        if now >= st.next {
            st.next = now + REPEAT_EVERY;
            action = self.step_action(st.held);
        }
        TickResult {
            repaint: action.is_some() || pressing,
            active: true,
            action,
            ..Default::default()
        }
    }
}

// --- Picker ------------------------------------------------------------------------------------------

/// Le style d'un `Picker`, comme `.pickerStyle` de SwiftUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerStyle {
    /// Segments side by side.
    #[default]
    Segmented,
    /// Un bouton qui ouvre un menu (dessiné par Veka, au-dessus de la fenêtre).
    Menu,
}

const CHEVRON: f32 = 16.0;

/// Un choix parmi plusieurs, comme `Picker` de SwiftUI :
/// `Picker("Taille", taille, [(Taille::S, "S"), (Taille::M, "M")])`, segmenté ; `.picker_style(PickerStyle::Menu)`
/// en fait un menu.
#[allow(non_snake_case)]
pub fn Picker<T: Clone + PartialEq + 'static>(
    label: impl Into<String>,
    selection: impl Into<Bind<T>>,
    options: impl IntoIterator<Item = (T, impl Into<String>)>,
) -> Element {
    let sel = selection.into();
    let (values, labels): (Vec<T>, Vec<String>) = options.into_iter().map(|(v, l)| (v, l.into())).unzip();
    let values = Rc::new(values);
    let (v1, v2) = (values.clone(), values);
    let get = sel.get.clone();
    let index = Bind::new(
        move || {
            let cur = get();
            v1.iter().position(|v| *v == cur)
        },
        move |i: Option<usize>| {
            if let Some(v) = i.and_then(|i| v2.get(i)) {
                (sel.set)(v.clone());
            }
        },
    );
    picker_element(label.into(), labels, index)
}

/// Un `Picker` à partir des libellés et de la place choisie (le `.vk`, le C).
pub fn picker_element(label: String, labels: Vec<String>, index: Bind<Option<usize>>) -> Element {
    picker_of(label, labels.into_iter().map(crate::views::Text).collect(), index)
}

/// A `Picker` whose choices are views: a `Text`, a `Label` or a symbol, with the `.help` or the
/// `.accessibility_label` of each. A menu shows their texts.
pub fn picker_of(label: String, choices: Vec<Element>, index: Bind<Option<usize>>) -> Element {
    let current = (index.get)();
    let labels: Vec<String> = choices.iter().map(crate::views::menu::text_of).collect();
    let mut children = vec![crate::views::Text(label)];
    children.extend(choices.into_iter().map(segment));
    children.push(crate::views::Text("⌄").font(crate::env::Font::Caption));
    let items = labels
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            let check = crate::views::menu::checkmark(current == Some(i));
            Element::new(
                MenuItemPrim {
                    index: i,
                    inert: false,
                    fill: false,
                    action: None,
                },
                vec![crate::views::stack(
                    crate::layout::Axis::Horizontal,
                    Some(6.0),
                    vec![check, crate::views::Text(l)],
                )],
            )
        })
        .collect();
    children.push(menu_layer(current, Vec::new(), items));
    Element::new(
        PickerPrim {
            index,
            style: PickerStyle::Segmented,
            indicator: true,
        },
        children,
    )
}

impl Element {
    /// Le style d'un `Picker` : segmenté (par défaut) ou menu.
    pub fn picker_style(self, style: PickerStyle) -> Element {
        self.map_primitive(move |p: PickerPrim| PickerPrim { style, ..p })
            .unwrap_or_else(|e| e)
    }
}

/// Le primitive de `Picker`. Ses enfants : le libellé, un texte par choix, le chevron du menu et le menu.
#[derive(Clone)]
pub struct PickerPrim {
    pub index: Bind<Option<usize>>,
    pub style: PickerStyle,
    /// A menu button shows its chevron (`false`: the « … » button of an `OverflowStack`).
    pub indicator: bool,
}

impl std::fmt::Debug for PickerPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picker({:?}, {:?})", (self.index.get)(), self.style)
    }
}

/// L'état d'un `Picker` : la place affichée du segment choisi pendant qu'il glisse, le survol et le menu.
#[derive(Default)]
pub struct PickerState {
    shown: f32,
    animating: bool,
    last: Option<f64>,
    hovered: Option<usize>,
    pressed: Option<usize>,
    /// La largeur d'un segment (posée au layout).
    segment: f32,
    /// Le rectangle des segments, ou du bouton du menu (posé au layout).
    bar: Rect,
    count: usize,
    open: bool,
    /// A press on a segment: where the pointer was, and its offset from the selection, which comes under it when
    /// it is on another segment. Moving drags the selection.
    grab: Option<(f32, f32)>,
    /// The selection follows the pointer (`shown`); released, it goes to the nearest segment.
    dragging: bool,
    /// How far the selection still is from the pointer that drags it, in segments, when it was elsewhere.
    behind: f32,
    /// Abstract Waves: the selection as a drop of matter (where it is from the bar's start, in points, its
    /// stretch and its swell).
    jelly: super::jelly::Jelly,
    /// Abstract Waves, menu style: the button pressed, reaching toward the pointer, and the pointer.
    drop: super::jelly::PressDrop,
    pointer: Point,
    /// Abstract Waves: the button growing into its menu and back, and where the menu was last.
    morph: super::morph::Morph,
    menu_rect: Rect,
}

impl PickerState {
    /// The segment being held, before it is dragged: the selection is on it until the release.
    fn held(&self) -> Option<usize> {
        self.pressed.filter(|_| self.grab.is_some())
    }
}

/// Les messages d'un menu à son `Picker`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMessage {
    /// Le pointeur est sur l'élément.
    Hover(usize),
    /// L'élément est choisi.
    Choose(usize),
}

/// A choice that fills its segment: its tooltip shows over all of it. A plain `Text` stays as it is.
fn segment(mut choice: Element) -> Element {
    fn fill(e: &mut Element) {
        if let crate::element::ElementKind::Primitive { children, .. } = &mut e.kind
            && let [only] = children.as_mut_slice()
        {
            return fill(only);
        }
        let inner = std::mem::replace(e, crate::views::Text(""));
        *e = inner.wrap(SegmentPrim);
    }
    if choice.primitive::<crate::views::TextPrim>().is_none() {
        fill(&mut choice);
    }
    choice
}

/// Centers a choice in the segment it is given.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SegmentPrim;

impl Primitive for SegmentPrim {
    fn name(&self) -> &'static str {
        "Segment"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let s = cx
            .children()
            .first()
            .map_or(Size::ZERO, |&c| cx.measure(c, Proposal::new(p.width, None)));
        Size::new(p.width.unwrap_or(s.width), p.height.unwrap_or(s.height))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        if let Some(&c) = cx.children().first() {
            let s = cx.measure(c, Proposal::new(Some(rect.width()), None));
            cx.place(c, rect.centered(s));
        }
    }
}

/// The width of a segment that holds only a symbol, for a height of 1.
const ICON_SEGMENT: f32 = 1.45;

impl PickerPrim {
    fn paint_now(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        // Right to left, the matter is drawn mirrored (the texts are already placed so); `bar` is the
        // one of the left-to-right layout, `screen_bar` where it shows.
        let env = cx.env().clone();
        let indicator = self.chevron(cx.tree, cx.children().get(1));
        let st = cx.state::<PickerState>();
        let cur = (self.index.get)();
        let dragging = st.dragging;
        let shown = if st.animating || st.dragging {
            Some(st.shown + st.behind)
        } else {
            st.held().or(cur).map(|i| i as f32)
        };
        let (bar, w, open) = (st.bar, st.segment, st.open);
        // The selection is under the pointer that holds it: nothing else is drawn there.
        let (hovered, pressed) = if st.grab.is_some() {
            (None, None)
        } else {
            (st.hovered, st.pressed)
        };
        let screen_bar = on_screen(&env, rect, bar);
        let bg = env.color(&Paint::from(Token::PickerBackground));
        let bg = if bg.a == 0.0 {
            env.color(&Paint::from(Token::Fill))
        } else {
            bg
        };
        if env.waves_controls() {
            if self.style == PickerStyle::Menu {
                let (morph, menu_rect) = {
                    let st = cx.state::<PickerState>();
                    (st.morph, st.menu_rect)
                };
                let p = morph.progress.clamp(0.0, 1.0);
                let out = cx.leaves(menu_rect);
                let fade = out || env.reduces_motion();
                let ch = cx.children();
                // Closed while it shrinks: the menu is gone (it takes no more clicks), its matter goes
                // back into the button.
                if !open && morph.visible() && !out {
                    let m = super::morph::MorphFrame::new(
                        screen_bar,
                        bar.height() * 0.5,
                        morph.progress,
                        env.reduces_motion(),
                    );
                    if let Some(&menu) = ch.last() {
                        super::waves_controls::menu_ghost(cx, &m, menu, menu_rect);
                    }
                }
                // The button hands its matter to the menu: the menu's surface grows out of it.
                if let Some(&menu) = ch.last()
                    && open
                {
                    let time = cx.list().waves.time;
                    super::morph::announce(menu, screen_bar, bar.height() * 0.5, morph.progress, fade, time);
                }
                // The label is beside the button, not in it: it stays.
                if let Some(&label) = ch.first() {
                    cx.paint_child(label);
                }
                // The button *is* the surface that grows: while the morph runs, the surface (drawn by the
                // menu, or by the button as it shrinks back) has the button's look at its start, so the
                // capsule is not drawn twice. Only the button's text fades, quickly, while the rows come.
                // « Reduce motion »: the button stays and the menu fades over it.
                let morphing = morph.visible() && !fade;
                let shown = if out {
                    1.0
                } else if fade {
                    1.0 - p
                } else {
                    1.0 - (p / 0.35).clamp(0.0, 1.0)
                };
                // Pressed, the button reaches toward the pointer (see `jelly::PressDrop`), with its text.
                let drop = cx.state::<PickerState>().drop;
                let pushed = drop.transform(bar);
                if !morphing {
                    if shown < 1.0 {
                        cx.list().push(veka_graphics::DrawCommand::PushLayer {
                            opacity: shown.max(0.0),
                        });
                    }
                    let mirrored = rtl_mirror(cx, rect);
                    super::waves_controls::menu_button(
                        cx,
                        drop.rect(bar),
                        open || pressed.is_some(),
                        hovered.is_some(),
                    );
                    rtl_unmirror(cx, mirrored);
                    if shown < 1.0 {
                        cx.list().push(veka_graphics::DrawCommand::PopLayer);
                    }
                }
                if shown <= 0.0 {
                    return;
                }
                if shown < 1.0 {
                    cx.list()
                        .push(veka_graphics::DrawCommand::PushLayer { opacity: shown });
                }
                if let Some(t) = pushed {
                    // The texts follow the button as it shows: its move, mirrored there and back.
                    let mirrored = rtl_mirror(cx, rect);
                    cx.list().push(veka_graphics::DrawCommand::PushTransform(t));
                    let back = rtl_mirror(cx, rect);
                    debug_assert_eq!(mirrored, back);
                }
                for (i, &c) in ch.iter().enumerate() {
                    let choice = (1..ch.len().saturating_sub(2)).contains(&i);
                    if i + 2 == ch.len() && !indicator {
                        continue;
                    } else if i + 2 == ch.len() {
                        // A drawn chevron: the font may have no glyph for it.
                        let at = cx.rect_of(c).center();
                        let fg = env.color(&env.foreground);
                        super::waves_controls::chevron(cx, at, fg.with_alpha(fg.a * 0.7));
                    } else if choice && cur == Some(i - 1) {
                        cx.paint_child(c);
                    }
                }
                if pushed.is_some() {
                    let mirrored = env.layout_direction == crate::LayoutDirection::RightToLeft;
                    rtl_unmirror(cx, mirrored);
                    cx.list().push(veka_graphics::DrawCommand::PopTransform);
                    rtl_unmirror(cx, mirrored);
                }
                if shown < 1.0 {
                    cx.list().push(veka_graphics::DrawCommand::PopLayer);
                }
                // The menu, a layer, paints itself over everything.
                return;
            }
            let (lift, scale, pivot) = {
                let st = cx.state::<PickerState>();
                if st.animating || st.dragging {
                    (st.jelly.lift(), st.jelly.scale(), st.jelly.pivot())
                } else {
                    (0.0, (1.0, 1.0), 0.0)
                }
            };
            let choices = &cx.children()[1..cx.children().len() - 2];
            let icons = !choices.is_empty() && choices.iter().all(|&c| super::button::is_icon(cx.tree, c));
            let mirrored = rtl_mirror(cx, rect);
            super::waves_controls::segmented(
                cx, bar, w, shown, cur, hovered, pressed, dragging, lift, scale, pivot, icons,
            );
            rtl_unmirror(cx, mirrored);
            let ch = cx.children();
            for &c in &ch[..ch.len().saturating_sub(2)] {
                cx.paint_child(c);
            }
            return;
        }
        if self.style == PickerStyle::Menu {
            let fill = if open || pressed.is_some() {
                darken(bg, 0.12)
            } else if hovered.is_some() {
                darken(bg, 0.05)
            } else {
                bg
            };
            let mirrored = rtl_mirror(cx, rect);
            cx.list()
                .fill(Shape::RoundedRectangle(CornerRadii::all(6.0)), bar, fill);
            rtl_unmirror(cx, mirrored);
            // Le libellé, le choix courant, le chevron et le menu : les autres choix ne se dessinent pas.
            let ch = cx.children();
            for (i, &c) in ch.iter().enumerate() {
                let choice = (1..ch.len().saturating_sub(2)).contains(&i);
                let chevron = i + 2 == ch.len();
                if (!choice || cur == Some(i - 1)) && (indicator || !chevron) {
                    cx.paint_child(c);
                }
            }
            return;
        }
        let mirrored = rtl_mirror(cx, rect);
        cx.list()
            .fill(Shape::RoundedRectangle(CornerRadii::all(7.0)), bar, bg);
        for i in [hovered, pressed].into_iter().flatten() {
            if Some(i) != cur {
                let cell = Rect::new(bar.x() + w * i as f32, bar.y(), w, bar.height());
                let a = if pressed == Some(i) { 0.1 } else { 0.05 };
                cx.list().fill(
                    Shape::RoundedRectangle(CornerRadii::all(5.0)),
                    cell.inset(veka_foundation::Insets::all(2.0)),
                    Color::Black.with_alpha(a),
                );
            }
        }
        if let Some(t) = shown {
            let cell =
                Rect::new(bar.x() + w * t, bar.y(), w, bar.height()).inset(veka_foundation::Insets::all(2.0));
            cx.list().fill(
                Shape::RoundedRectangle(CornerRadii::all(5.5)),
                cell.inset(veka_foundation::Insets::all(-0.5)),
                Color::Black.with_alpha(0.1),
            );
            let sel = env.color(&Paint::from(Token::Background));
            cx.list()
                .fill(Shape::RoundedRectangle(CornerRadii::all(5.0)), cell, sel);
        }
        rtl_unmirror(cx, mirrored);
        // Sans le chevron ni le menu.
        let ch = cx.children();
        for &c in &ch[..ch.len().saturating_sub(2)] {
            cx.paint_child(c);
        }
    }

    /// The chevron of a menu button, unless a symbol is all it shows: it is then a circle, as a button that
    /// holds only an icon.
    fn chevron(&self, tree: &crate::tree::Tree, choice: Option<&crate::tree::NodeId>) -> bool {
        self.indicator && !choice.is_some_and(|&c| super::button::is_icon(tree, c))
    }

    /// A menu button on one line (`line_limit(1)`) gives up room: its title is cut in `width`.
    fn cut(&self, cx: &LayoutCx<'_>, control: Size, width: Option<f32>) -> Size {
        match width {
            Some(w) if self.style == PickerStyle::Menu && cx.env().text.max_lines == Some(1) => {
                Size::new(control.width.min(w.max(control.height)), control.height)
            }
            _ => control,
        }
    }

    fn segment_at(st: &PickerState, p: Point) -> Option<usize> {
        if st.count == 0 || !st.bar.contains(p) || st.segment <= 0.0 {
            return None;
        }
        Some((((p.x - st.bar.x()) / st.segment) as usize).min(st.count - 1))
    }

    fn control_size(&self, cx: &mut LayoutCx<'_>, choices: &[crate::tree::NodeId]) -> Size {
        let mut w: f32 = 0.0;
        let mut h: f32 = 0.0;
        for &c in choices {
            let s = cx.measure(c, Proposal::new(None, None));
            w = w.max(s.width);
            h = h.max(s.height);
        }
        let size = cx.env().control_size;
        // Symbols alone sit closer, as in a button that holds only an icon.
        let icons = !choices.is_empty() && choices.iter().all(|&c| super::button::is_icon(cx.tree, c));
        let margin = if icons {
            size.least_margin()
        } else {
            size.field_margin()
        };
        // As a button, it grows with a large text.
        let height = size.height().max(h + 2.0 * size.least_margin());
        match self.style {
            PickerStyle::Segmented => {
                let segment = w + 2.0 * margin;
                // Wider than high: the selection keeps clear space on both sides of a symbol.
                let segment = if icons {
                    segment.max((height * ICON_SEGMENT).round())
                } else {
                    segment
                };
                Size::new(segment * choices.len() as f32, height)
            }
            PickerStyle::Menu => {
                if self.chevron(cx.tree, choices.first()) {
                    Size::new(w + 2.0 * margin + CHEVRON, height)
                } else {
                    // « … » alone: a circle, as a button that holds only an icon.
                    Size::new(height.max(w + 2.0 * size.least_margin()), height)
                }
            }
        }
    }
}

pub(crate) fn hide(cx: &mut LayoutCx<'_>, c: crate::tree::NodeId, at: Point) {
    cx.measure(c, Proposal::exact(Size::ZERO));
    cx.place(c, Rect::new(at.x, at.y, 0.0, 0.0));
}

impl Primitive for PickerPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let role = match self.style {
            PickerStyle::Segmented => accesskit::Role::RadioGroup,
            _ => accesskit::Role::ComboBox,
        };
        Some(crate::access::AccessInfo::new(role))
    }

    fn name(&self) -> &'static str {
        "Picker"
    }

    fn form_label(&self) -> bool {
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::new(PickerState {
            shown: (self.index.get)().unwrap_or(0) as f32,
            ..Default::default()
        })
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        if env.font_weight.is_none() {
            env.font_weight = Some(veka_text::Weight::Medium);
        }
        crate::views::ControlSize::apply(env);
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let ch = cx.children();
        let choices = &ch[1..ch.len().saturating_sub(2).max(1)];
        let control = self.control_size(cx, choices);
        let control = self.cut(cx, control, p.width);
        labeled_size(cx, p, control)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let ch = cx.children();
        if ch.len() < 3 {
            return;
        }
        let (chevron, menu) = (ch[ch.len() - 2], ch[ch.len() - 1]);
        let choices: Vec<_> = ch[1..ch.len() - 2].to_vec();
        let n = choices.len();
        let margin = cx.env().control_size.field_margin();
        let control = self.control_size(cx, &choices);
        let mut control = self.cut(cx, control, Some(rect.width()));
        // Sans libellé, les segments se partagent toute la largeur.
        let label_w = cx.measure(ch[0], Proposal::new(None, None)).width;
        if label_w == 0.0 && self.style == PickerStyle::Segmented {
            control.width = rect.width().max(control.width);
        }
        let bar = labeled_place(cx, rect, control);
        let current = (self.index.get)();
        let waves = cx.env().waves_controls();
        let open = cx.state_and_text::<PickerState, _>(|st, _, _| st.open);
        let mut menu_rect = None;
        let mut segment = 0.0;
        match self.style {
            PickerStyle::Segmented => {
                let w = if n > 0 { bar.width() / n as f32 } else { 0.0 };
                segment = w;
                for (i, &c) in choices.iter().enumerate() {
                    let s = cx.measure(c, Proposal::new(Some(w), Some(bar.height())));
                    let cell = Rect::new(bar.x() + w * i as f32, bar.y(), w, bar.height());
                    cx.place(c, cell.centered(s));
                }
                hide(cx, chevron, bar.origin);
                hide(cx, menu, bar.origin);
            }
            PickerStyle::Menu => {
                let indicator = self.chevron(cx.tree, choices.first());
                for (i, &c) in choices.iter().enumerate() {
                    if Some(i) == current {
                        let room = bar.width() - 2.0 * margin - if indicator { CHEVRON } else { 0.0 };
                        let one_line = cx.env().text.max_lines == Some(1);
                        let s = cx.measure(c, Proposal::new(one_line.then_some(room.max(0.0)), None));
                        let y = bar.y() + (bar.height() - s.height) * 0.5;
                        let x = if indicator {
                            bar.x() + margin
                        } else {
                            bar.x() + (bar.width() - s.width) * 0.5
                        };
                        cx.place(c, Rect::new(x, y, s.width, s.height));
                    } else {
                        hide(cx, c, bar.origin);
                    }
                }
                if indicator {
                    let s = cx.measure(chevron, Proposal::new(None, None));
                    let x = bar.max_x() - margin - s.width;
                    cx.place(
                        chevron,
                        Rect::new(x, bar.y() + (bar.height() - s.height) * 0.5, s.width, s.height),
                    );
                } else {
                    hide(cx, chevron, bar.origin);
                }
                if open {
                    // Without a current choice: under the button, or above it without room; never out of the window.
                    let (win, s) = menu_room(cx, menu, bar);
                    let out = win != cx.window_rect();
                    let w = s.width.max(bar.width());
                    let mut y = bar.max_y() + 4.0;
                    if out {
                        // Out of a small window: beside the button, which stays in view.
                        y = beside(win, bar, 4.0, s.height);
                    } else if waves {
                        // Abstract Waves: the menu grows out of its button, from where the button is.
                        y = bar.y();
                        if y + s.height > win.max_y() {
                            y = (bar.max_y() - s.height).max(win.y());
                        }
                    } else if y + s.height > win.max_y() && bar.y() - 4.0 - s.height >= win.y() {
                        y = bar.y() - 4.0 - s.height;
                    }
                    let y = menu_y(win, y, s.height);
                    // The menu starts where its button does: on its right side, right to left.
                    let shown = on_screen(cx.env(), rect, bar);
                    let x = if cx.env().layout_direction == crate::LayoutDirection::RightToLeft {
                        shown.max_x() - w
                    } else {
                        shown.x()
                    };
                    let x = x.min(win.max_x() - w).max(win.x());
                    let mut r = Rect::new(x, y, w, s.height);
                    let opens = cx.child_state::<MenuState>(menu).is_some_and(|st| !st.was_open);
                    cx.measure(menu, Proposal::exact(r.size));
                    cx.place(menu, r);
                    // A menu of commands has no choice to put over its title.
                    let prim = cx.child_prim(menu);
                    let of_choices = (prim.as_ref() as &dyn Any)
                        .downcast_ref::<MenuPrim>()
                        .is_some_and(|m| m.current.is_some());
                    if let Some(i) = current.filter(|_| of_choices || !out)
                        && let Some(&choice) = choices.get(i)
                    {
                        r = place_over_choice(cx, menu, i, choice, r, s.width, shown, opens, win);
                    }
                    menu_rect = Some(r);
                } else {
                    hide(cx, menu, bar.origin);
                }
            }
        }
        cx.state_and_text::<PickerState, _>(|st, _, _| {
            if let Some(r) = menu_rect {
                st.menu_rect = r;
            }
            st.segment = segment;
            st.bar = bar;
            st.count = n;
        });
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = cx.state::<PickerState>();
        let closing = self.style == PickerStyle::Menu && !st.open && st.morph.visible();
        if closing && cx.env().waves_controls() {
            // The menu goes back into the button over the views around, which are drawn after it.
            crate::tree::paint_above(cx, |cx| self.paint_now(cx, rect));
        } else {
            self.paint_now(cx, rect);
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let event = rtl_event(cx.env(), cx.rect(), event);
        let reduce = cx.env().reduce_motion && !cx.env().ignore_reduce_motion;
        let waves = cx.env().waves_controls();
        let menu = self.style == PickerStyle::Menu;
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        let at = |st: &PickerState, p: Point| {
            if menu {
                st.bar.contains(p).then_some(0)
            } else {
                Self::segment_at(st, p)
            }
        };
        let cur = (self.index.get)();
        let disabled = cx.env().disabled;
        let st = cx.state::<PickerState>();
        match event {
            PointerEvent::Move { position, .. } => {
                st.pointer = position;
                st.hovered = at(st, position);
                if let Some((x0, grab)) = st.grab
                    && !disabled
                    && (st.dragging || (position.x - x0).abs() >= 3.0)
                {
                    // The selection is dragged, as a slider's knob, and stays in the bar.
                    let last = st.count.saturating_sub(1) as f32;
                    let to = ((position.x - grab - st.bar.x()) / st.segment.max(1.0)).clamp(0.0, last);
                    if !st.dragging {
                        st.behind = if reduce { 0.0 } else { st.shown - to };
                        st.animating = !reduce;
                        r.animate = st.animating;
                    }
                    st.dragging = true;
                    st.pressed = None;
                    st.shown = to;
                } else if st.pressed.is_some() && !menu {
                    // A press on another segment follows the pointer: released, it chooses where it is.
                    st.pressed = at(st, position).or(st.pressed);
                }
            }
            PointerEvent::Down { position } => {
                st.pressed = at(st, position);
                st.pointer = position;
                if menu && waves && !reduce && st.pressed.is_some() {
                    // Abstract Waves: the button reaches toward the pointer while it is held.
                    st.last = None;
                    r.animate = true;
                }
                st.dragging = false;
                st.behind = 0.0;
                st.grab = match (menu, st.pressed, cur) {
                    (false, Some(i), Some(c)) if st.count > 1 => {
                        if !st.animating {
                            st.shown = c as f32;
                            st.jelly.place(st.shown * st.segment);
                            st.jelly.set_lift(0.0);
                        }
                        let offset = if i == c {
                            position.x - st.bar.x() - st.segment * st.shown
                        } else {
                            // The selection leaves its segment and comes under the pointer.
                            st.segment * 0.5
                        };
                        Some((position.x, offset))
                    }
                    _ => None,
                };
                if !reduce && st.grab.is_some() {
                    // In Abstract Waves, the selection being touched swells into a lens.
                    st.animating = true;
                    st.last = None;
                    r.animate = true;
                }
            }
            PointerEvent::Up { .. } if st.dragging => {
                // Released after a drag: the selection slides to the nearest segment.
                st.dragging = false;
                st.grab = None;
                st.pressed = None;
                let i = st.shown.round() as usize;
                st.shown += std::mem::take(&mut st.behind);
                st.animating = !reduce;
                st.last = None;
                r.animate = st.animating;
                if cur != Some(i) {
                    let set = self.index.set.clone();
                    r.action = Some(crate::element::Action::new(move || set(Some(i))));
                }
            }
            PointerEvent::Up { position, .. } => {
                st.grab = None;
                let hit = at(st, position).filter(|&i| st.pressed == Some(i));
                st.pressed = None;
                if menu {
                    if hit.is_some() {
                        st.open = !st.open;
                        r.relayout = true;
                        if waves {
                            r.animate |= st.morph.set_open(st.open);
                        }
                    }
                } else if let Some(i) = hit {
                    let cur = (self.index.get)();
                    if cur != Some(i) {
                        if !st.animating {
                            st.shown = cur.unwrap_or(i) as f32;
                            st.jelly.place(st.shown * st.segment);
                            st.jelly.set_lift(0.0);
                        }
                        st.animating = !reduce && cur.is_some();
                        st.last = None;
                        r.animate = st.animating;
                        let set = self.index.set.clone();
                        r.action = Some(crate::element::Action::new(move || set(Some(i))));
                    }
                }
            }
            PointerEvent::Leave => {
                st.hovered = None;
                st.pressed = None;
            }
        }
        r
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let waves = cx.env().waves_controls();
        let st = cx.state::<PickerState>();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            relayout: true,
            ..Default::default()
        };
        if message.is::<crate::primitive::DismissOverlay>() {
            st.open = false;
        } else if let Some(MenuMessage::Choose(i)) = message.downcast_ref::<MenuMessage>() {
            st.open = false;
            let (set, i) = (self.index.set.clone(), *i);
            r.action = Some(crate::element::Action::new(move || set(Some(i))));
        } else {
            return EventResult::default();
        }
        if waves {
            // The menu shrinks back into its button.
            r.animate = st.morph.set_open(false);
        }
        st.hovered = None;
        r
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let (response, damping) = {
            let t = super::waves_controls::tune(cx.env(), crate::ControlKind::Menu);
            (t.response, t.damping)
        };
        let chosen = (self.index.get)().unwrap_or(0);
        let waves = cx.env().waves_controls();
        let reduce = cx.env().reduces_motion();
        let st = cx.state::<PickerState>();
        let target = st.held().unwrap_or(chosen) as f32;
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        // The dragged selection catches up with the pointer.
        st.behind *= (-dt / 0.06).exp();
        if st.behind.abs() < 0.002 {
            st.behind = 0.0;
        }
        let sliding = if waves && !reduce {
            // Abstract Waves: the selection is a drop that lifts into a lens, travels on a spring,
            // stretched by its speed, wobbles as it lands, then sinks back flat.
            let w = st.segment.max(1.0);
            let style = super::jelly::JellyStyle::SELECTION;
            let held = st.dragging || st.grab.is_some();
            let to = if st.dragging {
                (st.shown + st.behind) * w
            } else {
                target * w
            };
            if !st.jelly.placed() {
                st.jelly.place(st.shown * w);
            }
            let lift = if held || st.jelly.traveling(to) { 1.0 } else { 0.0 };
            let moving = st.jelly.step(&style, to, st.dragging, lift, dt);
            if !st.dragging {
                st.shown = st.jelly.pos() / w;
            }
            st.animating && (moving || held)
        } else {
            st.animating && (st.behind != 0.0 || (!st.dragging && approach(&mut st.shown, target, dt)))
        };
        st.animating = sliding;
        let morphing = st.morph.moving() && st.morph.step_with(now, response, damping);
        let held = self.style == PickerStyle::Menu && st.pressed.is_some() && waves && !reduce;
        let bar = st.bar;
        let pointer = st.pointer;
        let pressing = st.drop.step_at(held, pointer, bar, dt) || held;
        TickResult {
            repaint: true,
            active: sliding || morphing || pressing,
            ..Default::default()
        }
    }
}

const MENU_PADDING: f32 = 4.0;

/// Le menu d'un `Picker` : une couche au-dessus de la fenêtre, ouverte par son `Picker`.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuPrim {
    /// Le choix courant (surligné à l'ouverture).
    pub current: Option<usize>,
    /// Les lignes qu'on ne choisit pas (filets, texte) : le clavier les saute. Vide : toutes se choisissent.
    pub inert: Vec<bool>,
}

impl MenuPrim {
    fn is_inert(&self, i: usize) -> bool {
        self.inert.get(i).copied().unwrap_or(false)
    }

    /// La ligne à choisir après `from` (ou avant, si `forward` est faux), en sautant les lignes inertes.
    fn step(&self, from: Option<usize>, forward: bool, n: usize) -> Option<usize> {
        let mut i = from;
        for _ in 0..n {
            i = match (i, forward) {
                (None, true) => Some(0),
                (None, false) => n.checked_sub(1),
                (Some(h), true) => (h + 1 < n).then_some(h + 1),
                (Some(h), false) => h.checked_sub(1),
            };
            match i {
                Some(k) if !self.is_inert(k) => return Some(k),
                Some(_) => {}
                None => return from,
            }
        }
        from
    }
}

/// The room a menu too tall for its window keeps from the window's edges.
const MENU_EDGE: f32 = 8.0;

/// The layer of a menu: its lines, in a view that scrolls when the window has no room for all of them.
pub(crate) fn menu_layer(current: Option<usize>, inert: Vec<bool>, rows: Vec<Element>) -> Element {
    let rows = Element::new(MenuRowsPrim, rows);
    let scroll = crate::views::scroll_view(crate::views::ScrollAxes::VERTICAL, rows);
    Element::new(MenuPrim { current, inert }, vec![scroll])
}

/// The size of the open menu `menu` where it has `room` points of height: its own, or less, and it scrolls.
pub(crate) fn menu_size(cx: &mut LayoutCx<'_>, menu: crate::tree::NodeId, room: f32) -> Size {
    let s = cx.measure(menu, Proposal::new(None, None));
    if s.height <= room {
        s
    } else {
        // Its scroll bar is beside its lines.
        let width = s.width + super::scroll::INDICATOR_GUTTER;
        Size::new(width, (room - 2.0 * MENU_EDGE).max(room * 0.5))
    }
}

/// Where the menu `menu`, opened from `anchor`, has to stay, and its size there (see
/// [`LayoutCx::overlay_room`]).
pub(crate) fn menu_room(cx: &mut LayoutCx<'_>, menu: crate::tree::NodeId, anchor: Rect) -> (Rect, Size) {
    let natural = cx.measure(menu, Proposal::new(None, None));
    let room = cx.overlay_room(natural, anchor);
    (room, menu_size(cx, menu, room.height()))
}

/// Where an open layer of this `height` goes out of the window: `gap` under `anchor`, or above it if it only
/// fits there.
pub(crate) fn beside(room: Rect, anchor: Rect, gap: f32, height: f32) -> f32 {
    let (below, above) = (anchor.max_y() + gap, anchor.y() - gap - height);
    let y = if below + height > room.max_y() && above >= room.y() {
        above
    } else {
        below
    };
    menu_y(room, y, height)
}

/// The top of a menu of this `height` that would like to be at `y`: inside the window, as far from its top as
/// from its bottom when the menu fills it.
pub(crate) fn menu_y(win: Rect, y: f32, height: f32) -> f32 {
    let free = win.height() - height;
    let edge = if free <= 2.0 * MENU_EDGE { free * 0.5 } else { 0.0 };
    y.min(win.max_y() - edge - height).max(win.y() + edge)
}

/// The first text shown in `node`, or `node` itself without one.
fn text_in(tree: &crate::tree::Tree, node: crate::tree::NodeId) -> crate::tree::NodeId {
    fn find(tree: &crate::tree::Tree, node: crate::tree::NodeId) -> Option<crate::tree::NodeId> {
        let n = &tree.nodes[node];
        if n.prim.name() == "Text" {
            return Some(node);
        }
        n.children.iter().find_map(|&c| find(tree, c))
    }
    find(tree, node).unwrap_or(node)
}

/// Moves the open menu of a picker, just placed at `r`, so that the text of its line `index` lies exactly over
/// the text of `choice` in the button, as the pop-up buttons of macOS do. The menu stays in `win` and keeps
/// covering `button`; `width` is the width its lines need. When it `opens` cut by the window, it scrolls to keep
/// the line there. Returns where the menu is.
#[allow(clippy::too_many_arguments)]
fn place_over_choice(
    cx: &mut LayoutCx<'_>,
    menu: crate::tree::NodeId,
    index: usize,
    choice: crate::tree::NodeId,
    r: Rect,
    width: f32,
    button: Rect,
    opens: bool,
    win: Rect,
) -> Rect {
    let Some(&scroll) = cx.children_of(menu).first() else {
        return r;
    };
    let Some(&rows) = cx.children_of(scroll).first() else {
        return r;
    };
    let Some(&line) = cx.children_of(rows).get(index) else {
        return r;
    };
    let target = cx.tree.nodes[text_in(cx.tree, choice)].layout_rect;
    let text = cx.tree.nodes[text_in(cx.tree, line)].layout_rect;
    let top = cx.tree.nodes[rows].layout_rect.y();
    // The top of the menu if it did not scroll: the line keeps its place while the person scrolls.
    let wanted = target.center().y - (text.center().y - top) - MENU_PADDING;
    let y = menu_y(win, wanted, r.height());
    let (x, w) = if cx.env().layout_direction == crate::LayoutDirection::RightToLeft {
        let right = (r.max_x() + target.max_x() - text.max_x()).max(button.max_x());
        let w = width.max(right - button.x());
        (right - w, w)
    } else {
        let x = (r.x() + target.x() - text.x()).min(button.x());
        (x, width.max(button.max_x() - x))
    };
    let x = x.min(win.max_x() - w).max(win.x());
    let r = Rect::new(x, y, w, r.height());
    cx.measure(menu, Proposal::exact(r.size));
    cx.place(menu, r);
    if opens && let Some(st) = cx.child_state::<crate::views::ScrollState>(scroll) {
        st.go_to(veka_foundation::Vector::new(0.0, y - wanted), false);
        cx.place(menu, r);
    }
    r
}

/// The lines of a menu, one under the other: what scrolls in it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuRowsPrim;

impl Primitive for MenuRowsPrim {
    fn name(&self) -> &'static str {
        "MenuRows"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        // Its menu is closed.
        if p.width.is_some_and(|w| w <= 0.0) {
            return Size::ZERO;
        }
        let (mut w, mut h) = (0.0f32, 0.0);
        for c in cx.children() {
            let s = cx.measure(c, Proposal::new(None, None));
            w = w.max(s.width);
            h += s.height;
        }
        Size::new(p.width.unwrap_or(w), h)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let mut y = rect.y();
        // The scroll bar, on the right in both directions, is beside the lines, not over the highlighted one.
        let scrolls = cx.scroll_ancestor().is_some_and(|s| s.max_offset().y > 0.0);
        let gutter = if scrolls {
            super::scroll::INDICATOR_GUTTER
        } else {
            0.0
        };
        let rtl = cx.env().layout_direction == crate::LayoutDirection::RightToLeft;
        let x = rect.x() + if rtl { gutter } else { 0.0 };
        let width = (rect.width() - gutter).max(0.0);
        for c in cx.children() {
            if rect.width() <= 0.0 {
                hide(cx, c, rect.origin);
                continue;
            }
            let h = cx.measure(c, Proposal::new(None, None)).height;
            let r = Rect::new(x, y, width, h);
            cx.measure(c, Proposal::exact(r.size));
            cx.place(c, r);
            y += h;
        }
    }
}

/// The line that the open menu `menu` highlights, to be shown when the arrows reach it.
pub(crate) fn highlighted_row(
    tree: &crate::tree::Tree,
    menu: crate::tree::NodeId,
) -> Option<crate::tree::NodeId> {
    let i = tree.nodes[menu].state.downcast_ref::<MenuState>()?.highlight?;
    let scroll = tree.live_children_iter(menu).next()?;
    let rows = tree.live_children_iter(scroll).next()?;
    tree.live_children_iter(rows).nth(i)
}

/// L'état d'un menu : l'élément surligné et la place des éléments.
#[derive(Default)]
pub struct MenuState {
    highlight: Option<usize>,
    /// Where the lines are from the top of the first one, however the menu is scrolled.
    rows: Vec<Rect>,
    was_open: bool,
    /// Where the highlight is drawn while it slides to another line (as `rows`), and the last tick.
    glide: Option<Rect>,
    last: Option<f64>,
}

impl MenuState {
    /// The line highlighted (pointer or arrows).
    pub fn highlight(&self) -> Option<usize> {
        self.highlight
    }

    /// Highlights the line `to`; returns whether the highlight slides there from the line it was on.
    fn go(&mut self, to: Option<usize>, motion: bool) -> bool {
        if to == self.highlight {
            return false;
        }
        let row = |i: Option<usize>| i.and_then(|i| self.rows.get(i).copied());
        let from = self.glide.or(row(self.highlight));
        self.glide = from.filter(|_| motion && row(to).is_some());
        self.last = None;
        self.highlight = to;
        self.glide.is_some()
    }
}

impl Primitive for MenuPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::Menu))
    }

    fn name(&self) -> &'static str {
        "Menu"
    }

    fn is_overlay(&self) -> bool {
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<MenuState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        let s = match cx.children().first() {
            Some(&scroll) => cx.measure(scroll, Proposal::new(None, None)),
            None => Size::ZERO,
        };
        Size::new(s.width + 2.0 * MENU_PADDING, s.height + 2.0 * MENU_PADDING)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let open = rect.width() > 0.0 && rect.height() > 0.0;
        let current = self.current;
        let opens = cx.state_and_text::<MenuState, _>(|st, _, _| open && !st.was_open);
        let mut rows = Vec::new();
        if let Some(&scroll) = cx.children().first() {
            if open {
                let inner = rect.inset(veka_foundation::Insets::all(MENU_PADDING));
                cx.measure(scroll, Proposal::exact(inner.size));
                cx.place(scroll, inner);
                if let Some(&content) = cx.children_of(scroll).first() {
                    let origin = cx.tree.nodes[content].layout_rect.origin;
                    rows = cx
                        .children_of(content)
                        .iter()
                        .map(|&c| {
                            let r = cx.tree.nodes[c].layout_rect;
                            Rect::new(r.x() - origin.x, r.y() - origin.y, r.width(), r.height())
                        })
                        .collect();
                }
                if opens {
                    // From the top, or with the current choice in the middle.
                    let row = current.and_then(|i| rows.get(i));
                    let y = row.map_or(0.0, |r| r.center().y - inner.height() * 0.5);
                    if let Some(st) = cx.child_state::<crate::views::ScrollState>(scroll) {
                        st.go_to(veka_foundation::Vector::new(0.0, y), false);
                    }
                    cx.place(scroll, inner);
                }
            } else {
                hide(cx, scroll, rect.origin);
            }
        }
        cx.state_and_text::<MenuState, _>(|st, _, _| {
            if opens {
                st.highlight = current;
            }
            if !open {
                st.highlight = None;
                st.glide = None;
            }
            st.was_open = open;
            st.rows = rows;
        });
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::RoundedRectangle(CornerRadii::all(8.0)))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let env = cx.env().clone();
        // The lines show where the scroll has moved them.
        let scroll = cx.children().first().copied();
        let content = scroll.and_then(|s| cx.tree.live_children_iter(s).next());
        let origin = content.map_or(rect.origin, |c| cx.rect_of(c).origin);
        let st = cx.state::<MenuState>();
        let hl = st
            .highlight
            .and_then(|i| st.rows.get(i).copied())
            .map(|r| st.glide.unwrap_or(r))
            .map(|r| Rect::new(r.x() + origin.x, r.y() + origin.y, r.width(), r.height()));
        // The highlight of a line partly scrolled away is cut with it.
        let view = rect.inset(veka_foundation::Insets::all(MENU_PADDING));
        let cut = hl
            .filter(|h| h.y() < view.y() - 0.5 || h.max_y() > view.max_y() + 0.5)
            .map(|_| view);
        if env.waves_controls() {
            super::waves_controls::menu(cx, rect, hl, cut);
            return;
        }
        let shape = Shape::RoundedRectangle(CornerRadii::all(8.0));
        cx.list().fill(
            shape,
            rect.inset(veka_foundation::Insets::all(-6.0)),
            Color::Black.with_alpha(0.06),
        );
        cx.list().fill(
            shape,
            rect.inset(veka_foundation::Insets::all(-1.0)),
            Color::Black.with_alpha(0.12),
        );
        let mut bg = env.color(&Paint::from(Token::MenuBackground));
        if bg.a == 0.0 {
            bg = env.color(&Paint::from(Token::Background));
        }
        cx.list().fill(shape, rect, bg);
        if let Some(r) = hl {
            let mut a = env.color(&Paint::from(Token::MenuAccent));
            if a.a == 0.0 {
                a = env.color(&env.accent);
            }
            if let Some(rect) = cut {
                cx.list().push(veka_graphics::DrawCommand::PushClip {
                    shape: Shape::Rectangle,
                    rect,
                });
            }
            cx.list().fill(
                Shape::RoundedRectangle(CornerRadii::all(8.0 - MENU_PADDING)),
                r,
                a.with_alpha(a.a * 0.22),
            );
            if cut.is_some() {
                cx.list().push(veka_graphics::DrawCommand::PopClip);
            }
        }
        cx.paint_children();
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let st = cx.state::<MenuState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        let to = st.highlight.and_then(|i| st.rows.get(i).copied());
        let active = match (&mut st.glide, to) {
            (Some(r), Some(to)) => glide(r, to, dt),
            _ => false,
        };
        if !active {
            st.glide = None;
        }
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn pointer(&self, _cx: &mut EventCx<'_>, _event: PointerEvent) -> EventResult {
        // Les clics sur le bord du menu s'arrêtent là.
        EventResult {
            handled: true,
            ..Default::default()
        }
    }

    // A menu too tall for its window always says that it scrolls. The settings of the scroll views around its
    // control are not about it.
    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.scroll_indicators = crate::views::ScrollIndicators::Visible;
        env.scroll_disabled = false;
        env.scroll_bounce = crate::views::ScrollBounce::BasedOnSize;
        env.scroll_anchor = None;
        env.scroll_target_behavior = None;
        env.scroll_clip_disabled = false;
        env.content_margins = veka_foundation::Insets::all(0.0);
        true
    }

    // What its lines do not scroll stays in the menu: neither the page nor the menu under it moves.
    fn scroll(
        &self,
        _cx: &mut EventCx<'_>,
        _event: &crate::primitive::ScrollEvent,
    ) -> crate::primitive::ScrollResult {
        crate::primitive::ScrollResult::Consumed
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        if let Some(MenuMessage::Hover(i)) = message.downcast_ref::<MenuMessage>() {
            let motion = !cx.env().reduces_motion();
            let st = cx.state::<MenuState>();
            let changed = st.highlight != Some(*i);
            let animate = st.go(Some(*i), motion);
            // A submenu opens or closes with the highlight.
            return EventResult {
                handled: true,
                repaint: changed,
                relayout: changed,
                animate,
                ..Default::default()
            };
        }
        EventResult::default()
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &crate::primitive::KeyEvent) -> EventResult {
        use veka_foundation::Key as K;
        let rect = cx.rect();
        if rect.width() <= 0.0 {
            return EventResult::default();
        }
        let motion = !cx.env().reduces_motion();
        let st = cx.state::<MenuState>();
        let n = st.rows.len();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        match event.key {
            K::ArrowDown => {
                let to = self.step(st.highlight, true, n);
                r.animate = st.go(to, motion);
                r.reveal = true;
            }
            K::ArrowUp => {
                let to = self.step(st.highlight, false, n);
                r.animate = st.go(to, motion);
                r.reveal = true;
            }
            K::Enter | K::Character(' ') => match st.highlight {
                Some(h) => r.message = Some(Rc::new(MenuMessage::Choose(h))),
                None => r.message = Some(Rc::new(crate::primitive::DismissOverlay)),
            },
            K::Escape => r.message = Some(Rc::new(crate::primitive::DismissOverlay)),
            // ← and → go on: a menu bar moves to the next menu.
            K::ArrowLeft | K::ArrowRight => return EventResult::default(),
            _ => {}
        }
        r
    }
}

/// Un élément d'un menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItemPrim {
    pub index: usize,
    /// La ligne ne se choisit pas (texte seul) : le pointeur la traverse sans rien dire au menu.
    pub inert: bool,
    /// The content takes the whole width of the line: what it holds after its spacer sits at the trailing edge.
    pub fill: bool,
    /// Its action, for the shortcut that wraps it (the menu runs it when the line is chosen).
    pub action: Option<Action>,
}

pub(crate) const ITEM_PADDING: veka_foundation::Insets = veka_foundation::Insets::new(4.0, 8.0, 4.0, 12.0);

impl Primitive for MenuItemPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        if self.inert {
            return None;
        }
        Some(crate::access::AccessInfo::clickable(accesskit::Role::MenuItem))
    }

    fn name(&self) -> &'static str {
        "MenuItem"
    }

    fn primary_action(&self) -> Option<Action> {
        self.action.clone()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let s = cx
            .children()
            .first()
            .map_or(Size::ZERO, |&c| cx.measure(c, Proposal::new(None, None)));
        let w = s.width + ITEM_PADDING.horizontal();
        Size::new(
            p.width
                .filter(|w| w.is_finite())
                .unwrap_or(w)
                .max(w.min(p.width.unwrap_or(w))),
            s.height + ITEM_PADDING.vertical(),
        )
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        if let Some(&c) = cx.children().first() {
            let inner = rect.inset(ITEM_PADDING);
            let s = cx.measure(c, Proposal::new(None, None));
            cx.place(
                c,
                Rect::new(
                    inner.x(),
                    inner.y() + (inner.height() - s.height) * 0.5,
                    if self.fill { f32::INFINITY } else { s.width }.min(inner.width().max(0.0)),
                    s.height,
                ),
            );
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn pointer(&self, _cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let message: Option<Rc<dyn Any>> = match event {
            _ if self.inert => None,
            PointerEvent::Move { inside: true, .. } => Some(Rc::new(MenuMessage::Hover(self.index))),
            PointerEvent::Up { inside: true, .. } => Some(Rc::new(MenuMessage::Choose(self.index))),
            _ => None,
        };
        EventResult {
            handled: true,
            message,
            ..Default::default()
        }
    }
}

// --- Divider -----------------------------------------------------------------------------------------

/// Un filet, comme `Divider` de SwiftUI : horizontal dans une `VStack`, vertical dans une `HStack`.
#[allow(non_snake_case)]
pub fn Divider() -> Element {
    Element::new(DividerPrim, Vec::new())
}

/// Le primitive de `Divider`. Les piles lui donnent sa taille (1 point sur leur axe, toute la largeur
/// sur l'autre).
#[derive(Clone, Debug, PartialEq)]
pub struct DividerPrim;

/// L'épaisseur d'un `Divider`.
pub const DIVIDER_THICKNESS: f32 = 1.0;

impl Primitive for DividerPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "Divider"
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        // Hors d'une pile : horizontal.
        Size::new(
            p.width.filter(|w| w.is_finite()).unwrap_or(0.0),
            DIVIDER_THICKNESS,
        )
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let c = cx.env().color(&Paint::from(Token::Separator));
        cx.list().fill(Shape::Rectangle, rect, c);
    }
}
