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
    unsafe extern "C" fn(cx: *mut VekaContext, items: *const VekaDragItem, count: usize, x: f32, y: f32, user: *mut c_void),
>;

/// A drag the view takes came over it (`targeted` true), or left or dropped.
pub type VekaTargetedFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, targeted: bool, user: *mut c_void)>;

/// The rows `ids` (`count`, valid during the call) were dragged onto the row `target`; `after` is true when
/// they go after it.
pub type VekaMoveFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, ids: *const i64, count: usize, target: i64, after: bool, user: *mut c_void),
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
            unsafe { callback(context(), ids.as_ptr(), ids.len(), target, after, user as *mut c_void) };
        })))
    })
}

