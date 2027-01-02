//! For languages with a garbage collector (C#, Java, Swift…): views, states and bindings whose `user` Veka
//! owns. `free(user)` is called once Veka no longer needs it, never before, on the thread of the interface.

use std::ffi::{CString, c_char, c_void};
use std::rc::Rc;

use veka_ui::schema::{Binding, Value};
use veka_ui::{Key, State};

use crate::value::{VekaFreeFn, VekaValue, VekaValueArray, VekaValueData, VekaValueKind, value};
use crate::{VekaContext, VekaElement, boxed, guard, set_error, string, take};

/// A `user` and how to free it.
struct Owned {
    user: *mut c_void,
    free: VekaFreeFn,
}

impl Drop for Owned {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: given by the C for this, called once.
            unsafe { free(self.user) };
        }
    }
}

// --- Views -----------------------------------------------------------------------------------------

/// Like `veka_view`, for a language whose views all go through the same `body`: `view_type` is the number
/// of the kind of view (one per class). Two views at the same place with the same `view_type` are the same
/// view and keep their states. The element owns `user`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_view_owned(
    view_type: u64,
    body: crate::VekaBodyFn,
    user: *mut c_void,
    free: VekaFreeFn,
) -> *mut VekaElement {
    let owned = Owned { user, free };
    guard(std::ptr::null_mut(), || {
        if body.is_none() {
            return Err("veka_view_owned: NULL body".into());
        }
        // `owned` is captured whole: it is freed with the view.
        let render = crate::app::window_view(None, body, owned.user);
        let tag = view_type ^ 0x6f77_6e65_6420_7669;
        Ok(boxed(veka_ui::component_tagged(tag, "view", move || {
            let _keep = &owned;
            render()
        })))
    })
}

/// An object kept by the view being built: the first time, `user` itself; the next times, `user` is freed at
/// once and the first one is given back. Call it in `body`, always in the same order, as the
/// `veka_state_new_…`. Veka owns the object and frees it with the view.
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_object(
    _cx: *mut VekaContext,
    user: *mut c_void,
    free: VekaFreeFn,
) -> *mut c_void {
    let owned = Rc::new(Owned { user, free });
    guard(std::ptr::null_mut(), || Ok(State::new(owned).get().user))
}

/// As `veka_id`, with a text: the identity of the element among its siblings, and the value of a choice of a
/// picker or of a tab.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_id_named(element: *mut VekaElement, id: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let id = unsafe { string(id, "veka_id_named") }?;
        Ok(boxed(e.id(Key::Str(Rc::from(id)))))
    })
}

// --- Bindings --------------------------------------------------------------------------------------

/// Writes the current value in `value`. A text or an array only has to live until the next call.
pub type VekaBindingGetFn = Option<unsafe extern "C" fn(user: *mut c_void, value: *mut VekaValue)>;

/// Receives the value chosen in the view (valid during the call).
pub type VekaBindingSetFn = Option<unsafe extern "C" fn(user: *mut c_void, value: *const VekaValue)>;

/// A binding that owns `user` (`veka_binding_owned`). Opaque.
pub struct VekaOwnedBinding {
    get: unsafe extern "C" fn(user: *mut c_void, value: *mut VekaValue),
    set: unsafe extern "C" fn(user: *mut c_void, value: *const VekaValue),
    owned: Owned,
}

/// A value read and changed by the view through two functions, where `veka_state_value` takes a state:
/// `veka_element("Toggle", …)` with `isOn`. It owns `user`, and is consumed by the element it is given to.
#[unsafe(no_mangle)]
pub extern "C" fn veka_binding_owned(
    get: VekaBindingGetFn,
    set: VekaBindingSetFn,
    user: *mut c_void,
    free: VekaFreeFn,
) -> VekaValue {
    let owned = Owned { user, free };
    let binding = match (get, set) {
        (Some(get), Some(set)) => Box::into_raw(Box::new(VekaOwnedBinding { get, set, owned })),
        _ => {
            set_error("veka_binding_owned: NULL function");
            std::ptr::null_mut()
        }
    };
    VekaValue {
        kind: VekaValueKind::OwnedBinding,
        data: VekaValueData {
            owned_binding: binding,
        },
    }
}

/// `count` simple values (numbers, texts, colors, booleans, arrays), copied when the element is built: a
/// range (`in: 0...10` is the array of 0 and 10), several axes, the arguments of a shader.
#[unsafe(no_mangle)]
pub extern "C" fn veka_array(items: *const VekaValue, count: usize) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Array,
        data: VekaValueData {
            array: VekaValueArray { items, count },
        },
    }
}

/// The binding of the schema of an owned one (consumed).
pub(crate) fn binding(b: Box<VekaOwnedBinding>) -> Binding {
    let b: Rc<VekaOwnedBinding> = Rc::from(b);
    let getter = b.clone();
    Binding {
        get: Rc::new(move || {
            let mut out = crate::veka_int(0);
            // SAFETY: the C's function with its own `user`, still owned; what it wrote is read at once.
            unsafe {
                (getter.get)(getter.owned.user, &mut out);
                value(&out, "binding").unwrap_or_else(|e| {
                    set_error(e);
                    Value::Int(0)
                })
            }
        }),
        set: Rc::new(move |v| {
            let mut lent = Lent::default();
            if let Some(v) = lent.lend(&v) {
                // SAFETY: as above; `lent` keeps the texts and the arrays during the call.
                unsafe { (b.set)(b.owned.user, &v) };
            }
        }),
    }
}

/// What a `VekaValue` given to the C points to.
#[derive(Default)]
struct Lent {
    texts: Vec<CString>,
    arrays: Vec<Box<[VekaValue]>>,
}

impl Lent {
    /// `None` for what is not a simple value.
    fn lend(&mut self, v: &Value) -> Option<VekaValue> {
        Some(match v {
            Value::Bool(b) => crate::veka_bool(*b),
            Value::Int(i) => crate::veka_int(*i),
            Value::Float(f) => crate::veka_number(*f),
            Value::Color(c) => crate::veka_color(crate::veka_rgba(c.r, c.g, c.b, c.a)),
            Value::String(s) | Value::Enum(s) => {
                let text = CString::new(s.replace('\0', " ")).unwrap_or_default();
                let p = text.as_ptr();
                self.texts.push(text);
                crate::veka_string(p)
            }
            Value::Array(a) => {
                let items = a.iter().map(|v| self.lend(v)).collect::<Option<Box<[_]>>>()?;
                let v = veka_array(items.as_ptr(), items.len());
                self.arrays.push(items);
                v
            }
            _ => return None,
        })
    }
}

/// A material as a parameter value (`material`, `materialGroup`). It is copied when the element is built:
/// the C side keeps it and frees it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_material_value(material: *const crate::VekaMaterial) -> VekaValue {
    VekaValue {
        kind: VekaValueKind::Material,
        data: VekaValueData { material },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use veka_ui::{Size, Surface};

    use super::*;

    thread_local! {
        /// How many `user` exist, and how many were given.
        static ALIVE: Cell<i32> = const { Cell::new(0) };
        static GIVEN: Cell<i32> = const { Cell::new(0) };
        static SEEN: Cell<i32> = const { Cell::new(0) };
        static ON: Cell<bool> = const { Cell::new(false) };
    }

    fn give() -> *mut c_void {
        ALIVE.set(ALIVE.get() + 1);
        GIVEN.set(GIVEN.get() + 1);
        Box::into_raw(Box::new(GIVEN.get())).cast()
    }

    unsafe extern "C" fn free(user: *mut c_void) {
        ALIVE.set(ALIVE.get() - 1);
        drop(unsafe { Box::from_raw(user.cast::<i32>()) });
    }

    unsafe extern "C" fn get(_: *mut c_void, v: *mut VekaValue) {
        unsafe { *v = crate::veka_bool(ON.get()) };
    }

    unsafe extern "C" fn set(_: *mut c_void, v: *const VekaValue) {
        ON.set(unsafe { (*v).data.boolean });
    }

    unsafe extern "C" fn child(cx: *mut VekaContext, _: *mut c_void) -> *mut VekaElement {
        let first = veka_state_object(cx, give(), Some(free));
        SEEN.set(unsafe { *first.cast::<i32>() });
        let on = crate::VekaParam {
            name: c"isOn".as_ptr(),
            value: veka_binding_owned(Some(get), Some(set), give(), Some(free)),
        };
        unsafe { crate::veka_element(c"Toggle".as_ptr(), &on, 1, std::ptr::null(), 0) }
    }

    unsafe extern "C" fn parent(_: *mut VekaContext, turn: *mut c_void) -> *mut VekaElement {
        let turn = unsafe { *turn.cast::<*mut crate::VekaShared>() };
        unsafe { crate::veka_shared_read(turn) };
        veka_view_owned(1, Some(child), give(), Some(free))
    }

    #[test]
    fn what_veka_owns_is_freed_once_and_the_first_state_stays() {
        let mut turn = crate::veka_shared_new();
        let view = crate::app::window_view(None, Some(parent), (&raw mut turn).cast());
        let mut surface = Surface::new(veka_ui::component(view));
        surface.resize(Size::new(200.0, 100.0), 1.0);
        surface.frame();
        let first = SEEN.get();
        let alive = ALIVE.get();
        for _ in 0..3 {
            unsafe { crate::veka_shared_changed(turn) };
            surface.frame();
        }
        assert!(GIVEN.get() >= 12, "built {} times", GIVEN.get() / 3);
        assert_eq!(SEEN.get(), first, "the view keeps its first object");
        assert_eq!(ALIVE.get(), alive, "nothing piles up");
        drop(surface);
        assert_eq!(ALIVE.get(), 0);
        unsafe { crate::veka_shared_free(turn) };
    }

    #[test]
    fn what_is_refused_is_freed_too() {
        assert!(veka_view_owned(1, None, give(), Some(free)).is_null());
        let wrong = crate::VekaParam {
            name: c"nothing".as_ptr(),
            value: veka_binding_owned(Some(get), Some(set), give(), Some(free)),
        };
        assert!(unsafe { crate::veka_element(c"Toggle".as_ptr(), &wrong, 1, std::ptr::null(), 0) }.is_null());
        assert_eq!(ALIVE.get(), 0);
    }

    #[test]
    fn an_array_reads_back() {
        let items = [crate::veka_number(0.0), crate::veka_int(10)];
        let v = unsafe { value(&veka_array(items.as_ptr(), 2), "in") };
        assert!(matches!(v, Ok(Value::Array(a)) if a.len() == 2));
    }
}
