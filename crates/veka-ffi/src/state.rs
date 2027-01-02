//! Les états : des valeurs gardées par Veka pour une vue, comme `State<T>` en Rust.
//!
//! Les `veka_state_new_*` se font dans la fonction `setup` d'une fenêtre (ou dans `body`), toujours
//! dans le même ordre : Veka retrouve les états par ordre d'appel. `setup` est rappelée avant chaque
//! `body`, et renvoie alors les mêmes états.

use veka_foundation::Color;
use veka_ui::State;

use std::rc::Rc;

use veka_ui::schema::{Binding, Value};

use crate::value::{VekaColor, VekaStateKind, VekaStateValue};

use crate::{VekaContext, guard};

/// Un état. Opaque : c'est une poignée, pas un pointeur à libérer.
pub struct VekaState {
    _private: u8,
}

fn handle<T>(state: State<T>) -> *mut VekaState {
    state.to_bits() as usize as *mut VekaState
}

pub(crate) fn state<T>(s: *mut VekaState) -> Result<State<T>, String> {
    if s.is_null() {
        return Err("NULL state".into());
    }
    Ok(State::from_bits(s as usize as u64))
}

/// Crée un état entier (la première fois) ou retrouve le même (les fois suivantes).
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_new_int(_cx: *mut VekaContext, initial: i64) -> *mut VekaState {
    guard(std::ptr::null_mut(), || Ok(handle(State::new(initial))))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_get_int(_cx: *mut VekaContext, s: *mut VekaState) -> i64 {
    guard(0, || Ok(state::<i64>(s)?.get()))
}

/// Change la valeur : la vue sera reconstruite avant la prochaine image.
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_set_int(_cx: *mut VekaContext, s: *mut VekaState, value: i64) {
    guard((), || {
        state::<i64>(s)?.set(value);
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_new_number(_cx: *mut VekaContext, initial: f64) -> *mut VekaState {
    guard(std::ptr::null_mut(), || Ok(handle(State::new(initial))))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_get_number(_cx: *mut VekaContext, s: *mut VekaState) -> f64 {
    guard(0.0, || Ok(state::<f64>(s)?.get()))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_set_number(_cx: *mut VekaContext, s: *mut VekaState, value: f64) {
    guard((), || {
        state::<f64>(s)?.set(value);
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_new_bool(_cx: *mut VekaContext, initial: bool) -> *mut VekaState {
    guard(std::ptr::null_mut(), || Ok(handle(State::new(initial))))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_get_bool(_cx: *mut VekaContext, s: *mut VekaState) -> bool {
    guard(false, || Ok(state::<bool>(s)?.get()))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_set_bool(_cx: *mut VekaContext, s: *mut VekaState, value: bool) {
    guard((), || {
        state::<bool>(s)?.set(value);
        Ok(())
    })
}

/// Crée un état couleur (la première fois) ou retrouve le même (les fois suivantes).
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_new_color(_cx: *mut VekaContext, initial: VekaColor) -> *mut VekaState {
    guard(std::ptr::null_mut(), || {
        Ok(handle(State::new(Color::from(initial))))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_get_color(_cx: *mut VekaContext, s: *mut VekaState) -> VekaColor {
    guard(
        VekaColor {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        },
        || {
            let c = state::<Color>(s)?.get();
            Ok(VekaColor {
                r: c.r,
                g: c.g,
                b: c.b,
                a: c.a,
            })
        },
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_state_set_color(_cx: *mut VekaContext, s: *mut VekaState, value: VekaColor) {
    guard((), || {
        state::<Color>(s)?.set(Color::from(value));
        Ok(())
    })
}

/// A state as a binding of the schema (`veka_state_value`).
pub(crate) fn binding(v: VekaStateValue) -> Result<Binding, String> {
    fn make<T: Clone + 'static>(s: State<T>, get: fn(T) -> Value, set: fn(&Value) -> Option<T>) -> Binding {
        Binding {
            get: Rc::new(move || get(s.get())),
            set: Rc::new(move |v| {
                if let Some(t) = set(&v) {
                    s.set(t);
                }
            }),
        }
    }
    Ok(match v.kind {
        VekaStateKind::Int => make(state::<i64>(v.state)?, Value::Int, |v| match *v {
            Value::Int(i) => Some(i),
            Value::Float(f) => Some(f as i64),
            _ => None,
        }),
        VekaStateKind::Number => make(state::<f64>(v.state)?, Value::Float, |v| match *v {
            Value::Int(i) => Some(i as f64),
            Value::Float(f) => Some(f),
            _ => None,
        }),
        VekaStateKind::Bool => make(state::<bool>(v.state)?, Value::Bool, |v| match *v {
            Value::Bool(b) => Some(b),
            _ => None,
        }),
        VekaStateKind::Color => make(state::<Color>(v.state)?, Value::Color, |v| match *v {
            Value::Color(c) => Some(c),
            _ => None,
        }),
        VekaStateKind::String => make(
            state::<String>(v.state)?,
            |s| Value::String(Rc::from(s)),
            |v| match v {
                Value::String(s) | Value::Enum(s) => Some(s.to_string()),
                _ => None,
            },
        ),
    })
}
