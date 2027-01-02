//! Colors, values and parameters: the "data" way to the schema.

use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_foundation::Color;
use veka_ui::Action;
use veka_ui::schema::{Params, Value};

use crate::anima::{VekaAnimation, VekaTransition};
use crate::colora::{VekaPaint, VekaTheme};
use crate::{VekaContext, context, string};

/// An sRGB color, components from 0 to 1.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl From<VekaColor> for Color {
    fn from(c: VekaColor) -> Self {
        Color::rgba(c.r, c.g, c.b, c.a)
    }
}

/// Couleur opaque.
#[unsafe(no_mangle)]
pub extern "C" fn veka_rgb(r: f32, g: f32, b: f32) -> VekaColor {
    VekaColor { r, g, b, a: 1.0 }
}

/// Color with an opacity.
#[unsafe(no_mangle)]
pub extern "C" fn veka_rgba(r: f32, g: f32, b: f32, a: f32) -> VekaColor {
    VekaColor { r, g, b, a }
}

/// Color from an integer `0xRRGGBB`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_hex(rgb: u32) -> VekaColor {
    let c = Color::hex(rgb);
    VekaColor {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

/// Function called by an action (click on a button, tap…).
pub type VekaActionFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;

/// An action: the function and its pointer `user`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaAction {
    pub callback: VekaActionFn,
    pub user: *mut c_void,
}

pub(crate) fn action(callback: VekaActionFn, user: *mut c_void) -> Result<Action, String> {
    let callback = callback.ok_or("action: NULL function")?;
    // SAFETY: the function and `user` come from C, which guarantees that they are valid as long as the
    // interface exists (contract of the API).
    Ok(Action::new(move || unsafe { callback(context(), user) }))
}

/// Type of a [`VekaValue`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaValueKind {
    Bool,
    Int,
    Number,
    String,
    Color,
    /// An enum value by its name (`"title"`, `"leading"`…), in `string`.
    Enum,
    Action,
    /// A paint (`VekaPaint*`, copied: the C side keeps it).
    Paint,
    /// A theme (`VekaTheme*`, shared: the C side keeps it).
    Theme,
    /// An animation spec, by value.
    Animation,
    /// A transition (`VekaTransition*`, copied: the C side keeps it).
    Transition,
    /// An action that owns its `user` (`veka_action_owned`): consumed by the element it is given to.
    OwnedAction,
    /// A state read and changed by the view (`veka_state_value`), like `$name` in `.vk`.
    State,
}

/// Content of a [`VekaValue`], according to its type.
#[repr(C)]
#[derive(Clone, Copy)]
pub union VekaValueData {
    pub boolean: bool,
    pub integer: i64,
    pub number: f64,
    pub string: *const c_char,
    pub color: VekaColor,
    pub action: VekaAction,
    pub paint: *const VekaPaint,
    pub theme: *const VekaTheme,
    pub animation: VekaAnimation,
    pub transition: *const VekaTransition,
    pub owned_action: *mut VekaOwnedAction,
    pub state: VekaStateValue,
}

/// The type of a state (`veka_state_value`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaStateKind {
    Int,
    Number,
    Bool,
    Color,
    String,
}

/// A state as a value (`VekaValue` of kind `State`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaStateValue {
    pub state: *mut crate::state::VekaState,
    pub kind: VekaStateKind,
}

/// A state as a parameter (`veka_state_new_…` of the same `kind`), read and changed by the view: like
/// `$name` in `.vk`, for a view of a plugin (`veka_plugin_view`) or a parameter that takes a state.
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_value(state: *mut crate::state::VekaState, kind: VekaStateKind) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::State,
        data: VekaValueData {
            state: VekaStateValue { state, kind },
        },
    }
}

/// A parameter value. Built with `veka_number`, `veka_string`…
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VekaValue {
    pub kind: VekaValueKind,
    pub data: VekaValueData,
}

/// A named parameter, for example `{ "spacing", veka_number(16) }`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VekaParam {
    pub name: *const c_char,
    pub value: VekaValue,
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_bool(value: bool) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Bool,
        data: VekaValueData { boolean: value },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_int(value: i64) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Int,
        data: VekaValueData { integer: value },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_number(value: f64) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Number,
        data: VekaValueData { number: value },
    }
}

/// UTF-8 string, copied when the element is built.
#[unsafe(no_mangle)]
pub extern "C" fn veka_string(value: *const c_char) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::String,
        data: VekaValueData { string: value },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_color(value: VekaColor) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Color,
        data: VekaValueData { color: value },
    }
}

/// Enum value by its name: `veka_enum("title")`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_enum(name: *const c_char) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Enum,
        data: VekaValueData { string: name },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_action(callback: VekaActionFn, user: *mut c_void) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Action,
        data: VekaValueData {
            action: VekaAction { callback, user },
        },
    }
}

/// An action that owns `user` (`veka_action_owned`). Opaque.
pub struct VekaOwnedAction {
    callback: unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void),
    user: *mut c_void,
    free: VekaFreeFn,
}

/// Frees the `user` of an owned action.
pub type VekaFreeFn = Option<unsafe extern "C" fn(user: *mut c_void)>;

impl Drop for VekaOwnedAction {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: given by the C for this, called once.
            unsafe { free(self.user) };
        }
    }
}

/// Like `veka_action`, but the action owns `user`: `free(user)` is called when Veka no longer needs the
/// action (the view that holds it is gone), never before. For views built again and again (a plugin's
/// views): each build gives its own `user`. The value is consumed by the element it is given to: give it
/// once. With a NULL `callback`, `free(user)` is called at once and the value is invalid.
// `user` is only given back to the C's own `free`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_action_owned(
    callback: VekaActionFn,
    user: *mut c_void,
    free: VekaFreeFn,
) -> VekaValue {
    let owned = match callback {
        Some(callback) => Box::into_raw(Box::new(VekaOwnedAction { callback, user, free })),
        None => {
            if let Some(free) = free {
                // SAFETY: given by the C for this.
                unsafe { free(user) };
            }
            std::ptr::null_mut()
        }
    };
    VekaValue {
        kind: VekaValueKind::OwnedAction,
        data: VekaValueData { owned_action: owned },
    }
}

/// A paint as a parameter value (`fill`, `foregroundColor`…). It is copied when the element is built: the C
/// side keeps it and frees it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_paint_value(paint: *const VekaPaint) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Paint,
        data: VekaValueData { paint },
    }
}

/// A theme as a parameter value (`theme` modifier). The C side keeps it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_theme_value(theme: *const VekaTheme) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Theme,
        data: VekaValueData { theme },
    }
}

/// An animation spec as a parameter value.
#[unsafe(no_mangle)]
pub extern "C" fn veka_animation_value(animation: VekaAnimation) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Animation,
        data: VekaValueData { animation },
    }
}

/// A transition as a parameter value (copied when used: the C side keeps it).
#[unsafe(no_mangle)]
pub extern "C" fn veka_transition_value(transition: *const VekaTransition) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Transition,
        data: VekaValueData { transition },
    }
}

/// Converts the C parameters.
pub(crate) unsafe fn params(params: *const VekaParam, count: usize) -> Result<Params, String> {
    let mut out = Params::new();
    if count == 0 {
        return Ok(out);
    }
    if params.is_null() {
        return Err("NULL array of parameters".into());
    }
    // SAFETY: `count` readable parameters (contract of the API).
    for p in unsafe { std::slice::from_raw_parts(params, count) } {
        // SAFETY: valid C string (contract of the API).
        let name = unsafe { string(p.name, "name of the parameter") }?;
        // SAFETY: only the field told by `kind` is read.
        let value = unsafe {
            match p.value.kind {
                VekaValueKind::Bool => Value::Bool(p.value.data.boolean),
                VekaValueKind::Int => Value::Int(p.value.data.integer),
                VekaValueKind::Number => Value::Float(p.value.data.number),
                VekaValueKind::String => Value::String(Rc::from(string(p.value.data.string, name)?)),
                VekaValueKind::Color => Value::Color(p.value.data.color.into()),
                VekaValueKind::Enum => Value::Enum(Rc::from(string(p.value.data.string, name)?)),
                VekaValueKind::Action => {
                    let a = p.value.data.action;
                    Value::Action(action(a.callback, a.user)?)
                }
                VekaValueKind::Paint => {
                    let p = p.value.data.paint;
                    if p.is_null() {
                        return Err(format!("{name}: NULL paint"));
                    }
                    Value::Paint((*p).paint.clone())
                }
                VekaValueKind::Theme => {
                    let t = p.value.data.theme;
                    if t.is_null() {
                        return Err(format!("{name}: NULL theme"));
                    }
                    Value::Theme((*t).theme.clone())
                }
                VekaValueKind::Animation => Value::Animation(p.value.data.animation.into()),
                VekaValueKind::Transition => {
                    let t = p.value.data.transition;
                    if t.is_null() {
                        return Err(format!("{name}: NULL transition"));
                    }
                    Value::Transition((*t).transition.clone())
                }
                VekaValueKind::OwnedAction => {
                    let o = p.value.data.owned_action;
                    if o.is_null() {
                        return Err(format!("{name}: NULL action"));
                    }
                    // Consumed here (contract of `veka_action_owned`): freed with the action.
                    let o = Box::from_raw(o);
                    Value::Action(Action::new(move || (o.callback)(context(), o.user)))
                }
                VekaValueKind::State => Value::Binding(
                    crate::state::binding(p.value.data.state).map_err(|e| format!("{name}: {e}"))?,
                ),
            }
        };
        out = out.with(name, value);
    }
    Ok(out)
}
