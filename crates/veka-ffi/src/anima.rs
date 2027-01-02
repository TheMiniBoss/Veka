//! Anima in C: animation specs, `veka_with_animation`, animatable modifiers, transitions and timelines.

use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_ui::anima::{Animation, Curve, Edge, Keyframe, Repeat, Timeline, Track, Transition};
use veka_ui::schema::{Params, Value};
use veka_ui::{TimelineState, with_animation};

use crate::state::VekaState;
use crate::value::{VekaActionFn, action};
use crate::{VekaContext, VekaElement, build_boxed, context, guard, string, take};

// --- Specs -----------------------------------------------------------------------------------

/// The shape of an animation.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCurve {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CircEaseIn,
    CircEaseOut,
    CircEaseInOut,
    /// Cubic Bézier: `params` = x1, y1, x2, y2.
    Bezier,
    /// Spring: `params` = mass, stiffness, damping; the duration is ignored.
    Spring,
}

/// An animation, passed by value. Built with `veka_animation_linear`, `veka_animation_spring`… then
/// `veka_animation_delay`, `veka_animation_repeat`…
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaAnimation {
    pub curve: VekaCurve,
    pub params: [f32; 4],
    /// Seconds (ignored by a spring).
    pub duration: f32,
    pub delay: f32,
    pub speed: f32,
    /// Number of times in all; 0 or 1: once; -1: endless.
    pub repeat: i32,
    /// Every other iteration backwards.
    pub autoreverse: bool,
}

impl From<Animation> for VekaAnimation {
    fn from(a: Animation) -> Self {
        let (curve, params) = match a.curve {
            Curve::Linear => (VekaCurve::Linear, [0.0; 4]),
            Curve::EaseIn => (VekaCurve::EaseIn, [0.0; 4]),
            Curve::EaseOut => (VekaCurve::EaseOut, [0.0; 4]),
            Curve::EaseInOut => (VekaCurve::EaseInOut, [0.0; 4]),
            Curve::CircEaseIn => (VekaCurve::CircEaseIn, [0.0; 4]),
            Curve::CircEaseOut => (VekaCurve::CircEaseOut, [0.0; 4]),
            Curve::CircEaseInOut => (VekaCurve::CircEaseInOut, [0.0; 4]),
            Curve::Bezier(a, b, c, d) => (VekaCurve::Bezier, [a, b, c, d]),
            Curve::Spring {
                mass,
                stiffness,
                damping,
            } => (VekaCurve::Spring, [mass, stiffness, damping, 0.0]),
        };
        VekaAnimation {
            curve,
            params,
            duration: a.duration,
            delay: a.delay,
            speed: a.speed,
            repeat: match a.repeat {
                Repeat::Once => 1,
                Repeat::Count(n) => n.min(i32::MAX as u32) as i32,
                Repeat::Forever => -1,
            },
            autoreverse: a.autoreverse,
        }
    }
}

impl From<VekaAnimation> for Animation {
    fn from(a: VekaAnimation) -> Self {
        let p = a.params;
        let curve = match a.curve {
            VekaCurve::Linear => Curve::Linear,
            VekaCurve::EaseIn => Curve::EaseIn,
            VekaCurve::EaseOut => Curve::EaseOut,
            VekaCurve::EaseInOut => Curve::EaseInOut,
            VekaCurve::CircEaseIn => Curve::CircEaseIn,
            VekaCurve::CircEaseOut => Curve::CircEaseOut,
            VekaCurve::CircEaseInOut => Curve::CircEaseInOut,
            VekaCurve::Bezier => Curve::Bezier(p[0], p[1], p[2], p[3]),
            VekaCurve::Spring => Curve::Spring {
                mass: p[0].max(1e-3),
                stiffness: p[1].max(1e-3),
                damping: p[2].max(0.0),
            },
        };
        Animation {
            curve,
            duration: a.duration.max(0.0),
            delay: a.delay.max(0.0),
            speed: if a.speed > 0.0 { a.speed } else { 1.0 },
            repeat: match a.repeat {
                r if r < 0 => Repeat::Forever,
                0 | 1 => Repeat::Once,
                n => Repeat::Count(n as u32),
            },
            autoreverse: a.autoreverse,
        }
    }
}

impl From<VekaCurve> for Curve {
    /// For keyframes (Bézier and springs have no meaning there: linear).
    fn from(c: VekaCurve) -> Self {
        match c {
            VekaCurve::EaseIn => Curve::EaseIn,
            VekaCurve::EaseOut => Curve::EaseOut,
            VekaCurve::EaseInOut => Curve::EaseInOut,
            VekaCurve::CircEaseIn => Curve::CircEaseIn,
            VekaCurve::CircEaseOut => Curve::CircEaseOut,
            VekaCurve::CircEaseInOut => Curve::CircEaseInOut,
            _ => Curve::Linear,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_linear(duration: f32) -> VekaAnimation {
    Animation::linear(duration).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_ease_in(duration: f32) -> VekaAnimation {
    Animation::ease_in(duration).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_ease_out(duration: f32) -> VekaAnimation {
    Animation::ease_out(duration).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_ease_in_out(duration: f32) -> VekaAnimation {
    Animation::ease_in_out(duration).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_circ_ease_in(duration: f32) -> VekaAnimation {
    Animation::circ_ease_in(duration).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_circ_ease_out(duration: f32) -> VekaAnimation {
    Animation::circ_ease_out(duration).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_circ_ease_in_out(duration: f32) -> VekaAnimation {
    Animation::circ_ease_in_out(duration).into()
}

/// Cubic Bézier, as `cubic-bezier(x1, y1, x2, y2)` in CSS.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_timing_curve(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    duration: f32,
) -> VekaAnimation {
    Animation::timing_curve(x1, y1, x2, y2, duration).into()
}

/// Spring: `response` = period (s), `damping_fraction` = 1 without a bounce.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_spring(response: f32, damping_fraction: f32) -> VekaAnimation {
    Animation::spring(response, damping_fraction).into()
}

/// Spring with physical parameters.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_interpolating_spring(
    mass: f32,
    stiffness: f32,
    damping: f32,
) -> VekaAnimation {
    Animation::interpolating_spring(mass, stiffness, damping).into()
}

/// The spring without a bounce (the default animation).
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_smooth() -> VekaAnimation {
    Animation::smooth().into()
}

/// A spring with a slight bounce.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_snappy() -> VekaAnimation {
    Animation::snappy().into()
}

/// A spring with a visible bounce.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_bouncy() -> VekaAnimation {
    Animation::bouncy().into()
}

/// Starts after `seconds`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_delay(animation: VekaAnimation, seconds: f32) -> VekaAnimation {
    Animation::from(animation).delay(seconds).into()
}

/// Multiplies the speed.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_speed(animation: VekaAnimation, speed: f32) -> VekaAnimation {
    Animation::from(animation).speed(speed).into()
}

/// Plays `count` times in all.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_repeat(
    animation: VekaAnimation,
    count: u32,
    autoreverse: bool,
) -> VekaAnimation {
    Animation::from(animation).repeat(count, autoreverse).into()
}

/// Plays endlessly.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_repeat_forever(
    animation: VekaAnimation,
    autoreverse: bool,
) -> VekaAnimation {
    Animation::from(animation).repeat_forever(autoreverse).into()
}

/// Function called by `veka_with_animation`.
pub type VekaWithFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;

/// Calls `f`: what the states changed inside change animates with `animation` (layout, colors, opacity,
/// entrances and exits). As SwiftUI's `withAnimation`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_with_animation(
    _cx: *mut VekaContext,
    animation: VekaAnimation,
    f: VekaWithFn,
    user: *mut c_void,
) {
    guard((), || {
        let f = f.ok_or("veka_with_animation: NULL function")?;
        // SAFETY: function and `user` valid during the call (contract of the API).
        with_animation(animation.into(), || unsafe { f(context(), user) });
        Ok(())
    })
}

// --- Transitions -----------------------------------------------------------------------------

/// A transition in and out. Opaque, consumed when it is passed to a function.
pub struct VekaTransition {
    pub(crate) transition: Transition,
}

/// Un bord.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaEdge {
    Leading,
    Trailing,
    Top,
    Bottom,
}

impl From<VekaEdge> for Edge {
    fn from(e: VekaEdge) -> Self {
        match e {
            VekaEdge::Leading => Edge::Leading,
            VekaEdge::Trailing => Edge::Trailing,
            VekaEdge::Top => Edge::Top,
            VekaEdge::Bottom => Edge::Bottom,
        }
    }
}

fn transition(t: Transition) -> *mut VekaTransition {
    Box::into_raw(Box::new(VekaTransition { transition: t }))
}

pub(crate) unsafe fn take_transition(t: *mut VekaTransition) -> Result<Transition, String> {
    if t.is_null() {
        return Err("transition NULL".into());
    }
    // SAFETY: pointer obtained from `transition` and not consumed yet (contract of the API).
    Ok(unsafe { Box::from_raw(t) }.transition)
}

/// Aucun effet.
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_identity() -> *mut VekaTransition {
    transition(Transition::identity())
}

/// The fade (the default transition).
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_opacity() -> *mut VekaTransition {
    transition(Transition::opacity())
}

/// Grows from the scale `from` (0: from nothing).
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_scale(from: f32) -> *mut VekaTransition {
    transition(Transition::scale(from))
}

/// Comes in by the leading edge, goes out by the trailing one.
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_slide() -> *mut VekaTransition {
    transition(Transition::slide())
}

/// Comes in and goes out by `edge`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_move(edge: VekaEdge) -> *mut VekaTransition {
    transition(Transition::move_edge(edge.into()))
}

/// Comes in by `from`, goes out by the opposite edge, fading.
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_push(from: VekaEdge) -> *mut VekaTransition {
    transition(Transition::push(from.into()))
}

/// Moved by (x, y) points when it is absent.
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_offset(x: f32, y: f32) -> *mut VekaTransition {
    transition(Transition::offset(x, y))
}

/// Blurred when it is absent (rendered as a fade for now).
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_blur(radius: f32) -> *mut VekaTransition {
    transition(Transition::blur(radius))
}

/// Out of the control marked `veka_matched_transition_source(…, source_id)`, and back into it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_transition_zoom(source_id: *const c_char) -> *mut VekaTransition {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let id = unsafe { string(source_id, "transition_zoom") }?;
        Ok(transition(Transition::zoom(id)))
    })
}

/// Both at once (both are consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_transition_combined(
    a: *mut VekaTransition,
    b: *mut VekaTransition,
) -> *mut VekaTransition {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API; both are taken back before any error.
        let (a, b) = unsafe { (take_transition(a), take_transition(b)) };
        Ok(transition(a?.combined(b?)))
    })
}

/// One transition for the entrance, another one for the exit (both are consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_transition_asymmetric(
    insertion: *mut VekaTransition,
    removal: *mut VekaTransition,
) -> *mut VekaTransition {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API; both are taken back before any error.
        let (i, r) = unsafe { (take_transition(insertion), take_transition(removal)) };
        Ok(transition(Transition::asymmetric(i?, r?)))
    })
}

/// Frees a transition given to nobody.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_transition_free(t: *mut VekaTransition) {
    if !t.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { Box::from_raw(t) });
    }
}

// --- Modifiers -------------------------------------------------------------------------------

unsafe fn modify(element: *mut VekaElement, name: &str, params: Params) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        build_boxed(name, params, vec![child])
    })
}

fn num(v: f32) -> Value {
    Value::Float(v as f64)
}

/// Opacity (0 to 1), animatable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_opacity(element: *mut VekaElement, opacity: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "opacity", Params::new().with("amount", num(opacity))) }
}

/// Moves the drawing without changing the layout, animatable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_offset(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement {
    let params = Params::new().with("x", num(x)).with("y", num(y));
    // SAFETY: contract of the API.
    unsafe { modify(element, "offset", params) }
}

/// Scales the drawing around its center, animatable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scale_effect(element: *mut VekaElement, scale: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "scaleEffect", Params::new().with("scale", num(scale))) }
}

/// As `veka_scale_effect`, with one factor per axis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scale_effect_xy(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement {
    let params = Params::new().with("x", num(x)).with("y", num(y));
    // SAFETY: contract of the API.
    unsafe { modify(element, "scaleEffect", params) }
}

/// Turns the drawing around its center (degrees, clockwise), animatable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_rotation_effect(element: *mut VekaElement, degrees: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        modify(
            element,
            "rotationEffect",
            Params::new().with("degrees", num(degrees)),
        )
    }
}

/// Animates the content with `*animation` each time `value` changes. `animation` NULL: do not animate, even
/// in a `veka_with_animation`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_animation(
    element: *mut VekaElement,
    animation: *const VekaAnimation,
    value: i64,
) -> *mut VekaElement {
    let mut params = Params::new().with("value", Value::Int(value));
    if !animation.is_null() {
        // SAFETY: readable pointer (contract of the API).
        params = params.with("spec", Value::Animation(unsafe { *animation }.into()));
    }
    // SAFETY: contract of the API.
    unsafe { modify(element, "animation", params) }
}

/// How the content comes in and goes out during an animation. The transition is consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_transition(
    element: *mut VekaElement,
    transition: *mut VekaTransition,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API; both are taken back before any error.
        let (child, t) = unsafe { (take(element), take_transition(transition)) };
        let params = Params::new().with("transition", Value::Transition(t?));
        build_boxed("transition", params, vec![child?])
    })
}

/// Links the content to the views with the same `id`: when one disappears and the other appears in the same
/// animation, the new one starts from the place of the old one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_matched_geometry_effect(
    element: *mut VekaElement,
    id: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        let id = unsafe { string(id, "matched_geometry_effect") }?;
        let params = Params::new().with("id", Value::String(Rc::from(id)));
        build_boxed("matchedGeometryEffect", params, vec![child])
    })
}

/// The control a panel comes out of: the panel has `veka_transition_zoom(id)`, grows out of the control when
/// it enters, and goes back into it when it leaves.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_matched_transition_source(
    element: *mut VekaElement,
    id: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let child = unsafe { take(element) }?;
        let id = unsafe { string(id, "matched_transition_source") }?;
        let params = Params::new().with("id", Value::String(Rc::from(id)));
        build_boxed("matchedTransitionSource", params, vec![child])
    })
}

/// The identity of the element among its siblings (as `.id()` in Rust): a row keeps its state and animations
/// when the list changes, and comes in or goes out alone with its transition.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_id(element: *mut VekaElement, id: i64) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(crate::boxed(e.id(id)))
    })
}

/// Animates the content even when the system asks to reduce motion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_ignore_reduce_motion(element: *mut VekaElement) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "ignoreReduceMotion", Params::new()) }
}

/// Calls `callback` when the animations of the content are over.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_animation_end(
    element: *mut VekaElement,
    callback: VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let params = match action(callback, user) {
        Ok(a) => Params::new().with("action", Value::Action(a)),
        Err(e) => {
            // SAFETY: the element is consumed even on error.
            unsafe { crate::veka_element_free(element) };
            crate::set_error(e);
            return std::ptr::null_mut();
        }
    };
    // SAFETY: contract of the API.
    unsafe { modify(element, "onAnimationEnd", params) }
}

// --- Timelines -------------------------------------------------------------------------------

/// The description of a timeline: tracks with keyframes and events. Kept by the C side
/// (`veka_timeline_free`); `veka_state_new_timeline` copies it.
pub struct VekaTimeline {
    timeline: Timeline,
}

unsafe fn timeline_mut<'a>(t: *mut VekaTimeline) -> Result<&'a mut Timeline, String> {
    if t.is_null() {
        return Err("timeline NULL".into());
    }
    // SAFETY: pointer obtained from `veka_timeline_new` (contract of the API).
    Ok(unsafe { &mut (*t).timeline })
}

/// An empty timeline (speed 1, no loop).
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_new() -> *mut VekaTimeline {
    Box::into_raw(Box::new(VekaTimeline {
        timeline: Timeline::new(),
    }))
}

/// Adds a keyframe to the track `track` (created if needed): `value` at `time` seconds, `curve` easing the
/// segment that starts from this key.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_key(
    t: *mut VekaTimeline,
    track: *const c_char,
    time: f32,
    value: f32,
    curve: VekaCurve,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let tl = unsafe { timeline_mut(t) }?;
        let name = unsafe { string(track, "track") }?;
        let key = Keyframe::new(time, value).curve(curve.into());
        let i = match tl.tracks.iter().position(|tr| tr.name == name) {
            Some(i) => i,
            None => {
                tl.tracks.push(Track {
                    name: name.to_owned(),
                    keys: Vec::new(),
                });
                tl.tracks.len() - 1
            }
        };
        let keys = &mut tl.tracks[i].keys;
        keys.push(key);
        keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        Ok(())
    })
}

/// A named event at `time` seconds (see `veka_timeline_on_event`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_event(t: *mut VekaTimeline, time: f32, name: *const c_char) {
    guard((), || {
        // SAFETY: contract of the API.
        let tl = unsafe { timeline_mut(t) }?;
        let name = unsafe { string(name, "event") }?;
        *tl = std::mem::take(tl).event(time, name);
        Ok(())
    })
}

/// The duration in seconds (0: up to the last key or the last event).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_length(t: *mut VekaTimeline, seconds: f32) {
    guard((), || {
        // SAFETY: contract of the API.
        let tl = unsafe { timeline_mut(t) }?;
        tl.length = seconds.max(0.0);
        Ok(())
    })
}

/// Starts again from the beginning once at the end.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_looping(t: *mut VekaTimeline, looping: bool) {
    guard((), || {
        // SAFETY: contract of the API.
        unsafe { timeline_mut(t) }?.looping = looping;
        Ok(())
    })
}

/// Multiplies the playback speed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_speed(t: *mut VekaTimeline, speed: f32) {
    guard((), || {
        // SAFETY: contract of the API.
        unsafe { timeline_mut(t) }?.speed = speed.max(0.01);
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_free(t: *mut VekaTimeline) {
    if !t.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { Box::from_raw(t) });
    }
}

fn timeline_handle(s: *mut VekaState) -> Result<TimelineState, String> {
    if s.is_null() {
        return Err("timeline NULL".into());
    }
    Ok(TimelineState::from_bits(s as usize as u64))
}

/// A timeline state (created the first time with a copy of `*timeline`, found again afterwards), as the other
/// `veka_state_new_*`. `autoplay`: started as soon as it is created.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_state_new_timeline(
    _cx: *mut VekaContext,
    timeline: *const VekaTimeline,
    autoplay: bool,
) -> *mut VekaState {
    guard(std::ptr::null_mut(), || {
        if timeline.is_null() {
            return Err("timeline NULL".into());
        }
        // SAFETY: readable pointer (contract of the API).
        let tl = unsafe { (*timeline).timeline.clone() };
        let state = if autoplay {
            TimelineState::playing(tl)
        } else {
            TimelineState::new(tl)
        };
        Ok(state.to_bits() as usize as *mut VekaState)
    })
}

/// Starts (or resumes) the playback; at the end, it starts again from the beginning.
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_play(_cx: *mut VekaContext, s: *mut VekaState) {
    guard((), || {
        timeline_handle(s)?.play();
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_pause(_cx: *mut VekaContext, s: *mut VekaState) {
    guard((), || {
        timeline_handle(s)?.pause();
        Ok(())
    })
}

/// Pauses and goes back to the beginning.
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_stop(_cx: *mut VekaContext, s: *mut VekaState) {
    guard((), || {
        timeline_handle(s)?.stop();
        Ok(())
    })
}

/// Goes to `time` seconds.
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_seek(_cx: *mut VekaContext, s: *mut VekaState, time: f32) {
    guard((), || {
        timeline_handle(s)?.seek(time);
        Ok(())
    })
}

/// Changes direction from the present moment.
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_reverse(_cx: *mut VekaContext, s: *mut VekaState) {
    guard((), || {
        timeline_handle(s)?.reverse();
        Ok(())
    })
}

/// The value of the track `track` at the present moment (0 if it does not exist).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_timeline_value(
    _cx: *mut VekaContext,
    s: *mut VekaState,
    track: *const c_char,
) -> f32 {
    guard(0.0, || {
        // SAFETY: contract of the API.
        let track = unsafe { string(track, "track") }?;
        Ok(timeline_handle(s)?.value(track))
    })
}

/// The present moment, in seconds.
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_time(_cx: *mut VekaContext, s: *mut VekaState) -> f32 {
    guard(0.0, || Ok(timeline_handle(s)?.time()))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_is_playing(_cx: *mut VekaContext, s: *mut VekaState) -> bool {
    guard(false, || Ok(timeline_handle(s)?.is_playing()))
}

/// Function called for each event crossed, with its name.
pub type VekaEventFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, name: *const c_char, user: *mut c_void)>;

/// Calls `callback` for each event crossed during playback. May be called again at each `body` (the last
/// function given is kept).
#[unsafe(no_mangle)]
pub extern "C" fn veka_timeline_on_event(
    _cx: *mut VekaContext,
    s: *mut VekaState,
    callback: VekaEventFn,
    user: *mut c_void,
) {
    guard((), || {
        let cb = callback.ok_or("veka_timeline_on_event: NULL function")?;
        let user = user as usize;
        timeline_handle(s)?.on_event(move |name| {
            let c = std::ffi::CString::new(name.replace('\0', " ")).unwrap_or_default();
            // SAFETY: function and `user` valid as long as the interface exists (contract of the API).
            unsafe { cb(context(), c.as_ptr(), user as *mut c_void) };
        });
        Ok(())
    })
}

// --- Phases ----------------------------------------------------------------------------------

/// Draws the view for a phase of `veka_phase_animator`: `content` is a copy of the view (consumed), `phase`
/// the index of the phase. Returns the view to show (`content` with its modifiers).
pub type VekaPhaseContentFn = Option<
    unsafe extern "C" fn(content: *mut VekaElement, phase: usize, user: *mut c_void) -> *mut VekaElement,
>;

/// Goes through `phase_count` phases, as `.phaseAnimator(_:trigger:)`: `content` draws `element` (consumed)
/// for each phase, and Veka animates from one to the next with `animation` (NULL: `smooth`). With
/// `has_trigger`, each change of `trigger` plays the phases once, from the first back to it; without, they
/// loop as long as the view is shown. `user` must stay valid while the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_phase_animator(
    element: *mut VekaElement,
    phase_count: usize,
    has_trigger: bool,
    trigger: i64,
    animation: *const VekaAnimation,
    content: VekaPhaseContentFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let content = content.ok_or("veka_phase_animator: NULL function")?;
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        let spec: Animation = if animation.is_null() {
            Animation::default()
        } else {
            // SAFETY: a readable pointer (contract of the API).
            unsafe { *animation }.into()
        };
        let user = user as usize;
        let phases: Vec<usize> = (0..phase_count).collect();
        Ok(crate::boxed(child.phase_animator(
            phases,
            has_trigger.then_some(trigger),
            move |view, &phase| {
                let fallback = view.clone();
                // SAFETY: function and `user` given by the C; the copy of the view is the C's to consume.
                let e = unsafe { content(crate::boxed(view), phase, user as *mut c_void) };
                // SAFETY: an element given by Veka (or NULL: the view as it is).
                unsafe { take(e) }.unwrap_or(fallback)
            },
            move |_| spec,
        )))
    })
}
