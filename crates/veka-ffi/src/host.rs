//! Host mode: Veka inside the window of another program (see `Docs/HOST_MODE.md`).
//!
//! The host keeps its window, its loop and its GPU. Each frame it gives Veka the size, the events and
//! the time; Veka says what it took and draws. Everything runs on the host's interface thread.
//!
//! ```c
//! VekaHost *host = veka_host_new(NULL, setup, body, user);
//! veka_host_resize(host, width, height, scale);
//! while (running) {
//!     VekaHostEvent e = { .kind = VEKA_HOST_POINTER_DOWN, .x = mx, .y = my };
//!     uint32_t taken = veka_host_event(host, &e);       // VEKA_TAKEN_POINTER | _KEYBOARD | _TEXT
//!     if (!(taken & VEKA_TAKEN_POINTER)) game_click(mx, my);
//!     if (veka_host_needs_frame(host)) veka_host_render_rgba(host, now, pixels, capacity, &w, &h);
//! }
//! veka_host_free(host);   // synchronous: no callback afterwards
//! ```

use std::ffi::c_void;

use veka_app::host::{Gpu, Host};
use veka_foundation::{Cursor, Key, Modifiers, Point, ScrollPhase, Vector};
use veka_ui::{Element, InputEvent, PointerButton, Size, View};

use crate::keyboard::{
    VEKA_MODIFIER_COMMAND, VEKA_MODIFIER_CONTROL, VEKA_MODIFIER_OPTION, VEKA_MODIFIER_SHIFT,
};
use crate::{VekaBodyFn, VekaElement, VekaSetupFn, VekaVk, boxed, guard, take, window_view};

/// The GPU Veka draws with. Opaque; `veka_gpu_new_default` makes one, the other constructors wrap the
/// host's own GPU.
pub struct VekaGpu {
    gpu: Gpu,
}

/// Veka inside a host. Opaque.
pub struct VekaHost {
    host: Host,
}

/// Opens the system's default GPU (a software one if there is none). Free it with `veka_gpu_free`, or
/// give it to `veka_host_new`, which takes it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_gpu_new_default() -> *mut VekaGpu {
    guard(std::ptr::null_mut(), || {
        let gpu = Gpu::headless().map_err(|e| e.to_string())?;
        Ok(Box::into_raw(Box::new(VekaGpu { gpu })))
    })
}

/// Frees a GPU nobody took.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gpu_free(gpu: *mut VekaGpu) {
    if !gpu.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { Box::from_raw(gpu) });
    }
}

/// The kinds of host events.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaHostEventKind {
    PointerMoved,
    /// `x`, `y`, `button`.
    PointerDown,
    PointerUp,
    /// The pointer left the host window.
    PointerLeft,
    /// `x`, `y`, `dx`, `dy` (points, positive `dy` scrolls the content up), `phase`.
    Scroll,
    /// `key`, `modifiers`, `repeat`.
    KeyDown,
    KeyUp,
    /// `character`: a Unicode code point typed (after dead keys).
    Char,
    /// `modifiers` changed.
    Modifiers,
    /// The host window lost the focus.
    FocusLost,
    /// The host window gained the focus.
    FocusGained,
}

/// An event of the host. Fill `kind` and the fields it names; the others are ignored.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaHostEvent {
    pub kind: VekaHostEventKind,
    /// The pointer, in points from the top-left of the Veka area.
    pub x: f32,
    pub y: f32,
    /// 0 primary (left), 1 secondary (right), 2 middle.
    pub button: u32,
    pub dx: f32,
    pub dy: f32,
    /// 0 wheel notch, 1 gesture began, 2 changed, 3 ended.
    pub phase: u32,
    /// A `VEKA_KEY_*` value, or a Unicode code point for a key that writes a character (lowercase).
    pub key: u32,
    /// `VEKA_MODIFIER_*` bits.
    pub modifiers: u32,
    pub repeat: bool,
    pub character: u32,
}

pub const VEKA_KEY_ENTER: u32 = 0x11_0000;
pub const VEKA_KEY_TAB: u32 = 0x11_0001;
pub const VEKA_KEY_ESCAPE: u32 = 0x11_0002;
pub const VEKA_KEY_BACKSPACE: u32 = 0x11_0003;
pub const VEKA_KEY_DELETE: u32 = 0x11_0004;
pub const VEKA_KEY_INSERT: u32 = 0x11_0005;
pub const VEKA_KEY_LEFT: u32 = 0x11_0006;
pub const VEKA_KEY_RIGHT: u32 = 0x11_0007;
pub const VEKA_KEY_UP: u32 = 0x11_0008;
pub const VEKA_KEY_DOWN: u32 = 0x11_0009;
pub const VEKA_KEY_HOME: u32 = 0x11_000A;
pub const VEKA_KEY_END: u32 = 0x11_000B;
pub const VEKA_KEY_PAGE_UP: u32 = 0x11_000C;
pub const VEKA_KEY_PAGE_DOWN: u32 = 0x11_000D;
/// F1 is `VEKA_KEY_F1`, F2 is `VEKA_KEY_F1 + 1`… up to F24.
pub const VEKA_KEY_F1: u32 = 0x11_0100;
/// ⌘ or Windows key (`VEKA_MODIFIER_COMMAND` is ⌘ on macOS and Ctrl elsewhere).
pub const VEKA_MODIFIER_META: u32 = 8;

/// What Veka took of an event, or wants now.
pub const VEKA_TAKEN_POINTER: u32 = 1;
pub const VEKA_TAKEN_KEYBOARD: u32 = 2;
pub const VEKA_TAKEN_TEXT: u32 = 4;

/// The cursor Veka wants.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCursor {
    Arrow,
    Text,
    PointingHand,
    ResizeHorizontal,
    ResizeVertical,
    OpenHand,
    ClosedHand,
    NotAllowed,
}

fn key_of(code: u32) -> Option<Key> {
    Some(match code {
        VEKA_KEY_ENTER => Key::Enter,
        VEKA_KEY_TAB => Key::Tab,
        VEKA_KEY_ESCAPE => Key::Escape,
        VEKA_KEY_BACKSPACE => Key::Backspace,
        VEKA_KEY_DELETE => Key::Delete,
        VEKA_KEY_INSERT => Key::Insert,
        VEKA_KEY_LEFT => Key::ArrowLeft,
        VEKA_KEY_RIGHT => Key::ArrowRight,
        VEKA_KEY_UP => Key::ArrowUp,
        VEKA_KEY_DOWN => Key::ArrowDown,
        VEKA_KEY_HOME => Key::Home,
        VEKA_KEY_END => Key::End,
        VEKA_KEY_PAGE_UP => Key::PageUp,
        VEKA_KEY_PAGE_DOWN => Key::PageDown,
        c if (VEKA_KEY_F1..VEKA_KEY_F1 + 24).contains(&c) => Key::F((c - VEKA_KEY_F1 + 1) as u8),
        c => Key::Character(char::from_u32(c).filter(|_| c < 0x11_0000)?),
    })
}

fn modifiers_of(bits: u32) -> Modifiers {
    let mut m = Modifiers::NONE;
    for (bit, flag) in [
        (VEKA_MODIFIER_SHIFT, Modifiers::SHIFT),
        (VEKA_MODIFIER_CONTROL, Modifiers::CONTROL),
        (VEKA_MODIFIER_OPTION, Modifiers::ALT),
        (VEKA_MODIFIER_META, Modifiers::META),
        (VEKA_MODIFIER_COMMAND, Modifiers::COMMAND),
    ] {
        if bits & bit != 0 {
            m = m | flag;
        }
    }
    m
}

fn button_of(b: u32) -> PointerButton {
    match b {
        0 => PointerButton::Primary,
        1 => PointerButton::Secondary,
        _ => PointerButton::Middle,
    }
}

fn phase_of(p: u32) -> ScrollPhase {
    match p {
        1 => ScrollPhase::Began,
        2 => ScrollPhase::Changed,
        3 => ScrollPhase::Ended,
        _ => ScrollPhase::Wheel,
    }
}

fn host_ref<'a>(host: *mut VekaHost) -> Result<&'a mut Host, String> {
    // SAFETY: contract of the API (a host from `veka_host_new`, used on the interface thread).
    unsafe { host.as_mut() }
        .map(|h| &mut h.host)
        .ok_or_else(|| "NULL host".into())
}

fn new_host(gpu: *mut VekaGpu, view: impl Fn() -> Element + 'static) -> Result<*mut VekaHost, String> {
    let gpu = if gpu.is_null() {
        Gpu::headless().map_err(|e| e.to_string())?
    } else {
        // SAFETY: contract of the API: the GPU is taken.
        unsafe { Box::from_raw(gpu) }.gpu
    };
    let host = Host::new(gpu, veka_ui::component(view));
    Ok(Box::into_raw(Box::new(VekaHost { host })))
}

/// Creates a host with a view built like a window's (`setup` then `body`, called again when a state
/// changes). `gpu` is taken (NULL: Veka opens its own). NULL on error (see `veka_last_error`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_new(
    gpu: *mut VekaGpu,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> *mut VekaHost {
    guard(std::ptr::null_mut(), || {
        if body.is_none() {
            return Err("veka_host_new: body is NULL".into());
        }
        new_host(gpu, window_view(setup, body, user))
    })
}

/// Creates a host that shows the view `view_name` of a `.vk` file (hot reload with `veka_vk_reload`).
/// The file must stay alive as long as the host.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_new_vk(
    gpu: *mut VekaGpu,
    vk: *mut VekaVk,
    view_name: *const std::ffi::c_char,
) -> *mut VekaHost {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { crate::vk::veka_vk_view(vk, view_name) };
        let element = unsafe { take(element) }?;
        // The file's view is re-evaluated by its own program; the host shows its root as is.
        let cell = std::cell::RefCell::new(Some(element));
        new_host(gpu, move || {
            cell.borrow_mut()
                .take()
                .unwrap_or_else(|| veka_ui::prelude::Text("").into_element())
        })
    })
}

/// The size of the Veka area in points, and the display scale (2.0 on a Retina screen, 1.5 at 150 %).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_resize(host: *mut VekaHost, width: f32, height: f32, scale: f32) -> i32 {
    guard(-1, || {
        host_ref(host)?.resize(Size::new(width, height), scale);
        Ok(0)
    })
}

/// Gives Veka an event. Returns what it took, as `VEKA_TAKEN_*` bits: do not act on it yourself.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_event(host: *mut VekaHost, event: *const VekaHostEvent) -> u32 {
    guard(0, || {
        // SAFETY: contract of the API.
        let e = unsafe { event.as_ref() }.ok_or("NULL event")?;
        let h = host_ref(host)?;
        let position = Point::new(e.x, e.y);
        let input = match e.kind {
            VekaHostEventKind::PointerMoved => InputEvent::PointerMoved { position },
            VekaHostEventKind::PointerDown => InputEvent::PointerDown {
                position,
                button: button_of(e.button),
            },
            VekaHostEventKind::PointerUp => InputEvent::PointerUp {
                position,
                button: button_of(e.button),
            },
            VekaHostEventKind::PointerLeft => InputEvent::PointerLeft,
            VekaHostEventKind::Scroll => InputEvent::Scroll {
                position,
                delta: Vector::new(e.dx, e.dy),
                phase: phase_of(e.phase),
            },
            VekaHostEventKind::KeyDown | VekaHostEventKind::KeyUp => {
                let Some(key) = key_of(e.key) else {
                    return Ok(0);
                };
                InputEvent::Key {
                    key,
                    modifiers: modifiers_of(e.modifiers),
                    pressed: e.kind == VekaHostEventKind::KeyDown,
                    repeat: e.repeat,
                }
            }
            VekaHostEventKind::Char => match char::from_u32(e.character) {
                Some(c) if !c.is_control() => InputEvent::Char(c),
                _ => return Ok(0),
            },
            VekaHostEventKind::Modifiers => InputEvent::Modifiers(modifiers_of(e.modifiers)),
            VekaHostEventKind::FocusLost => {
                h.set_window_focus(false);
                return Ok(0);
            }
            VekaHostEventKind::FocusGained => return Ok(0),
        };
        Ok(h.event(input).bits())
    })
}

/// What Veka wants right now (`VEKA_TAKEN_*` bits), like ImGui's `WantCaptureMouse`,
/// `WantCaptureKeyboard` and `WantTextInput`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_wants(host: *mut VekaHost) -> u32 {
    guard(0, || Ok(host_ref(host)?.wants().bits()))
}

/// The cursor the views under the pointer ask for.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_cursor(host: *mut VekaHost) -> VekaCursor {
    guard(VekaCursor::Arrow, || {
        Ok(match host_ref(host)?.cursor() {
            Cursor::Arrow => VekaCursor::Arrow,
            Cursor::Text => VekaCursor::Text,
            Cursor::PointingHand => VekaCursor::PointingHand,
            Cursor::ResizeHorizontal => VekaCursor::ResizeHorizontal,
            Cursor::ResizeVertical => VekaCursor::ResizeVertical,
            Cursor::OpenHand => VekaCursor::OpenHand,
            Cursor::ClosedHand => VekaCursor::ClosedHand,
            Cursor::NotAllowed => VekaCursor::NotAllowed,
        })
    })
}

/// 1 if something changed or animates (draw), 0 at rest (Veka does no work), -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_needs_frame(host: *mut VekaHost) -> i32 {
    guard(-1, || Ok(i32::from(host_ref(host)?.needs_frame())))
}

/// The size of the picture in pixels, `width * scale` by `height * scale`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_pixel_size(host: *mut VekaHost, width: *mut u32, height: *mut u32) -> i32 {
    guard(-1, || {
        let (w, h) = host_ref(host)?.pixel_size();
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

/// The universal fallback: advances the animations to `now` (the host's time, in seconds) and, if
/// something changed, draws and writes the picture as RGBA (8 bits, sRGB, rows from the top) into
/// `pixels`, which holds `capacity` bytes. Returns 1 if it drew, 0 if nothing changed (`pixels` is left
/// as it was), -1 on error (`veka_last_error`; a buffer too small is an error). `width` and `height`
/// (each may be NULL) get the size in pixels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_render_rgba(
    host: *mut VekaHost,
    now: f64,
    pixels: *mut u8,
    capacity: usize,
    width: *mut u32,
    height: *mut u32,
) -> i32 {
    guard(-1, || {
        let h = host_ref(host)?;
        let (w, ht) = h.pixel_size();
        let need = w as usize * ht as usize * 4;
        if pixels.is_null() || capacity < need {
            return Err(format!(
                "veka_host_render_rgba: {need} bytes needed, {capacity} given"
            ));
        }
        let Some(frame) = h.render_rgba(now) else {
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

/// Frees the host. Synchronous: when it returns, no callback of yours runs again and the GPU
/// resources of this host are released, so a new host can be made at once on the same window.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_free(host: *mut VekaHost) {
    if !host.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { Box::from_raw(host) });
    }
}

/// The function of `veka_host_passthrough`: the zone's rectangle in points, in the Veka area.
pub type VekaZoneFn =
    Option<unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32, user: *mut c_void)>;

/// A zone of the host: `element` (consumed) keeps its place in the layout, but the pointer that falls on
/// it goes to the host (a game viewport). `callback` gets the rectangle on the first layout and each time
/// it changes, to convert coordinates. `user` must stay valid as long as the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_passthrough(
    element: *mut VekaElement,
    callback: VekaZoneFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let callback = callback.ok_or("veka_host_passthrough: NULL function")?;
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        let user = user as usize;
        Ok(boxed(element.host_passthrough(move |r| {
            // SAFETY: function and `user` come from the C (contract of the API).
            unsafe { callback(r.x(), r.y(), r.width(), r.height(), user as *mut c_void) }
        })))
    })
}
