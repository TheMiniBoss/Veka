//! Advanced scrolling in C: where a scroll view stops, the id at its start, its margins, and the effects
//! that follow the scroll or a view's frame. Each modifier takes `element` (consumed) and gives it back with
//! the modifier. Callbacks get `user`, which must stay valid while the view exists.

use std::ffi::c_void;

use veka_ui::views::{Bind, ScrollAxes, ScrollTargetBehavior, VisualEffect};
use veka_ui::{Axis, Insets, Key, UnitPoint};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, take};

/// Where a scroll view stops after a gesture, the wheel or Page Down.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaScrollTargetBehavior {
    /// A page (the size of the view) at a time.
    Paging = 0,
    /// On the edge of a view of `veka_scroll_target_layout`.
    ViewAligned = 1,
}

/// How a view is drawn by `veka_scroll_transition` and `veka_visual_effect`. The callback gets it at
/// its identity (opacity and scale 1, no rotation or offset, anchor at the center) and changes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaVisualEffect {
    pub opacity: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    /// Degrees, clockwise.
    pub rotation: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    /// The point the scale and the rotation turn around, 0 to 1 in the view (0.5, 0.5: its center).
    pub anchor_x: f32,
    pub anchor_y: f32,
}

impl From<VisualEffect> for VekaVisualEffect {
    fn from(e: VisualEffect) -> Self {
        Self {
            opacity: e.opacity,
            scale_x: e.scale.0,
            scale_y: e.scale.1,
            rotation: e.rotation,
            offset_x: e.offset.x,
            offset_y: e.offset.y,
            anchor_x: e.anchor.x,
            anchor_y: e.anchor.y,
        }
    }
}

impl From<VekaVisualEffect> for VisualEffect {
    fn from(e: VekaVisualEffect) -> Self {
        VisualEffect {
            opacity: e.opacity.clamp(0.0, 1.0),
            scale: (e.scale_x, e.scale_y),
            rotation: e.rotation,
            offset: veka_foundation::Vector::new(e.offset_x, e.offset_y),
            anchor: UnitPoint::new(e.anchor_x, e.anchor_y),
        }
    }
}

/// The frame of a view for `veka_visual_effect`: in the window, and in its nearest scroll view (the window
/// when there is none).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaViewFrame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
}

/// The effect for `phase` (-1: out of view at the top or leading edge, 0: entirely in view, 1: out at the
/// bottom or trailing edge). Change `effect`.
pub type VekaScrollTransitionFn =
    Option<unsafe extern "C" fn(phase: f32, effect: *mut VekaVisualEffect, user: *mut c_void)>;

/// The effect for a view at `frame`. Change `effect`.
pub type VekaVisualEffectFn = Option<
    unsafe extern "C" fn(frame: *const VekaViewFrame, effect: *mut VekaVisualEffect, user: *mut c_void),
>;

/// The view came into its scroll view (`visible` true) or went out.
pub type VekaVisibilityFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, visible: bool, user: *mut c_void)>;

/// Where the scroll views inside `element` stop: a page at a time, or on the edge of a view.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_target_behavior(
    element: *mut VekaElement,
    behavior: VekaScrollTargetBehavior,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.scroll_target_behavior(match behavior {
            VekaScrollTargetBehavior::Paging => ScrollTargetBehavior::Paging,
            VekaScrollTargetBehavior::ViewAligned => ScrollTargetBehavior::ViewAligned,
        })))
    })
}

/// The views of the container `element` (a stack) are where a view-aligned scroll view stops, and the
/// ids `veka_scroll_position` names (their `veka_id`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_target_layout(element: *mut VekaElement) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        Ok(boxed(unsafe { take(element) }?.scroll_target_layout()))
    })
}

/// The scroll views inside `element` draw their content past their edges.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_clip_disabled(element: *mut VekaElement) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        Ok(boxed(unsafe { take(element) }?.scroll_clip_disabled()))
    })
}

/// Space around the content of the scroll views inside `element`, inside their edges.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_margins(
    element: *mut VekaElement,
    top: f32,
    leading: f32,
    bottom: f32,
    trailing: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.content_margins(Insets {
            top,
            leading,
            bottom,
            trailing,
        })))
    })
}

/// A size taken from the nearest scroll view (the window otherwise): on the axes of `axes`
/// (`VEKA_SCROLL_HORIZONTAL`, `VEKA_SCROLL_VERTICAL` or both), `span` of `count` equal parts with `spacing`
/// between them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_container_relative_frame(
    element: *mut VekaElement,
    axes: u32,
    count: u32,
    span: u32,
    spacing: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let axes = ScrollAxes {
            horizontal: axes & crate::scroll::VEKA_SCROLL_HORIZONTAL != 0,
            vertical: axes & crate::scroll::VEKA_SCROLL_VERTICAL != 0,
        };
        Ok(boxed(e.container_relative_frame(axes, count, span, spacing)))
    })
}

/// Ties the view at the start of the scroll view `element` to `id` (an integer state): the `veka_id` of
/// the views of its `veka_scroll_target_layout`. Scrolling changes the state; changing it scrolls there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_position(
    element: *mut VekaElement,
    id: *mut VekaState,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let s = state::<i64>(id)?;
        let bind: Bind<Option<Key>> = Bind::new(
            move || Some(Key::Int(s.get())),
            move |k| {
                if let Some(Key::Int(v)) = k {
                    s.set(v);
                }
            },
        );
        Ok(boxed(e.scroll_position(bind)))
    })
}

/// `visible(cx, visible, user)` when at least `threshold` (0 to 1) of `element` comes into its scroll
/// view, then when it goes below.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_scroll_visibility_change(
    element: *mut VekaElement,
    threshold: f32,
    visible: VekaVisibilityFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let f = visible.ok_or("veka_on_scroll_visibility_change : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_scroll_visibility_change(threshold, move |v| {
            // SAFETY: function and `user` given by the C, valid while the view exists.
            unsafe { f(context(), v, user as *mut c_void) }
        })))
    })
}

/// Changes how `element` is drawn as it enters and leaves its scroll view: `transition(phase, effect,
/// user)` on each frame it moves. `axis`: 0 the one its scroll view scrolls on, `VEKA_SCROLL_HORIZONTAL` or
/// `VEKA_SCROLL_VERTICAL`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_transition(
    element: *mut VekaElement,
    axis: u32,
    transition: VekaScrollTransitionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let f = transition.ok_or("veka_scroll_transition : fonction NULL")?;
        let axis = match axis {
            crate::scroll::VEKA_SCROLL_HORIZONTAL => Some(Axis::Horizontal),
            crate::scroll::VEKA_SCROLL_VERTICAL => Some(Axis::Vertical),
            _ => None,
        };
        let user = user as usize;
        Ok(boxed(e.scroll_transition_axis(axis, move |effect, phase| {
            let mut c = VekaVisualEffect::from(effect);
            // SAFETY: function and `user` given by the C; `c` lives during the call.
            unsafe { f(phase.value, &mut c, user as *mut c_void) };
            c.into()
        })))
    })
}

/// An effect computed from the frame of `element`: `effect(frame, effect, user)` on each frame it moves.
/// The layout does not change.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_visual_effect(
    element: *mut VekaElement,
    effect: VekaVisualEffectFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let f = effect.ok_or("veka_visual_effect : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.visual_effect(move |effect, proxy| {
            use veka_ui::views::CoordinateSpace;
            let g = proxy.frame(CoordinateSpace::Global);
            let s = proxy.frame(CoordinateSpace::ScrollView);
            let frame = VekaViewFrame {
                x: g.x(),
                y: g.y(),
                width: g.width(),
                height: g.height(),
                scroll_x: s.x(),
                scroll_y: s.y(),
            };
            let mut c = VekaVisualEffect::from(effect);
            // SAFETY: function and `user` given by the C; `frame` and `c` live during the call.
            unsafe { f(&frame, &mut c, user as *mut c_void) };
            c.into()
        })))
    })
}
