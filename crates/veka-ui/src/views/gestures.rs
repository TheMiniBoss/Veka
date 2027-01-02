//! Pointer gestures, as in SwiftUI: `DragGesture`, `SpatialTapGesture`, `LongPressGesture`, `MagnifyGesture`,
//! `RotateGesture`, hover, the scroll wheel on any view, geometry changes and the area that takes the pointer.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> Element {
//! let mut offset = State::new(Vector::new(0.0, 0.0));
//! Circle()
//!     .frame(40, 40)
//!     .gesture(DragGesture::new().on_changed(move |v| offset.set(v.translation)))
//!     .on_hover(|inside| println!("{inside}"))
//! # }
//! ```
//!
//! Locations are in the view's own coordinates, in points, from its top left corner. A gesture that
//! started keeps the pointer until it is released, even outside the view or the window.
//!
//! When several gestures are under the pointer (a view's own and its parents'), they all follow it; the
//! innermost one that recognizes first wins and the others are cancelled, unless they were added with
//! `.simultaneous_gesture` (they keep going) or `.high_priority_gesture` (they are asked first).

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::{Modifiers, Point, Rect, ScrollPhase, Vector};
use veka_graphics::Shape;

use crate::element::{Action, Element};
use crate::primitive::{EventCx, EventResult, PointerEvent, Primitive, TickResult};

type Callback<T> = Rc<RefCell<dyn FnMut(T)>>;

fn callback<T: 'static>(f: impl FnMut(T) + 'static) -> Callback<T> {
    Rc::new(RefCell::new(f))
}

/// An action that calls `f` with `v`.
fn call<T: Clone + 'static>(f: &Option<Callback<T>>, v: T) -> Option<Action> {
    let f = f.clone()?;
    Some(Action::new(move || {
        if let Ok(mut f) = f.try_borrow_mut() {
            f(v.clone());
        }
    }))
}

/// Two actions after each other.
fn both(a: Option<Action>, b: Option<Action>) -> Option<Action> {
    match (a, b) {
        (Some(a), Some(b)) => Some(Action::new(move || {
            a.call();
            b.call();
        })),
        (a, b) => a.or(b),
    }
}

// --- Values ----------------------------------------------------------------------------------------

/// Where a drag is, given to `DragGesture`'s callbacks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragValue {
    /// Where the pointer is now.
    pub location: Point,
    /// Where it was pressed.
    pub start_location: Point,
    /// `location - start_location`.
    pub translation: Vector,
    /// Points per second, over the last moments of the drag.
    pub velocity: Vector,
    /// Where the drag would stop if the view kept its velocity and slowed down (to throw a view).
    pub predicted_end_location: Point,
    pub predicted_end_translation: Vector,
    /// The modifier keys held (⇧, ⌘…).
    pub modifiers: Modifiers,
    /// Seconds since the press.
    pub time: f64,
    /// The mouse button that started the drag.
    pub button: crate::PointerButton,
}

/// A click with its place, given to `SpatialTapGesture`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialTapValue {
    pub location: Point,
    /// 1 for a click, 2 for a double click…
    pub count: u32,
    pub modifiers: Modifiers,
    /// The mouse button that clicked.
    pub button: crate::PointerButton,
}

/// A pinch on the trackpad (or ⌃ + wheel on Windows), given to `MagnifyGesture`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifyValue {
    /// 1 at the start; 2 when the fingers moved twice as far apart.
    pub magnification: f32,
    /// Where the pinch started.
    pub start_location: Point,
}

/// Two fingers turning on the trackpad, given to `RotateGesture`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotateValue {
    /// The turn since the start, in degrees, clockwise (as `.rotation_effect` takes it).
    pub rotation: f32,
    /// Where the turn started.
    pub start_location: Point,
}

/// A press held long enough, given to `LongPressGesture`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongPressValue {
    pub location: Point,
    /// The modifier keys held (⇧, ⌘…).
    pub modifiers: Modifiers,
}

/// The pointer over a view, given to `.on_continuous_hover`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoverPhase {
    /// The pointer is over the view, at this location.
    Active(Point),
    /// It left.
    Ended,
}

impl HoverPhase {
    /// The location while active.
    pub fn location(self) -> Option<Point> {
        match self {
            HoverPhase::Active(p) => Some(p),
            HoverPhase::Ended => None,
        }
    }
}

/// The wheel or the trackpad over a view, given to `.on_scroll_wheel`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollWheelValue {
    pub location: Point,
    /// In points, `y` positive towards the bottom of the content (as a `ScrollView`).
    pub delta: Vector,
    pub phase: ScrollPhase,
    pub modifiers: Modifiers,
}

// --- Gestures --------------------------------------------------------------------------------------

/// A drag: `on_changed` while the pointer moves (after `minimum_distance`), `on_ended` at the release.
#[derive(Clone)]
pub struct DragGesture {
    minimum_distance: f32,
    buttons: Vec<crate::PointerButton>,
    on_changed: Option<Callback<DragValue>>,
    on_ended: Option<Callback<DragValue>>,
}

impl Default for DragGesture {
    fn default() -> Self {
        Self::new()
    }
}

impl DragGesture {
    /// A drag that starts after the pointer moved 10 points (SwiftUI's default).
    pub fn new() -> Self {
        Self {
            minimum_distance: 10.0,
            buttons: vec![crate::PointerButton::Primary],
            on_changed: None,
            on_ended: None,
        }
    }

    /// How far the pointer must move before the drag starts; 0: at the press.
    pub fn minimum_distance(mut self, d: f32) -> Self {
        self.minimum_distance = d.max(0.0);
        self
    }

    /// The mouse buttons that drag (the left one by default): `[Secondary, Middle]` for a camera panned
    /// with the right or the middle button. A right click that does not move still opens the context menu
    /// of `.context_menu_on_release`; a right drag does not.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = crate::PointerButton>) -> Self {
        self.buttons = buttons.into_iter().collect();
        self
    }

    pub fn on_changed(mut self, f: impl FnMut(DragValue) + 'static) -> Self {
        self.on_changed = Some(callback(f));
        self
    }

    pub fn on_ended(mut self, f: impl FnMut(DragValue) + 'static) -> Self {
        self.on_ended = Some(callback(f));
        self
    }
}

/// A click (or a double click…) with its location.
#[derive(Clone)]
pub struct SpatialTapGesture {
    count: u32,
    /// The mouse buttons it takes (the left one by default).
    buttons: Vec<crate::PointerButton>,
    on_ended: Option<Callback<SpatialTapValue>>,
}

impl Default for SpatialTapGesture {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialTapGesture {
    pub fn new() -> Self {
        Self {
            count: 1,
            buttons: vec![crate::PointerButton::Primary],
            on_ended: None,
        }
    }

    /// The number of clicks: 2 for a double click.
    pub fn count(mut self, count: u32) -> Self {
        self.count = count.max(1);
        self
    }

    /// The mouse buttons it takes: `[PointerButton::Secondary]` for an action on a right click (the
    /// context menu does not open then). `SpatialTapValue::button` says which one clicked.
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = crate::PointerButton>) -> Self {
        self.buttons = buttons.into_iter().collect();
        self
    }

    pub fn on_ended(mut self, f: impl FnMut(SpatialTapValue) + 'static) -> Self {
        self.on_ended = Some(callback(f));
        self
    }
}

/// A pinch to zoom: `on_changed` while the fingers move, `on_ended` when they lift.
#[derive(Clone, Default)]
pub struct MagnifyGesture {
    on_changed: Option<Callback<MagnifyValue>>,
    on_ended: Option<Callback<MagnifyValue>>,
}

impl MagnifyGesture {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_changed(mut self, f: impl FnMut(MagnifyValue) + 'static) -> Self {
        self.on_changed = Some(callback(f));
        self
    }

    pub fn on_ended(mut self, f: impl FnMut(MagnifyValue) + 'static) -> Self {
        self.on_ended = Some(callback(f));
        self
    }
}

/// A turn of two fingers: `on_changed` while they move, `on_ended` when they lift.
#[derive(Clone, Default)]
pub struct RotateGesture {
    on_changed: Option<Callback<RotateValue>>,
    on_ended: Option<Callback<RotateValue>>,
}

impl RotateGesture {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_changed(mut self, f: impl FnMut(RotateValue) + 'static) -> Self {
        self.on_changed = Some(callback(f));
        self
    }

    pub fn on_ended(mut self, f: impl FnMut(RotateValue) + 'static) -> Self {
        self.on_ended = Some(callback(f));
        self
    }
}

/// A press held without moving: `on_ended` after `minimum_duration`, while the button is still down.
#[derive(Clone)]
pub struct LongPressGesture {
    minimum_duration: f64,
    maximum_distance: f32,
    on_changed: Option<Callback<bool>>,
    on_ended: Option<Callback<LongPressValue>>,
}

impl Default for LongPressGesture {
    fn default() -> Self {
        Self::new()
    }
}

impl LongPressGesture {
    /// Half a second, moving 10 points at most (SwiftUI's defaults).
    pub fn new() -> Self {
        Self {
            minimum_duration: 0.5,
            maximum_distance: 10.0,
            on_changed: None,
            on_ended: None,
        }
    }

    /// How long the press lasts before it is recognized, in seconds.
    pub fn minimum_duration(mut self, seconds: f64) -> Self {
        self.minimum_duration = seconds.max(0.0);
        self
    }

    /// How far the pointer may move meanwhile, in points.
    pub fn maximum_distance(mut self, d: f32) -> Self {
        self.maximum_distance = d.max(0.0);
        self
    }

    /// `f(true)` at the press, `f(false)` when it ends: recognized, released too early, moved too far or
    /// taken by another gesture. To show that the view is being held.
    pub fn on_changed(mut self, f: impl FnMut(bool) + 'static) -> Self {
        self.on_changed = Some(callback(f));
        self
    }

    /// The press lasted long enough.
    pub fn on_ended(mut self, f: impl FnMut(LongPressValue) + 'static) -> Self {
        self.on_ended = Some(callback(f));
        self
    }
}

/// A gesture for [`Element::gesture`].
#[derive(Clone)]
pub enum Gesture {
    Drag(DragGesture),
    SpatialTap(SpatialTapGesture),
    Magnify(MagnifyGesture),
    Rotate(RotateGesture),
    LongPress(LongPressGesture),
}

impl std::fmt::Debug for Gesture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Gesture::Drag(_) => "DragGesture",
            Gesture::SpatialTap(_) => "SpatialTapGesture",
            Gesture::Magnify(_) => "MagnifyGesture",
            Gesture::Rotate(_) => "RotateGesture",
            Gesture::LongPress(_) => "LongPressGesture",
        })
    }
}

impl From<DragGesture> for Gesture {
    fn from(g: DragGesture) -> Self {
        Gesture::Drag(g)
    }
}

impl From<SpatialTapGesture> for Gesture {
    fn from(g: SpatialTapGesture) -> Self {
        Gesture::SpatialTap(g)
    }
}

impl From<MagnifyGesture> for Gesture {
    fn from(g: MagnifyGesture) -> Self {
        Gesture::Magnify(g)
    }
}

impl From<RotateGesture> for Gesture {
    fn from(g: RotateGesture) -> Self {
        Gesture::Rotate(g)
    }
}

impl From<LongPressGesture> for Gesture {
    fn from(g: LongPressGesture) -> Self {
        Gesture::LongPress(g)
    }
}

/// How a gesture shares the pointer with the others under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GesturePriority {
    /// The innermost gesture that recognizes first wins.
    #[default]
    Normal,
    /// Asked before the gestures of the views inside.
    High,
    /// Never cancelled by another one, nor cancels them.
    Simultaneous,
}

// --- The primitive ---------------------------------------------------------------------------------

/// The primitive of `.gesture(…)`.
#[derive(Clone)]
pub struct GesturePrim {
    pub gesture: Gesture,
    pub priority: GesturePriority,
}

impl std::fmt::Debug for GesturePrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GesturePrim")
    }
}

/// The longest time between the clicks of a double click, in seconds.
const MULTI_CLICK: f64 = 0.5;
/// How far a click may move and stay a click, in points.
const CLICK_SLOP: f32 = 6.0;

#[derive(Default)]
pub struct GestureState {
    /// The press being followed: its location (local) and time.
    down: Option<(Point, f64)>,
    /// The drag started (past its minimum distance).
    dragging: bool,
    /// Recent locations and times, for the velocity.
    samples: Vec<(Point, f64)>,
    /// Clicks in a row: count, last location, last time.
    clicks: (u32, Point, f64),
    /// The pinch: its magnification so far and its start.
    magnify: Option<(f32, Point)>,
    /// The turn: its degrees so far and its start.
    rotate: Option<(f32, Point)>,
    /// A long press told it began, and not yet that it ended.
    holding: bool,
}

fn local(cx: &EventCx<'_>, p: Point) -> Point {
    Point::new(p.x - cx.rect().x(), p.y - cx.rect().y())
}

fn distance(a: Point, b: Point) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

fn drag_value(
    st: &GestureState,
    location: Point,
    now: f64,
    modifiers: Modifiers,
    button: crate::PointerButton,
) -> DragValue {
    let (start, t0) = st.down.unwrap_or((location, now));
    // Velocity over the last 0.1 s.
    let velocity = st
        .samples
        .iter()
        .find(|(_, t)| now - t <= 0.1)
        .filter(|(_, t)| now - t > 1e-4)
        .map(|(p, t)| {
            let dt = (now - t) as f32;
            Vector::new((location.x - p.x) / dt, (location.y - p.y) / dt)
        })
        .unwrap_or(Vector::new(0.0, 0.0));
    // As a `ScrollView`'s momentum: the view slows down and stops after about 0.25 s of its velocity.
    let ahead = Vector::new(velocity.x * 0.25, velocity.y * 0.25);
    let translation = Vector::new(location.x - start.x, location.y - start.y);
    DragValue {
        location,
        start_location: start,
        translation,
        velocity,
        predicted_end_location: Point::new(location.x + ahead.x, location.y + ahead.y),
        predicted_end_translation: Vector::new(translation.x + ahead.x, translation.y + ahead.y),
        modifiers,
        time: now - t0,
        button,
    }
}

impl GesturePrim {
    /// A pinch on this view (from [`Surface`](crate::Surface)); `delta` is the change of scale (0.1: 10 %
    /// bigger).
    pub(crate) fn magnify(
        &self,
        st: &mut GestureState,
        location: Point,
        delta: f32,
        phase: ScrollPhase,
    ) -> Option<Action> {
        let Gesture::Magnify(g) = &self.gesture else {
            return None;
        };
        let (m, start) = st.magnify.get_or_insert((1.0, location));
        if phase != ScrollPhase::Began {
            *m = (*m * (1.0 + delta)).max(0.01);
        }
        let value = MagnifyValue {
            magnification: *m,
            start_location: *start,
        };
        match phase {
            ScrollPhase::Ended => {
                st.magnify = None;
                call(&g.on_ended, value)
            }
            // A wheel notch is a whole pinch.
            ScrollPhase::Wheel => {
                st.magnify = None;
                both(call(&g.on_changed, value), call(&g.on_ended, value))
            }
            _ => call(&g.on_changed, value),
        }
    }

    /// A turn on this view; `delta` in degrees, clockwise.
    pub(crate) fn rotate(
        &self,
        st: &mut GestureState,
        location: Point,
        delta: f32,
        phase: ScrollPhase,
    ) -> Option<Action> {
        let Gesture::Rotate(g) = &self.gesture else {
            return None;
        };
        let (r, start) = st.rotate.get_or_insert((0.0, location));
        if phase != ScrollPhase::Began {
            *r += delta;
        }
        let value = RotateValue {
            rotation: *r,
            start_location: *start,
        };
        match phase {
            ScrollPhase::Ended => {
                st.rotate = None;
                call(&g.on_ended, value)
            }
            ScrollPhase::Wheel => {
                st.rotate = None;
                both(call(&g.on_changed, value), call(&g.on_ended, value))
            }
            _ => call(&g.on_changed, value),
        }
    }

    pub(crate) fn is_magnify(&self) -> bool {
        matches!(self.gesture, Gesture::Magnify(_))
    }

    pub(crate) fn is_rotate(&self) -> bool {
        matches!(self.gesture, Gesture::Rotate(_))
    }

    /// Another gesture won: forget the press.
    pub(crate) fn cancel(&self, st: &mut GestureState) {
        st.down = None;
        st.dragging = false;
        st.samples.clear();
    }
}

impl Primitive for GesturePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "gesture"
    }

    fn gesture_priority(&self) -> Option<GesturePriority> {
        (!self.is_magnify() && !self.is_rotate()).then_some(self.priority)
    }

    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        self.cancel(cx.state::<GestureState>());
    }

    fn takes_button(&self, button: crate::PointerButton) -> bool {
        match &self.gesture {
            Gesture::SpatialTap(g) => g.buttons.contains(&button),
            Gesture::Drag(g) => g.buttons.contains(&button),
            _ => button == crate::PointerButton::Primary,
        }
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<GestureState>::default()
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let now = cx.now();
        let modifiers = cx.modifiers();
        let button = cx.button();
        if !self.takes_button(button) {
            // A press of a button this gesture does not take (a left click on a right-click tap).
            return EventResult::default();
        }
        let (position, down, up) = match event {
            PointerEvent::Down { position } => (position, true, false),
            PointerEvent::Move { position, .. } => (position, false, false),
            PointerEvent::Up { position, .. } => (position, false, true),
            PointerEvent::Leave => return EventResult::default(),
        };
        let p = local(cx, position);
        let st = cx.state::<GestureState>();
        let mut r = EventResult {
            handled: true,
            ..Default::default()
        };
        match &self.gesture {
            Gesture::Magnify(_) | Gesture::Rotate(_) => r.handled = false,
            Gesture::LongPress(g) => {
                if down {
                    st.down = Some((p, now));
                    st.holding = true;
                    r.animate = true;
                    r.action = call(&g.on_changed, true);
                } else if up || st.down.is_some_and(|(s, _)| distance(s, p) > g.maximum_distance) {
                    // The next tick tells that it ended.
                    st.down = None;
                }
            }
            Gesture::Drag(g) => {
                if down {
                    st.down = Some((p, now));
                    st.dragging = false;
                    st.samples.clear();
                }
                if st.down.is_none() {
                    return EventResult::default();
                }
                st.samples.push((p, now));
                st.samples.retain(|(_, t)| now - t <= 0.15);
                let start = st.down.map(|(s, _)| s).unwrap_or(p);
                if !st.dragging
                    && distance(start, p) >= g.minimum_distance
                    && (!down || g.minimum_distance == 0.0)
                {
                    st.dragging = true;
                    r.claim = true;
                }
                if st.dragging {
                    let v = drag_value(st, p, now, modifiers, button);
                    r.action = if up {
                        both(call(&g.on_changed, v), call(&g.on_ended, v))
                    } else {
                        call(&g.on_changed, v)
                    };
                }
                if up {
                    self.cancel(st);
                }
            }
            Gesture::SpatialTap(g) => {
                if down {
                    st.down = Some((p, now));
                }
                let Some((start, _)) = st.down else {
                    return EventResult::default();
                };
                if !up && distance(start, p) > CLICK_SLOP {
                    // Moved: no longer a click.
                    st.down = None;
                    st.clicks.0 = 0;
                }
                if up && st.down.is_some() {
                    st.down = None;
                    let (n, last, t) = st.clicks;
                    let n = if n > 0 && now - t <= MULTI_CLICK && distance(last, p) <= CLICK_SLOP {
                        n + 1
                    } else {
                        1
                    };
                    st.clicks = (n, p, now);
                    if n == g.count {
                        st.clicks.0 = 0;
                        r.claim = true;
                        r.action = call(
                            &g.on_ended,
                            SpatialTapValue {
                                location: p,
                                count: n,
                                modifiers,
                                button,
                            },
                        );
                    }
                }
            }
        }
        r
    }

    /// A long press waits for its duration, and tells its end whatever ended it.
    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let Gesture::LongPress(g) = &self.gesture else {
            return TickResult::default();
        };
        let (now, modifiers) = (cx.now(), cx.modifiers());
        let st = cx.state::<GestureState>();
        if !st.holding {
            return TickResult::default();
        }
        let recognized = st.down.filter(|(_, t)| now - t >= g.minimum_duration);
        if st.down.is_some() && recognized.is_none() {
            return TickResult {
                active: true,
                ..Default::default()
            };
        }
        st.down = None;
        st.holding = false;
        let ended =
            recognized.and_then(|(location, _)| call(&g.on_ended, LongPressValue { location, modifiers }));
        TickResult {
            action: both(call(&g.on_changed, false), ended),
            claim: recognized.is_some(),
            ..Default::default()
        }
    }
}

// --- Hover, wheel, geometry, hit area --------------------------------------------------------------

/// The primitive of `.on_hover` and `.on_continuous_hover`.
#[derive(Clone)]
pub struct HoverPrim {
    pub(crate) on_hover: Option<Callback<bool>>,
    pub(crate) on_continuous: Option<Callback<HoverPhase>>,
}

impl std::fmt::Debug for HoverPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HoverPrim")
    }
}

impl HoverPrim {
    /// The pointer entered (`Some`, the first time), moved, or left (`None`) the view's `rect`.
    pub(crate) fn hover(&self, rect: Rect, at: Option<Point>, entered: bool) -> Option<Action> {
        let phase = match at {
            Some(p) => HoverPhase::Active(Point::new(p.x - rect.x(), p.y - rect.y())),
            None => HoverPhase::Ended,
        };
        let edge = (entered || at.is_none())
            .then(|| call(&self.on_hover, at.is_some()))
            .flatten();
        both(edge, call(&self.on_continuous, phase))
    }
}

impl Primitive for HoverPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onHover"
    }
}

/// The primitive of `.on_scroll_wheel`.
#[derive(Clone)]
pub struct ScrollWheelPrim {
    pub(crate) action: Callback<ScrollWheelValue>,
}

impl std::fmt::Debug for ScrollWheelPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScrollWheelPrim")
    }
}

impl ScrollWheelPrim {
    pub(crate) fn wheel(
        &self,
        rect: Rect,
        at: Point,
        delta: Vector,
        phase: ScrollPhase,
        m: Modifiers,
    ) -> Action {
        call(
            &Some(self.action.clone()),
            ScrollWheelValue {
                location: Point::new(at.x - rect.x(), at.y - rect.y()),
                delta,
                phase,
                modifiers: m,
            },
        )
        .expect("a callback")
    }
}

impl Primitive for ScrollWheelPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onScrollWheel"
    }
}

/// The primitive of `.on_geometry_change`.
#[derive(Clone)]
pub struct GeometryChangePrim {
    pub(crate) action: Callback<Rect>,
}

impl std::fmt::Debug for GeometryChangePrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GeometryChangePrim")
    }
}

impl GeometryChangePrim {
    pub(crate) fn changed(&self, rect: Rect) -> Action {
        call(&Some(self.action.clone()), rect).expect("a callback")
    }
}

impl Primitive for GeometryChangePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onGeometryChange"
    }
}

/// The primitive of `.content_shape(shape)`: the whole shape takes the pointer for the view, gaps
/// included.
#[derive(Clone, Debug)]
pub struct ContentShapePrim {
    pub shape: Shape,
}

impl Primitive for ContentShapePrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "contentShape"
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(self.shape)
    }
}

/// The primitive of `.allows_hit_testing()`: without `allows`, nothing inside takes the pointer. Always
/// there, so that the views inside keep their state when `allows` changes.
#[derive(Clone, Debug)]
pub struct HitTestingPrim {
    pub allows: bool,
}

impl Primitive for HitTestingPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "allowsHitTesting"
    }

    fn hit_children(&self) -> bool {
        self.allows
    }
}

impl Element {
    /// Adds `gesture` to the view; the gestures of the views inside come first.
    pub fn gesture(self, gesture: impl Into<Gesture>) -> Element {
        self.wrap(GesturePrim {
            gesture: gesture.into(),
            priority: GesturePriority::Normal,
        })
    }

    /// Adds `gesture`, asked before the gestures of the views inside.
    pub fn high_priority_gesture(self, gesture: impl Into<Gesture>) -> Element {
        self.wrap(GesturePrim {
            gesture: gesture.into(),
            priority: GesturePriority::High,
        })
    }

    /// Adds `gesture`, recognized along with the others (neither cancels the other).
    pub fn simultaneous_gesture(self, gesture: impl Into<Gesture>) -> Element {
        self.wrap(GesturePrim {
            gesture: gesture.into(),
            priority: GesturePriority::Simultaneous,
        })
    }

    /// `f` when the view is pressed for half a second without moving, as `.onLongPressGesture` of SwiftUI. An
    /// `.on_tap` on the same view does not run then. [`LongPressGesture`] changes the duration.
    pub fn on_long_press(self, mut f: impl FnMut() + 'static) -> Element {
        self.gesture(LongPressGesture::new().on_ended(move |_| f()))
    }

    /// `f(true)` when the pointer enters the view, `f(false)` when it leaves.
    pub fn on_hover(self, f: impl FnMut(bool) + 'static) -> Element {
        self.wrap(HoverPrim {
            on_hover: Some(callback(f)),
            on_continuous: None,
        })
    }

    /// `f(HoverPhase::Active(location))` each time the pointer moves over the view, then
    /// `f(HoverPhase::Ended)`.
    pub fn on_continuous_hover(self, f: impl FnMut(HoverPhase) + 'static) -> Element {
        self.wrap(HoverPrim {
            on_hover: None,
            on_continuous: Some(callback(f)),
        })
    }

    /// `f` for each turn of the wheel or move on the trackpad over the view, which takes it (a
    /// `ScrollView` around does not scroll). To zoom or pan a view without a `ScrollView`.
    pub fn on_scroll_wheel(self, f: impl FnMut(ScrollWheelValue) + 'static) -> Element {
        self.wrap(ScrollWheelPrim { action: callback(f) })
    }

    /// `f(rect)` with the view's rectangle in the window when it appears and each time it changes.
    pub fn on_geometry_change(self, f: impl FnMut(Rect) + 'static) -> Element {
        self.wrap(GeometryChangePrim { action: callback(f) })
    }

    /// The pointer is taken over all of `shape` (in the view's rectangle), its gaps included.
    pub fn content_shape(self, shape: Shape) -> Element {
        self.wrap(ContentShapePrim { shape })
    }

    /// `false`: the view and what it holds let the pointer through to the views behind.
    pub fn allows_hit_testing(self, allows: bool) -> Element {
        self.wrap(HitTestingPrim { allows })
    }
}
