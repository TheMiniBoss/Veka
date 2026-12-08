//! Drag and drop, list moves and tooltips in C. Each function takes `element` (consumed) and gives it
//! back with the modifier.
//!
//! An item has a kind (`"text"` and `"file"` go to and come from other apps; any other text names a kind
//! of your app) and bytes. Callbacks get the context and `user`; `user` must stay valid while the view
//! exists.

use std::ffi::{CString, c_char, c_void};

use veka_ui::views::{DragItem, Payload, TEXT_KIND};

use crate::{VekaContext, VekaElement, boxed, context, guard, string, take};

/// One dropped item, valid during the callback.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaDragItem {
    /// The kind, NUL-terminated (`"text"`, `"file"`, or one of your app's).
    pub kind: *const c_char,
    /// The bytes (a text or a file's path in UTF-8, without NUL), `len` long.
    pub data: *const u8,
    pub len: usize,
}

/// Items dropped at (`x`, `y`) in the view.
pub type VekaDropFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        items: *const VekaDragItem,
        count: usize,
        x: f32,
        y: f32,
        user: *mut c_void,
    ),
>;

/// A drag the view takes came over it (`targeted` true), or left or dropped.
pub type VekaTargetedFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, targeted: bool, user: *mut c_void)>;

/// The rows `ids` (`count`, valid during the call) were dragged onto the row `target`; `after` is true when
/// they go after it.
pub type VekaMoveFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        ids: *const i64,
        count: usize,
        target: i64,
        after: bool,
        user: *mut c_void,
    ),
>;

/// `element` can be dragged with one item of `kind` (NULL: `"text"`) and the `len` bytes at `data`
/// (copied). The view follows the pointer in transparency; a text or file goes out to other apps.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_draggable(
    element: *mut VekaElement,
    kind: *const c_char,
    data: *const u8,
    len: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let kind = if kind.is_null() {
            TEXT_KIND
        } else {
            // SAFETY: contract of the API.
            unsafe { string(kind, "veka_draggable : kind") }?
        };
        let bytes: &[u8] = if data.is_null() || len == 0 {
            &[]
        } else {
            // SAFETY: `len` bytes at `data`, by the contract of the API.
            unsafe { std::slice::from_raw_parts(data, len) }
        };
        Ok(boxed(e.draggable(Payload::new(kind, bytes))))
    })
}

/// `drop(cx, items, count, x, y, user)` when items of one of the `kind_count` `kinds` are dropped on
/// `element` (only those items; `kind_count` 0: any). `targeted` (may be NULL) is told when a drag it
/// takes is over the view, to highlight it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_drop_destination(
    element: *mut VekaElement,
    kinds: *const *const c_char,
    kind_count: usize,
    drop: VekaDropFn,
    targeted: VekaTargetedFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let drop = drop.ok_or("veka_drop_destination : fonction NULL")?;
        let mut names = Vec::new();
        for i in 0..kind_count {
            // SAFETY: `kind_count` strings at `kinds`, by the contract of the API.
            names.push(unsafe { string(*kinds.add(i), "veka_drop_destination : kinds") }?);
        }
        let user = user as usize;
        let on_drop = move |items: Vec<DragItem>, at: veka_foundation::Point| {
            let kinds: Vec<CString> = items
                .iter()
                .map(|i| CString::new(i.kind.as_bytes()).unwrap_or_default())
                .collect();
            let c: Vec<VekaDragItem> = items
                .iter()
                .zip(&kinds)
                .map(|(i, k)| VekaDragItem {
                    kind: k.as_ptr(),
                    data: i.data.as_ptr(),
                    len: i.data.len(),
                })
                .collect();
            // SAFETY: function and `user` given by the C, valid while the view exists.
            unsafe { drop(context(), c.as_ptr(), c.len(), at.x, at.y, user as *mut c_void) };
        };
        Ok(boxed(match targeted {
            Some(t) => e.drop_destination_targeted(&names, on_drop, move |on| {
                // SAFETY: function and `user` given by the C.
                unsafe { t(context(), on, user as *mut c_void) }
            }),
            None => e.drop_destination(&names, on_drop),
        }))
    })
}

/// A tooltip: `text` shows after the pointer rests on `element` a moment.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_help(element: *mut VekaElement, text: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        let text = unsafe { string(text, "veka_help : text") }?;
        Ok(boxed(e.help(text)))
    })
}

/// The rows of the lists in `element` can be dragged to another place: `callback` gets their identities
/// (rows identified by a text in `.vk` are not passed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_move(
    element: *mut VekaElement,
    callback: VekaMoveFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_on_move : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_move(move |keys, target, after| {
            let int = |k: &veka_ui::Key| match k {
                veka_ui::Key::Int(i) => Some(*i),
                veka_ui::Key::Str(_) => None,
            };
            let Some(target) = int(&target) else { return };
            let ids: Vec<i64> = keys.iter().filter_map(int).collect();
            // SAFETY: function and `user` given by the C, valid while the view exists.
            unsafe {
                callback(
                    context(),
                    ids.as_ptr(),
                    ids.len(),
                    target,
                    after,
                    user as *mut c_void,
                )
            };
        })))
    })
}

/// Whether a drop destination takes the `count` items (valid during the call) at (`x`, `y`) in the view.
pub type VekaDropAcceptsFn = Option<
    unsafe extern "C" fn(items: *const VekaDragItem, count: usize, x: f32, y: f32, user: *mut c_void) -> bool,
>;

/// The drop destinations of `element` look at a drag before taking it: `accepts` gets the items of their
/// kinds and the location, while the drag is over the view, and returns `false` to refuse it there (no
/// highlight, no drop). Put it after `veka_drop_destination`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_drop_accepts(
    element: *mut VekaElement,
    accepts: VekaDropAcceptsFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let accepts = accepts.ok_or("veka_drop_accepts : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.drop_accepts(move |items, at| {
            let kinds: Vec<CString> = items
                .iter()
                .map(|i| CString::new(i.kind.as_bytes()).unwrap_or_default())
                .collect();
            let c: Vec<VekaDragItem> = items
                .iter()
                .zip(&kinds)
                .map(|(i, k)| VekaDragItem {
                    kind: k.as_ptr(),
                    data: i.data.as_ptr(),
                    len: i.data.len(),
                })
                .collect();
            // SAFETY: function and `user` given by the C, valid while the view exists.
            unsafe { accepts(c.as_ptr(), c.len(), at.x, at.y, user as *mut c_void) }
        })))
    })
}

/// A tooltip that shows the view `tip` (consumed: an image, a text with its shortcut…) at its ideal size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_help_view(
    element: *mut VekaElement,
    tip: *mut VekaElement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        let tip = unsafe { take(tip) }?;
        Ok(boxed(e.help_view(tip)))
    })
}

// --- Host mode ----------------------------------------------------------------------------------------

/// What a drag from another app did over the host's view (`veka_host_external_drag`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaExternalDragPhase {
    /// Came over the view, or moved on it.
    Over,
    /// Left the view, or was cancelled.
    Exited,
    /// Dropped.
    Dropped,
}

/// Host mode: a drag from another app (the engine's content browser, the system) over the view, at
/// (`x`, `y`) in points, with `count` items (copied). Returns 1 if a view takes it there (show a copy
/// cursor), 0 if not, -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_external_drag(
    host: *mut crate::VekaHost,
    phase: VekaExternalDragPhase,
    x: f32,
    y: f32,
    items: *const VekaDragItem,
    count: usize,
) -> i32 {
    guard(-1, || {
        let mut payload = Payload::default();
        for i in 0..count {
            // SAFETY: `count` items at `items`, by the contract of the API.
            let item = unsafe { &*items.add(i) };
            let kind = if item.kind.is_null() {
                TEXT_KIND
            } else {
                // SAFETY: contract of the API.
                unsafe { string(item.kind, "veka_host_external_drag : kind") }?
            };
            let data: &[u8] = if item.data.is_null() || item.len == 0 {
                &[]
            } else {
                // SAFETY: `len` bytes at `data`.
                unsafe { std::slice::from_raw_parts(item.data, item.len) }
            };
            payload.items.push(DragItem::new(kind, data));
        }
        let position = veka_foundation::Point::new(x, y);
        let event = match phase {
            VekaExternalDragPhase::Over => veka_ui::ExternalDrag::Over { position, payload },
            VekaExternalDragPhase::Exited => veka_ui::ExternalDrag::Exited,
            VekaExternalDragPhase::Dropped => veka_ui::ExternalDrag::Dropped { position, payload },
        };
        let host = crate::host::host_ref(host)?;
        Ok(i32::from(host.surface().external_drag(event)))
    })
}

/// Host mode: a drag of a view that left the host's view, for the host to carry on (to the engine or
/// the system). Calls `out(cx, items, count, 0, 0, user)` with its text and file items and returns 1,
/// or returns 0 when there is none. Ask after each event.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_take_drag(
    host: *mut crate::VekaHost,
    out: VekaDropFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        let host = crate::host::host_ref(host)?;
        let Some(payload) = host.surface().take_external_drag() else {
            return Ok(0);
        };
        let out = out.ok_or("veka_host_take_drag : fonction NULL")?;
        let kinds: Vec<CString> = payload
            .items
            .iter()
            .map(|i| CString::new(i.kind.as_bytes()).unwrap_or_default())
            .collect();
        let c: Vec<VekaDragItem> = payload
            .items
            .iter()
            .zip(&kinds)
            .map(|(i, k)| VekaDragItem {
                kind: k.as_ptr(),
                data: i.data.as_ptr(),
                len: i.data.len(),
            })
            .collect();
        // SAFETY: function and `user` given by the C.
        unsafe { out(std::ptr::null_mut(), c.as_ptr(), c.len(), 0.0, 0.0, user) };
        Ok(1)
    })
}

/// The label of a drop destination next to the pointer: returns the text (copied at once, NULL or `""`:
/// none) for the `count` items (valid during the call) at (`x`, `y`) in the view, and sets `*refused` to
/// refuse the drag there with that text as the reason.
pub type VekaDropHintFn = Option<
    unsafe extern "C" fn(
        items: *const VekaDragItem,
        count: usize,
        x: f32,
        y: f32,
        refused: *mut bool,
        user: *mut c_void,
    ) -> *const c_char,
>;

/// A label next to the pointer while a drag is over the drop destinations of `element` ("Attach Lamp to
/// Room"), or the reason they refuse it. Put it after `veka_drop_destination`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_drop_hint(
    element: *mut VekaElement,
    hint: VekaDropHintFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let hint = hint.ok_or("veka_drop_hint : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.drop_hint(move |items, at| {
            let kinds: Vec<CString> = items
                .iter()
                .map(|i| CString::new(i.kind.as_bytes()).unwrap_or_default())
                .collect();
            let c: Vec<VekaDragItem> = items
                .iter()
                .zip(&kinds)
                .map(|(i, k)| VekaDragItem {
                    kind: k.as_ptr(),
                    data: i.data.as_ptr(),
                    len: i.data.len(),
                })
                .collect();
            let mut refused = false;
            // SAFETY: function and `user` given by the C, valid while the view exists.
            let text = unsafe { hint(c.as_ptr(), c.len(), at.x, at.y, &mut refused, user as *mut c_void) };
            if text.is_null() {
                return None;
            }
            // SAFETY: a C string from the callback, read at once.
            let text = unsafe { std::ffi::CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned();
            if text.is_empty() {
                return None;
            }
            Some(if refused {
                veka_ui::views::DropHint::Refused(text)
            } else {
                veka_ui::views::DropHint::Label(text)
            })
        })))
    })
}

/// Calls `moved(cx, items, count, x, y, user)` each time a drag that the drop destinations of `element` take
/// moves over them (`x`, `y` in the destination), to draw a preview of the drop (an asset placed in a
/// viewport). The items are valid during the call. The drag left, dropped or was cancelled when their
/// `targeted` callback gets `false`. Put it after `veka_drop_destination`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_drop_move(
    element: *mut VekaElement,
    moved: VekaDropFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let moved = moved.ok_or("veka_on_drop_move : fonction NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_drop_move(move |items, at| {
            let kinds: Vec<CString> = items
                .iter()
                .map(|i| CString::new(i.kind.as_bytes()).unwrap_or_default())
                .collect();
            let c: Vec<VekaDragItem> = items
                .iter()
                .zip(&kinds)
                .map(|(i, k)| VekaDragItem {
                    kind: k.as_ptr(),
                    data: i.data.as_ptr(),
                    len: i.data.len(),
                })
                .collect();
            // SAFETY: function and `user` given by the C, valid while the view exists.
            unsafe { moved(context(), c.as_ptr(), c.len(), at.x, at.y, user as *mut c_void) };
        })))
    })
}

/// Cancels the drag in progress started in a window of the app, as Escape does: nothing is dropped and the
/// destination under the pointer gets `targeted` false. Call it from a callback (a drop move, a key); it
/// takes effect at the end of the current event.
#[unsafe(no_mangle)]
pub extern "C" fn veka_drag_cancel() {
    veka_ui::views::cancel_drag();
}
