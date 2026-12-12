//! Shared data in C: a model the C keeps whose readers Veka notes (`veka_shared_*`), values put in the
//! environment of a subtree, and preferences that children give to their ancestors.

use std::any::Any;
use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_ui::ObservationRegistrar;
use veka_ui::views::{EnvKey, Reducer};

use crate::gestures::with;
use crate::{VekaContext, VekaElement, context, guard, string};

/// The prefix of the environment and preference keys of the C API.
const PREFIX: &str = "c:";

fn key(name: &str) -> EnvKey {
    EnvKey::Named(Rc::from(format!("{PREFIX}{name}")))
}

// --- Shared models ---------------------------------------------------------------------------------

/// The readers of a model kept by the C (a struct of the game, of the app): the views that read it are
/// evaluated again when the C says it changed, and only them.
pub struct VekaShared {
    registrar: ObservationRegistrar,
}

/// A new model handle. The C keeps its data; free it with `veka_shared_free` once no view uses it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_shared_new() -> *mut VekaShared {
    Box::into_raw(Box::new(VekaShared {
        registrar: ObservationRegistrar::new(),
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_shared_free(shared: *mut VekaShared) {
    if !shared.is_null() {
        // SAFETY: a handle given by `veka_shared_new` (contract of the API).
        drop(unsafe { Box::from_raw(shared) });
    }
}

unsafe fn shared<'a>(s: *const VekaShared) -> Option<&'a VekaShared> {
    // SAFETY: NULL or a live handle (contract of the API).
    unsafe { s.as_ref() }
}

/// The view being evaluated reads the whole model: call it in a body (it does nothing elsewhere).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_shared_read(shared: *const VekaShared) {
    // SAFETY: contract of the API.
    if let Some(s) = unsafe { self::shared(shared) } {
        s.registrar.access(None);
    }
}

/// The view being evaluated reads the field `field` of the model (a number the C chooses): it is
/// evaluated again only when that field (or the whole model) changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_shared_read_key(shared: *const VekaShared, field: u32) {
    // SAFETY: contract of the API.
    if let Some(s) = unsafe { self::shared(shared) } {
        s.registrar.access(Some(field));
    }
}

/// The model changed: every view that read it is evaluated again before the next frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_shared_changed(shared: *const VekaShared) {
    // SAFETY: contract of the API.
    if let Some(s) = unsafe { self::shared(shared) } {
        s.registrar.changed(None);
    }
}

/// The field `field` of the model changed: the views that read it (or the whole model) are evaluated
/// again before the next frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_shared_changed_key(shared: *const VekaShared, field: u32) {
    // SAFETY: contract of the API.
    if let Some(s) = unsafe { self::shared(shared) } {
        s.registrar.changed(Some(field));
    }
}

/// A view evaluated on its own: `setup` (its states) then `body`, called again when one of its states or
/// a model it read (`veka_shared_read`) changes, without evaluating the view around it. Two views at the
/// same place with the same `body` are the same view (they keep their states). `user` must stay valid
/// while the view exists.
#[unsafe(no_mangle)]
pub extern "C" fn veka_view(
    setup: crate::VekaSetupFn,
    body: crate::VekaBodyFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let b = body.ok_or("veka_view: NULL body")?;
        let tag = b as usize as u64 ^ setup.map_or(0, |s| (s as usize as u64).rotate_left(17));
        Ok(crate::boxed(veka_ui::component_tagged(
            tag,
            "c",
            crate::app::window_view(setup, body, user),
        )))
    })
}

// --- Environment values ----------------------------------------------------------------------------

/// A pointer kept in the environment (a model, a struct of the app).
#[derive(Clone, Copy)]
struct Pointer(usize);

/// Puts `value` under `name` in the environment of `element` and of the views inside it, read with
/// `veka_environment_get_pointer`. Veka does not own it: it must stay valid while the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_environment_pointer(
    element: *mut VekaElement,
    name: *const c_char,
    value: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_environment_pointer") }?.to_owned();
        let value = value as usize;
        // SAFETY: contract of the API.
        Ok(unsafe {
            with(element, move |e| {
                e.environment_named(&format!("{PREFIX}{name}"), Rc::new(Pointer(value)))
            })
        })
    })
}

/// The pointer put under `name` above the view being evaluated, or NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_environment_get_pointer(name: *const c_char) -> *mut c_void {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_environment_get_pointer") }?;
        let v = veka_ui::Environment::named(&format!("{PREFIX}{name}"));
        Ok(v.and_then(|v| v.downcast_ref::<Pointer>().copied())
            .map_or(std::ptr::null_mut(), |p| p.0 as *mut c_void))
    })
}

/// Puts the number `value` under `name` in the environment of `element` and of the views inside it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_environment_number(
    element: *mut VekaElement,
    name: *const c_char,
    value: f64,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_environment_number") }?.to_owned();
        // SAFETY: contract of the API.
        Ok(unsafe {
            with(element, move |e| {
                e.environment_named(&format!("{PREFIX}{name}"), Rc::new(value))
            })
        })
    })
}

/// The number put under `name` above the view being evaluated, or `fallback`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_environment_get_number(name: *const c_char, fallback: f64) -> f64 {
    guard(fallback, || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_environment_get_number") }?;
        let v = veka_ui::Environment::named(&format!("{PREFIX}{name}"));
        Ok(v.and_then(|v| v.downcast_ref::<f64>().copied())
            .unwrap_or(fallback))
    })
}

// --- Preferences -------------------------------------------------------------------------------------

/// How the numbers of a subtree are combined into one.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaPreferenceReduce {
    Sum,
    Max,
    Min,
    /// The first one in the order of the tree.
    First,
    /// The last one in the order of the tree.
    Last,
}

/// The number of a preference, once it is known and each time it changes.
pub type VekaPreferenceFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, value: f64, user: *mut c_void)>;

fn reducer(reduce: VekaPreferenceReduce, fallback: f64) -> Reducer {
    Reducer {
        reduce: Rc::new(move |values: Vec<Rc<dyn Any>>| {
            let mut nums = values.iter().filter_map(|v| v.downcast_ref::<f64>().copied());
            let v = match reduce {
                VekaPreferenceReduce::Sum => {
                    let all: Vec<f64> = nums.collect();
                    if all.is_empty() {
                        fallback
                    } else {
                        all.iter().sum()
                    }
                }
                VekaPreferenceReduce::Max => nums
                    .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))))
                    .unwrap_or(fallback),
                VekaPreferenceReduce::Min => nums
                    .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x))))
                    .unwrap_or(fallback),
                VekaPreferenceReduce::First => nums.clone().next().unwrap_or(fallback),
                VekaPreferenceReduce::Last => nums.next_back().unwrap_or(fallback),
            };
            Rc::new(v) as Rc<dyn Any>
        }),
        same: Rc::new(|a, b| a.downcast_ref::<f64>() == b.downcast_ref::<f64>()),
    }
}

/// `element` gives the number `value` for the preference `name` to its ancestors (instead of the values
/// of the views inside it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_preference(
    element: *mut VekaElement,
    name: *const c_char,
    value: f64,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_preference") }?;
        let k = key(name);
        // SAFETY: contract of the API.
        Ok(unsafe { with(element, move |e| e.preference_keyed(k, Rc::new(value))) })
    })
}

/// Calls `changed` with the number of the preference `name` in `element` (the values of the views inside
/// it combined with `reduce`, `fallback` when none gives one), once it is known and each time it
/// changes, after the frame is laid out. `user` must stay valid while the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_preference_change(
    element: *mut VekaElement,
    name: *const c_char,
    reduce: VekaPreferenceReduce,
    fallback: f64,
    changed: VekaPreferenceFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_on_preference_change") }?;
        let f = changed.ok_or("veka_on_preference_change: NULL function")?;
        let k = key(name);
        let user = user as usize;
        // SAFETY: contract of the API.
        Ok(unsafe {
            with(element, move |e| {
                e.on_preference_change_keyed(k, reducer(reduce, fallback), move |v| {
                    if let Some(v) = v.downcast_ref::<f64>() {
                        // SAFETY: function and `user` given by the C.
                        f(context(), *v, user as *mut c_void);
                    }
                })
            })
        })
    })
}
