//! Gestures in C: drag, taps, pinch, hover, the wheel on a view, geometry changes and the area that takes
//! the pointer. Each function takes `element` (consumed) and gives it back with the gesture.
//!
//! Callbacks get the context, the value and `user`; `user` must stay valid while the view exists.
//! Locations are in points, from the view's top left corner.

use std::ffi::c_void;

use veka_foundation::ScrollPhase;
use veka_ui::Element;
use veka_ui::Shape;
use veka_ui::views::{
    DragGesture, DragValue, Gesture, LongPressGesture, MagnifyGesture, RotateGesture, SpatialTapGesture,
};

use crate::{VekaContext, VekaElement, boxed, context, guard, take};

/// How a gesture shares the pointer with the others under it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGesturePriority {
    /// The innermost gesture that recognizes first wins (`.gesture`).
    Normal,
    /// Asked before the gestures of the views inside (`.highPriorityGesture`).
    High,
    /// Recognized along with the others (`.simultaneousGesture`).
    Simultaneous,
}

/// A drag, given to `veka_drag_gesture`'s callbacks.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaDragValue {
    pub x: f32,
    pub y: f32,
    pub start_x: f32,
    pub start_y: f32,
    pub translation_x: f32,
    pub translation_y: f32,
    /// Points per second.
    pub velocity_x: f32,
    pub velocity_y: f32,
    /// Where the drag would stop if the view kept its velocity and slowed down.
    pub predicted_end_x: f32,
    pub predicted_end_y: f32,
    /// Seconds since the press.
    pub time: f64,
    /// The `VEKA_MODIFIER_*` keys held.
    pub modifiers: u32,
    /// The mouse button that started the drag: `VEKA_BUTTON_PRIMARY`, `_SECONDARY` or `_MIDDLE`.
    pub button: u32,
}

/// The `VEKA_BUTTON_*` bit of a mouse button.
fn button_bit(b: veka_ui::PointerButton) -> u32 {
    use veka_ui::PointerButton as B;
    match b {
        B::Primary => VEKA_BUTTON_PRIMARY,
        B::Secondary => VEKA_BUTTON_SECONDARY,
        B::Middle => VEKA_BUTTON_MIDDLE,
    }
}

/// The mouse buttons of a mask of `VEKA_BUTTON_*` bits.
fn buttons_of(mask: u32) -> impl Iterator<Item = veka_ui::PointerButton> {
    use veka_ui::PointerButton as B;
    [
        (VEKA_BUTTON_PRIMARY, B::Primary),
        (VEKA_BUTTON_SECONDARY, B::Secondary),
        (VEKA_BUTTON_MIDDLE, B::Middle),
    ]
    .into_iter()
    .filter(move |(bit, _)| mask & bit != 0)
    .map(|(_, b)| b)
}

impl From<DragValue> for VekaDragValue {
    fn from(v: DragValue) -> Self {
        Self {
            x: v.location.x,
            y: v.location.y,
            start_x: v.start_location.x,
            start_y: v.start_location.y,
            translation_x: v.translation.x,
            translation_y: v.translation.y,
            velocity_x: v.velocity.x,
            velocity_y: v.velocity.y,
            predicted_end_x: v.predicted_end_location.x,
            predicted_end_y: v.predicted_end_location.y,
            time: v.time,
            modifiers: u32::from(v.modifiers.bits()),
            button: button_bit(v.button),
        }
    }
}

/// A drag moved or ended.
pub type VekaDragFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, value: *const VekaDragValue, user: *mut c_void)>;

/// A click (or double click…) at (`x`, `y`).
pub type VekaTapFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, count: u32, user: *mut c_void)>;

/// A pinch: the scale since it started (1 at the start), and where it started.
pub type VekaMagnifyFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, magnification: f32, x: f32, y: f32, user: *mut c_void)>;

/// The pointer entered (`inside` true) or left the view.
pub type VekaHoverFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, inside: bool, user: *mut c_void)>;

/// The pointer moved over the view (`active` true, at `x`, `y`) or left it (`active` false).
pub type VekaContinuousHoverFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, active: bool, x: f32, y: f32, user: *mut c_void)>;

/// The wheel over the view: `dx`, `dy` in points (positive `dy`: towards the bottom of the content);
/// `phase`: 0 wheel notch, 1 gesture began, 2 changed, 3 ended.
pub type VekaScrollWheelFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        phase: u32,
        user: *mut c_void,
    ),
>;

/// The view's rectangle in the window, when it appears and each time it changes.
pub type VekaGeometryFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, width: f32, height: f32, user: *mut c_void),
>;

/// The shape of a view's hit area.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaHitShape {
    Rectangle,
    Capsule,
    Circle,
    Ellipse,
}

pub(crate) unsafe fn with(element: *mut VekaElement, f: impl FnOnce(Element) -> Element) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(boxed(f(e)))
    })
}

fn attach(e: Element, g: Gesture, priority: VekaGesturePriority) -> Element {
    match priority {
        VekaGesturePriority::Normal => e.gesture(g),
        VekaGesturePriority::High => e.high_priority_gesture(g),
        VekaGesturePriority::Simultaneous => e.simultaneous_gesture(g),
    }
}

/// A drag on `element`: `changed` while it moves (once past `minimum_distance` points; 0 from the press),
/// `ended` at the release. Either may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_drag_gesture(
    element: *mut VekaElement,
    minimum_distance: f32,
    changed: VekaDragFn,
    ended: VekaDragFn,
    priority: VekaGesturePriority,
    user: *mut c_void,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        veka_drag_gesture_buttons(
            element,
            minimum_distance,
            VEKA_BUTTON_PRIMARY,
            changed,
            ended,
            priority,
            user,
        )
    }
}

/// As `veka_drag_gesture`, with the mouse buttons of `buttons` (`VEKA_BUTTON_*` bits):
/// `VEKA_BUTTON_SECONDARY | VEKA_BUTTON_MIDDLE` for a camera panned with the right or the middle button. The
/// value tells the button that started the drag (`button`). A right click that does not move still opens
/// the context menu of `veka_context_menu_on_release`; a right drag does not.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_drag_gesture_buttons(
    element: *mut VekaElement,
    minimum_distance: f32,
    buttons: u32,
    changed: VekaDragFn,
    ended: VekaDragFn,
    priority: VekaGesturePriority,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let mut g = DragGesture::new()
        .minimum_distance(minimum_distance)
        .buttons(buttons_of(buttons));
    if let Some(f) = changed {
        g = g.on_changed(move |v| {
            let v = VekaDragValue::from(v);
            // SAFETY: function and `user` given by the C (contract of the API).
            unsafe { f(context(), &v, user as *mut c_void) }
        });
    }
    if let Some(f) = ended {
        g = g.on_ended(move |v| {
            let v = VekaDragValue::from(v);
            // SAFETY: as above.
            unsafe { f(context(), &v, user as *mut c_void) }
        });
    }
    // SAFETY: contract of the API.
    unsafe { with(element, |e| attach(e, g.into(), priority)) }
}

/// `count` clicks in a row on `element` (2: a double click): `tapped(cx, x, y, count, user)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_spatial_tap_gesture(
    element: *mut VekaElement,
    count: u32,
    tapped: VekaTapFn,
    priority: VekaGesturePriority,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let mut g = SpatialTapGesture::new().count(count);
    if let Some(f) = tapped {
        // SAFETY: function and `user` given by the C (contract of the API).
        g = g.on_ended(move |v| unsafe {
            f(
                context(),
                v.location.x,
                v.location.y,
                v.count,
                user as *mut c_void,
            )
        });
    }
    // SAFETY: contract of the API.
    unsafe { with(element, |e| attach(e, g.into(), priority)) }
}

/// A click with the mouse button that made it: `VEKA_BUTTON_PRIMARY`, `_SECONDARY` or `_MIDDLE`.
pub type VekaTapButtonFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, count: u32, button: u32, user: *mut c_void),
>;

/// The left mouse button, for `veka_spatial_tap_gesture_buttons`.
pub const VEKA_BUTTON_PRIMARY: u32 = 1;
/// The right mouse button.
pub const VEKA_BUTTON_SECONDARY: u32 = 2;
/// The middle mouse button.
pub const VEKA_BUTTON_MIDDLE: u32 = 4;

/// As `veka_spatial_tap_gesture`, for the mouse buttons of `buttons` (`VEKA_BUTTON_*` bits):
/// `VEKA_BUTTON_SECONDARY` for an action on a right click, without the context menu.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_spatial_tap_gesture_buttons(
    element: *mut VekaElement,
    count: u32,
    buttons: u32,
    tapped: VekaTapButtonFn,
    priority: VekaGesturePriority,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let mut g = SpatialTapGesture::new().count(count).buttons(buttons_of(buttons));
    if let Some(f) = tapped {
        g = g.on_ended(move |v| {
            let button = button_bit(v.button);
            // SAFETY: function and `user` given by the C (contract of the API).
            unsafe {
                f(
                    context(),
                    v.location.x,
                    v.location.y,
                    v.count,
                    button,
                    user as *mut c_void,
                )
            }
        });
    }
    // SAFETY: contract of the API.
    unsafe { with(element, |e| attach(e, g.into(), priority)) }
}

/// A pinch on `element` (trackpad; ⌃ + wheel on Windows): `changed` while the fingers move, `ended`
/// when they lift. Either may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_magnify_gesture(
    element: *mut VekaElement,
    changed: VekaMagnifyFn,
    ended: VekaMagnifyFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let mut g = MagnifyGesture::new();
    if let Some(f) = changed {
        // SAFETY: function and `user` given by the C (contract of the API).
        g = g.on_changed(move |v| unsafe {
            f(
                context(),
                v.magnification,
                v.start_location.x,
                v.start_location.y,
                user as *mut c_void,
            )
        });
    }
    if let Some(f) = ended {
        // SAFETY: as above.
        g = g.on_ended(move |v| unsafe {
            f(
                context(),
                v.magnification,
                v.start_location.x,
                v.start_location.y,
                user as *mut c_void,
            )
        });
    }
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.gesture(g)) }
}

/// A turn of two fingers: the degrees since it started, clockwise, and where it started.
pub type VekaRotateFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, degrees: f32, x: f32, y: f32, user: *mut c_void)>;

/// Two fingers turning on `element` (trackpad): `changed` while they move, `ended` when they lift. Either
/// may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_rotate_gesture(
    element: *mut VekaElement,
    changed: VekaRotateFn,
    ended: VekaRotateFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let calls = |f: VekaRotateFn| {
        f.map(|f| {
            move |v: veka_ui::views::RotateValue| {
                let at = v.start_location;
                // SAFETY: function and `user` given by the C (contract of the API).
                unsafe { f(context(), v.rotation, at.x, at.y, user as *mut c_void) }
            }
        })
    };
    let mut g = RotateGesture::new();
    if let Some(f) = calls(changed) {
        g = g.on_changed(f);
    }
    if let Some(f) = calls(ended) {
        g = g.on_ended(f);
    }
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.gesture(g)) }
}

/// A press held at (`x`, `y`).
pub type VekaLongPressFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, user: *mut c_void)>;

/// `pressed(cx, x, y, user)` when `element` is held for `minimum_duration` seconds (0.5 is usual) without moving
/// more than `maximum_distance` points (10 is usual). `holding(cx, true, user)` at the press and
/// `holding(cx, false, user)` when it ends, to show it. Either may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_long_press_gesture(
    element: *mut VekaElement,
    minimum_duration: f64,
    maximum_distance: f32,
    pressed: VekaLongPressFn,
    holding: VekaHoverFn,
    priority: VekaGesturePriority,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let mut g = LongPressGesture::new()
        .minimum_duration(minimum_duration)
        .maximum_distance(maximum_distance);
    if let Some(f) = pressed {
        g = g.on_ended(move |v| {
            // SAFETY: function and `user` given by the C (contract of the API).
            unsafe { f(context(), v.location.x, v.location.y, user as *mut c_void) }
        });
    }
    if let Some(f) = holding {
        // SAFETY: as above.
        g = g.on_changed(move |held| unsafe { f(context(), held, user as *mut c_void) });
    }
    // SAFETY: contract of the API.
    unsafe { with(element, |e| attach(e, g.into(), priority)) }
}

/// `hover(cx, true, user)` when the pointer enters `element`, `hover(cx, false, user)` when it leaves.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_hover(
    element: *mut VekaElement,
    hover: VekaHoverFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    // SAFETY: contract of the API.
    unsafe {
        with(element, |e| match hover {
            // SAFETY: function and `user` given by the C.
            Some(f) => e.on_hover(move |inside| f(context(), inside, user as *mut c_void)),
            None => e,
        })
    }
}

/// `hover(cx, true, x, y, user)` each time the pointer moves over `element`, then `hover(cx, false, 0, 0,
/// user)` when it leaves.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_continuous_hover(
    element: *mut VekaElement,
    hover: VekaContinuousHoverFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    // SAFETY: contract of the API.
    unsafe {
        with(element, |e| match hover {
            Some(f) => e.on_continuous_hover(move |p| {
                let at = p.location().unwrap_or_default();
                // SAFETY: function and `user` given by the C.
                f(context(), p.location().is_some(), at.x, at.y, user as *mut c_void)
            }),
            None => e,
        })
    }
}

/// `wheel(…)` for each turn of the wheel or move on the trackpad over `element`, which takes it (a scroll
/// view around does not scroll).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_scroll_wheel(
    element: *mut VekaElement,
    wheel: VekaScrollWheelFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    // SAFETY: contract of the API.
    unsafe {
        with(element, |e| match wheel {
            Some(f) => e.on_scroll_wheel(move |w| {
                let phase = match w.phase {
                    ScrollPhase::Wheel => 0,
                    ScrollPhase::Began => 1,
                    ScrollPhase::Changed => 2,
                    ScrollPhase::Ended => 3,
                };
                // SAFETY: function and `user` given by the C.
                f(
                    context(),
                    w.location.x,
                    w.location.y,
                    w.delta.x,
                    w.delta.y,
                    phase,
                    user as *mut c_void,
                )
            }),
            None => e,
        })
    }
}

/// `changed(…)` with `element`'s rectangle in the window when it appears and each time it changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_geometry_change(
    element: *mut VekaElement,
    changed: VekaGeometryFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    // SAFETY: contract of the API.
    unsafe {
        with(element, |e| match changed {
            // SAFETY: function and `user` given by the C.
            Some(f) => e.on_geometry_change(move |r| {
                f(
                    context(),
                    r.x(),
                    r.y(),
                    r.width(),
                    r.height(),
                    user as *mut c_void,
                )
            }),
            None => e,
        })
    }
}

/// The pointer is taken over all of `shape` (in `element`'s rectangle), its gaps included.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_shape(
    element: *mut VekaElement,
    shape: VekaHitShape,
) -> *mut VekaElement {
    let shape = match shape {
        VekaHitShape::Rectangle => Shape::Rectangle,
        VekaHitShape::Capsule => Shape::Capsule,
        VekaHitShape::Circle => Shape::Circle,
        VekaHitShape::Ellipse => Shape::Ellipse,
    };
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.content_shape(shape)) }
}

/// `false`: `element` and what it holds let the pointer through to the views behind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_allows_hit_testing(
    element: *mut VekaElement,
    allows: bool,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.allows_hit_testing(allows)) }
}
