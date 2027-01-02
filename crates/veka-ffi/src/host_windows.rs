//! Host mode: the floating windows the views declare (`veka_floating_window`), opened and drawn by the host
//! with its own GPU, like its main window.

use std::ffi::{CString, c_char, c_void};

use veka_app::host::WindowChange;
use veka_foundation::{Rect, Size};

use crate::host::{
    VekaCursor, VekaHost, VekaHostEvent, VekaHostTarget, cursor_of, host_ref, input_event, target_texture,
};
use crate::{VekaElement, boxed, guard, string, take};

/// What the host does with a floating window.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowChangeKind {
    /// Open the window `id` at `x`, `y`, `width`, `height` (points, from the top left corner of the
    /// host's Veka area) with `title`; then draw it (`veka_host_window_render…`) and give it its events
    /// (`veka_host_window_event`).
    Open,
    /// The views moved or resized it.
    Move,
    /// Its title changed.
    Title,
    /// Close it: the view that declared it is gone.
    Close,
}

/// A change of a floating window, given to the `VekaWindowFn` of the host. Its strings are valid during
/// the call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWindowChange {
    pub kind: VekaWindowChangeKind,
    pub id: *const c_char,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// `Open` and `Title`; NULL otherwise.
    pub title: *const c_char,
}

/// Called by Veka, after it drew the main picture (`veka_host_render…`), for each change of the floating
/// windows. It may call the `veka_host_window_…` functions.
pub type VekaWindowFn = Option<unsafe extern "C" fn(change: *const VekaWindowChange, user: *mut c_void)>;

/// Says how the host opens, moves and closes the floating windows the views declare
/// (`veka_floating_window`). Without it, they are not shown. `user` is given back to `callback`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_set_window_callback(
    host: *mut VekaHost,
    callback: VekaWindowFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let vh = unsafe { host.as_mut() }.ok_or("NULL host")?;
        vh.window_callback = Some((callback, user as usize));
        Ok(0)
    })
}

/// Gives the host the changes of its windows, without any borrow of it held (the callback calls back).
pub(crate) fn dispatch(host: *mut VekaHost) {
    // SAFETY: a host of the C (contract of the API), only borrowed here.
    let Some(vh) = (unsafe { host.as_mut() }) else {
        return;
    };
    let changes = vh.host.take_window_changes();
    let Some((Some(callback), user)) = vh.window_callback else {
        return;
    };
    for c in changes {
        let (kind, id, frame, title) = match c {
            WindowChange::Open { id, frame, title } => (VekaWindowChangeKind::Open, id, frame, Some(title)),
            WindowChange::Move { id, frame } => (VekaWindowChangeKind::Move, id, frame, None),
            WindowChange::Title { id, title } => (VekaWindowChangeKind::Title, id, Rect::ZERO, Some(title)),
            WindowChange::Close { id } => {
                // Its target is no longer needed.
                // SAFETY: as above.
                if let Some(vh) = unsafe { host.as_mut() } {
                    vh.window_targets.retain(|(w, _, _)| *w != id);
                }
                (VekaWindowChangeKind::Close, id, Rect::ZERO, None)
            }
        };
        let id = CString::new(id.replace('\0', " ")).unwrap_or_default();
        let title = title.map(|t| CString::new(t.replace('\0', " ")).unwrap_or_default());
        let change = VekaWindowChange {
            kind,
            id: id.as_ptr(),
            x: frame.origin.x,
            y: frame.origin.y,
            width: frame.size.width,
            height: frame.size.height,
            title: title.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
        };
        // SAFETY: the host's function and pointer (contract of the API).
        unsafe { callback(&change, user as *mut c_void) };
    }
}

/// A function of a floating window: the person moved it (its new frame), or asked to close it.
pub type VekaWindowMovedFn =
    Option<unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32, user: *mut c_void)>;

/// A floating window: a real window next to the host's, that shows `content` (consumed) while `element`
/// (consumed, returned) is shown. `id` names it; `x`, `y`, `width`, `height` are its frame in points from
/// the top left corner of the Veka area. `on_move` (may be NULL) gets the frame the person gave it (keep it
/// in a state); `on_close` (may be NULL) is called when the person asks to close it. `user` must stay valid
/// as long as the view exists. In an app (`veka_app_run`), Veka opens it as a window of the system, owned by
/// the app's window; in host mode, the host opens it (`veka_host_set_window_callback`).
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn veka_floating_window(
    element: *mut VekaElement,
    id: *const c_char,
    title: *const c_char,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    content: *mut VekaElement,
    on_move: VekaWindowMovedFn,
    on_close: crate::value::VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let content = unsafe { take(content) };
        let element = unsafe { take(element) }?;
        let content = content?;
        let id = unsafe { string(id, "id of the window") }?;
        let title = unsafe { string(title, "title") }?;
        let user = user as usize;
        let mut w = element.floating_window(id, title, Rect::new(x, y, width, height), content);
        if let Some(f) = on_move {
            // SAFETY: the C's function and pointer (contract of the API).
            w = w.on_move(move |r| unsafe {
                f(
                    r.origin.x,
                    r.origin.y,
                    r.size.width,
                    r.size.height,
                    user as *mut c_void,
                )
            });
        }
        if let Some(f) = on_close {
            // SAFETY: as above.
            w = w.on_close(move || unsafe { f(crate::context(), user as *mut c_void) });
        }
        Ok(boxed(veka_ui::View::into_element(w)))
    })
}

fn id_of<'a>(id: *const c_char) -> Result<&'a str, String> {
    // SAFETY: contract of the API.
    unsafe { string(id, "id of the window") }
}

/// The size of the floating window `id` in points and its display scale (at first, its frame and the
/// scale of the main window). Returns 0, -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_resize(
    host: *mut VekaHost,
    id: *const c_char,
    width: f32,
    height: f32,
    scale: f32,
) -> i32 {
    guard(-1, || {
        host_ref(host)?.window_resize(id_of(id)?, Size::new(width, height), scale);
        Ok(0)
    })
}

/// The person moved or resized the floating window `id` (its new frame, like in `Open`): the view is told
/// (`on_move`). Returns 0, -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_moved(
    host: *mut VekaHost,
    id: *const c_char,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> i32 {
    guard(-1, || {
        host_ref(host)?.window_moved(id_of(id)?, Rect::new(x, y, width, height));
        Ok(0)
    })
}

/// The person asked to close the floating window `id`: the view decides (`on_close`); a `Close` follows
/// when it removes the window. Returns 0, -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_close(host: *mut VekaHost, id: *const c_char) -> i32 {
    guard(-1, || {
        host_ref(host)?.window_close(id_of(id)?);
        Ok(0)
    })
}

/// Gives Veka an event of the floating window `id` (positions in points of that window). Returns what
/// Veka took (`VEKA_TAKEN_*`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_event(
    host: *mut VekaHost,
    id: *const c_char,
    event: *const VekaHostEvent,
) -> u32 {
    guard(0, || {
        // SAFETY: contract of the API.
        let e = unsafe { event.as_ref() }.ok_or("NULL event")?;
        let h = host_ref(host)?;
        let id = id_of(id)?;
        Ok(input_event(e).map_or(0, |i| h.window_event(id, i).bits()))
    })
}

/// The cursor the views of the floating window `id` ask for.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_cursor(host: *mut VekaHost, id: *const c_char) -> VekaCursor {
    guard(VekaCursor::Arrow, || {
        Ok(cursor_of(host_ref(host)?.window_cursor(id_of(id)?)))
    })
}

/// 1 if the floating window `id` must be drawn, 0 at rest, -1 on error (an unknown window is at rest).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_needs_frame(host: *mut VekaHost, id: *const c_char) -> i32 {
    guard(-1, || {
        Ok(i32::from(host_ref(host)?.window_needs_frame(id_of(id)?)))
    })
}

/// The size of the picture of the floating window `id` in pixels. Returns 0, -1 for an unknown window.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_pixel_size(
    host: *mut VekaHost,
    id: *const c_char,
    width: *mut u32,
    height: *mut u32,
) -> i32 {
    guard(-1, || {
        let id = id_of(id)?;
        let (w, h) = host_ref(host)?
            .window_pixel_size(id)
            .ok_or_else(|| format!("no floating window `{id}`"))?;
        // SAFETY: contract of the API (NULL is allowed).
        unsafe {
            if let Some(width) = width.as_mut() {
                *width = w;
            }
            if let Some(height) = height.as_mut() {
                *height = h;
            }
        }
        Ok(0)
    })
}

/// Like `veka_host_render_rgba`, for the floating window `id`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_render_rgba(
    host: *mut VekaHost,
    id: *const c_char,
    now: f64,
    pixels: *mut u8,
    capacity: usize,
    width: *mut u32,
    height: *mut u32,
) -> i32 {
    guard(-1, || {
        let id = id_of(id)?;
        let h = host_ref(host)?;
        let (w, ht) = h
            .window_pixel_size(id)
            .ok_or_else(|| format!("no floating window `{id}`"))?;
        let need = w as usize * ht as usize * 4;
        if pixels.is_null() || capacity < need {
            return Err(format!(
                "veka_host_window_render_rgba: {need} bytes needed, {capacity} given"
            ));
        }
        let Some(frame) = h.window_render_rgba(id, now) else {
            return Ok(0);
        };
        // SAFETY: contract of the API: `pixels` holds `capacity` >= `need` bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(frame.pixels.as_ptr(), pixels, frame.pixels.len());
            if let Some(width) = width.as_mut() {
                *width = frame.width;
            }
            if let Some(height) = height.as_mut() {
                *height = frame.height;
            }
        }
        Ok(1)
    })
}

/// Like `veka_host_render`, for the floating window `id`, into its own texture of the host.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_render(
    host: *mut VekaHost,
    id: *const c_char,
    now: f64,
    target: *const VekaHostTarget,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let t = unsafe { target.as_ref() }.ok_or("NULL VekaHostTarget")?;
        let vh = unsafe { host.as_mut() }.ok_or("NULL host")?;
        let id = id_of(id)?;
        let key = (t.handle, t.width, t.height, t.format);
        let i = match vh.window_targets.iter().position(|(w, _, _)| w == id) {
            Some(i) if vh.window_targets[i].1 == key => i,
            found => {
                // SAFETY: contract of the API.
                let texture = unsafe { target_texture(&vh.host, t) }?;
                match found {
                    Some(i) => {
                        vh.window_targets[i] = (id.to_string(), key, texture);
                        i
                    }
                    None => {
                        vh.window_targets.push((id.to_string(), key, texture));
                        vh.window_targets.len() - 1
                    }
                }
            }
        };
        let texture = vh.window_targets[i].2.clone();
        Ok(i32::from(vh.host.window_render(id, now, &texture, t.keep)))
    })
}
