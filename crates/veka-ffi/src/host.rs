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

use std::ffi::{c_char, c_void};

use veka_app::host::{Gpu, Host};
use veka_foundation::{Cursor, Key, Modifiers, Point, RegionKind, ScrollPhase, Vector, WindowAction};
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
    pub(crate) host: Host,
    /// The last target of `veka_host_render`, wrapped once.
    target: Option<(TargetKey, veka_app::host::Texture)>,
    /// The last target of each floating window (`veka_host_window_render`).
    pub(crate) window_targets: Vec<(String, TargetKey, veka_app::host::Texture)>,
    /// What tells the host to open, move and close its floating windows.
    pub(crate) window_callback: Option<(crate::host_windows::VekaWindowFn, usize)>,
    /// What runs the window commands of the views on the host's own window.
    pub(crate) command_callback: Option<(VekaWindowCommandFn, usize)>,
}

pub(crate) type TargetKey = (u64, u32, u32, VekaTextureFormat);

/// Wraps a texture of the host as a target of Veka's GPU.
///
/// # Safety
/// `t` describes a texture of the host's GPU (contract of `VekaHostTarget`).
pub(crate) unsafe fn target_texture(
    host: &Host,
    t: &VekaHostTarget,
) -> Result<veka_app::host::Texture, String> {
    // SAFETY: see above.
    unsafe {
        host.gpu().texture_from_native(
            t.handle,
            t.width,
            t.height,
            t.format.host(),
            veka_app::host::HostTextureUse::Target,
        )
    }
    .map_err(|e| e.to_string())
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
    /// A pinch: `x`, `y`, `dx` (the change of scale: 0.1 is 10 % bigger), `phase`.
    Magnify,
    /// Two fingers turning: `x`, `y`, `dx` (degrees, clockwise), `phase`.
    Rotate,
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
    /// Four arrows: moves in every direction.
    ResizeAll,
    /// The diagonal from the top left to the bottom right.
    ResizeNwse,
    /// The diagonal from the top right to the bottom left.
    ResizeNesw,
    Crosshair,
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
            m |= flag;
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

pub(crate) fn host_ref<'a>(host: *mut VekaHost) -> Result<&'a mut Host, String> {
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
    Ok(Box::into_raw(Box::new(VekaHost {
        host,
        target: None,
        window_targets: Vec::new(),
        window_callback: None,
        command_callback: None,
    })))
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
    let taken = guard(0, || {
        // SAFETY: contract of the API.
        let e = unsafe { event.as_ref() }.ok_or("NULL event")?;
        let h = host_ref(host)?;
        if e.kind == VekaHostEventKind::FocusLost {
            h.set_window_focus(false);
            return Ok(0);
        }
        Ok(input_event(e).map_or(0, |i| h.event(i).bits()))
    });
    dispatch_commands(host);
    taken
}

/// A host event as an event of Veka (`None`: nothing for Veka, or a change of focus).
pub(crate) fn input_event(e: &VekaHostEvent) -> Option<InputEvent> {
    {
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
            VekaHostEventKind::Magnify => InputEvent::Magnify {
                position,
                delta: e.dx,
                phase: phase_of(e.phase),
            },
            VekaHostEventKind::Rotate => InputEvent::Rotate {
                position,
                delta: e.dx,
                phase: phase_of(e.phase),
            },
            VekaHostEventKind::KeyDown | VekaHostEventKind::KeyUp => {
                let key = key_of(e.key)?;
                InputEvent::Key {
                    key,
                    modifiers: modifiers_of(e.modifiers),
                    pressed: e.kind == VekaHostEventKind::KeyDown,
                    repeat: e.repeat,
                }
            }
            VekaHostEventKind::Char => match char::from_u32(e.character) {
                Some(c) if !c.is_control() => InputEvent::Char(c),
                _ => return None,
            },
            VekaHostEventKind::Modifiers => InputEvent::Modifiers(modifiers_of(e.modifiers)),
            VekaHostEventKind::FocusLost | VekaHostEventKind::FocusGained => return None,
        };
        Some(input)
    }
}

/// What Veka wants right now (`VEKA_TAKEN_*` bits), like ImGui's `WantCaptureMouse`,
/// `WantCaptureKeyboard` and `WantTextInput`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_wants(host: *mut VekaHost) -> u32 {
    guard(0, || Ok(host_ref(host)?.wants().bits()))
}

/// A command on the host's main window, asked by the views (the buttons of `veka_window_controls` or
/// `veka_title_bar`). The host runs it on its own window.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowCommand {
    Minimize,
    /// Maximizes, or restores when the window is maximized.
    ToggleMaximize,
    /// The close button: run the app's usual close flow (it may ask to save, or refuse).
    Close,
    ToggleFullscreen,
    /// Brings the window to the front.
    Activate,
}

/// Runs a window command on the host's main window. It may call the host functions.
pub type VekaWindowCommandFn = Option<unsafe extern "C" fn(command: VekaWindowCommand, user: *mut c_void)>;

/// Says how the host runs the window commands of the views on its main window (minimize, maximize,
/// close…), for a host that lets Veka draw its title bar. Without it, those buttons do nothing. The
/// callback is called after `veka_host_event` and after drawing; `user` is given back to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_set_window_command_callback(
    host: *mut VekaHost,
    callback: VekaWindowCommandFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let vh = unsafe { host.as_mut() }.ok_or("NULL host")?;
        vh.command_callback = Some((callback, user as usize));
        Ok(0)
    })
}

/// Gives the host the window commands asked for, without any borrow of it held (the callback calls back).
pub(crate) fn dispatch_commands(host: *mut VekaHost) {
    // SAFETY: a host of the C (contract of the API), only borrowed here.
    let Some(vh) = (unsafe { host.as_mut() }) else {
        return;
    };
    // Taken even without a callback, so that they do not pile up.
    let actions = vh.host.take_window_actions();
    let Some((Some(callback), user)) = vh.command_callback else {
        return;
    };
    for a in actions {
        let command = match a {
            WindowAction::Minimize => VekaWindowCommand::Minimize,
            WindowAction::ToggleMaximize => VekaWindowCommand::ToggleMaximize,
            WindowAction::Close => VekaWindowCommand::Close,
            WindowAction::ToggleFullscreen => VekaWindowCommand::ToggleFullscreen,
            WindowAction::Activate => VekaWindowCommand::Activate,
        };
        // SAFETY: function and `user` given by the C code.
        unsafe { callback(command, user as *mut c_void) };
    }
}

/// Tells the views whether the host's main window is maximized, so the zoom button shows the right icon
/// and label. Call it when the window changes (and once at the start).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_set_window_maximized(host: *mut VekaHost, maximized: bool) -> i32 {
    guard(-1, || {
        host_ref(host)?.set_window_maximized(maximized);
        Ok(0)
    })
}

/// What a point of the Veka area is for the host's window (`veka_host_window_region_at`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowRegion {
    /// Nothing for the window there.
    None,
    /// A title bar (`veka_title_bar`, `veka_window_drag_area`…): a press there moves the window, a double
    /// click maximizes it.
    Drag,
    /// A window button.
    Control,
    /// A view inside a drag area that keeps the pointer (a field, a button).
    Client,
}

/// What the point (`x`, `y`) of the Veka area is for the host's window, as of the last drawing. On a
/// press over `Drag`, the host starts moving its window (and toggles maximize on a double click).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_window_region_at(host: *mut VekaHost, x: f32, y: f32) -> VekaWindowRegion {
    guard(VekaWindowRegion::None, || {
        Ok(match host_ref(host)?.region_at(Point::new(x, y)) {
            None => VekaWindowRegion::None,
            Some(RegionKind::Drag) => VekaWindowRegion::Drag,
            Some(RegionKind::Control(_)) => VekaWindowRegion::Control,
            Some(RegionKind::Client) => VekaWindowRegion::Client,
        })
    })
}

/// The cursor the views under the pointer ask for.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_cursor(host: *mut VekaHost) -> VekaCursor {
    guard(VekaCursor::Arrow, || Ok(cursor_of(host_ref(host)?.cursor())))
}

/// What a `VekaCursorAtFn` returns for "no cursor of mine here": the one the views around ask for.
pub const VEKA_CURSOR_DEFAULT: u32 = u32::MAX;

/// Picks the cursor at (`x`, `y`), in the element's own coordinates (0, 0 at its top left): a
/// `VekaCursor` value, or `VEKA_CURSOR_DEFAULT`.
pub type VekaCursorAtFn = Option<unsafe extern "C" fn(x: f32, y: f32, user: *mut c_void) -> u32>;

/// The cursor while the pointer is over `element`: `callback` gets the pointer in the element's own
/// coordinates (as in a canvas) and returns a `VekaCursor` value, or `VEKA_CURSOR_DEFAULT` for the cursor
/// the views around ask for (a gizmo: a hand over the rotation ring, left-right arrows over the X
/// handle…). It is called each time the pointer moves; `user` must live as long as the element.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_cursor_at(
    element: *mut VekaElement,
    callback: VekaCursorAtFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_cursor_at: NULL function")?;
        let user = user as usize;
        Ok(boxed(e.cursor_at(move |p| {
            // SAFETY: function and `user` given by the C code.
            let c = unsafe { callback(p.x, p.y, user as *mut c_void) };
            cursor_from(c)
        })))
    })
}

/// The cursor of a `VekaCursor` value (`None`: `VEKA_CURSOR_DEFAULT` or an unknown value).
pub(crate) fn cursor_from(c: u32) -> Option<Cursor> {
    Some(match c {
        x if x == VekaCursor::Arrow as u32 => Cursor::Arrow,
        x if x == VekaCursor::Text as u32 => Cursor::Text,
        x if x == VekaCursor::PointingHand as u32 => Cursor::PointingHand,
        x if x == VekaCursor::ResizeHorizontal as u32 => Cursor::ResizeHorizontal,
        x if x == VekaCursor::ResizeVertical as u32 => Cursor::ResizeVertical,
        x if x == VekaCursor::OpenHand as u32 => Cursor::OpenHand,
        x if x == VekaCursor::ClosedHand as u32 => Cursor::ClosedHand,
        x if x == VekaCursor::NotAllowed as u32 => Cursor::NotAllowed,
        x if x == VekaCursor::ResizeAll as u32 => Cursor::ResizeAll,
        x if x == VekaCursor::ResizeNwse as u32 => Cursor::ResizeNwse,
        x if x == VekaCursor::ResizeNesw as u32 => Cursor::ResizeNesw,
        x if x == VekaCursor::Crosshair as u32 => Cursor::Crosshair,
        _ => return None,
    })
}

pub(crate) fn cursor_of(c: Cursor) -> VekaCursor {
    match c {
        Cursor::Arrow => VekaCursor::Arrow,
        Cursor::Text => VekaCursor::Text,
        Cursor::PointingHand => VekaCursor::PointingHand,
        Cursor::ResizeHorizontal => VekaCursor::ResizeHorizontal,
        Cursor::ResizeVertical => VekaCursor::ResizeVertical,
        Cursor::OpenHand => VekaCursor::OpenHand,
        Cursor::ClosedHand => VekaCursor::ClosedHand,
        Cursor::NotAllowed => VekaCursor::NotAllowed,
        Cursor::ResizeAll => VekaCursor::ResizeAll,
        Cursor::ResizeNwse => VekaCursor::ResizeNwse,
        Cursor::ResizeNesw => VekaCursor::ResizeNesw,
        Cursor::Crosshair => VekaCursor::Crosshair,
    }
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
        crate::host_windows::dispatch(host);
        dispatch_commands(host);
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

// --- The host's GPU (step 12, PR 2) ----------------------------------------------------------------

/// The pixel format of a host texture.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTextureFormat {
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Bgra8Unorm,
    Bgra8UnormSrgb,
    Rgba16Float,
}

impl VekaTextureFormat {
    pub(crate) fn host(self) -> veka_app::host::HostFormat {
        use veka_app::host::HostFormat as F;
        match self {
            VekaTextureFormat::Rgba8Unorm => F::Rgba8Unorm,
            VekaTextureFormat::Rgba8UnormSrgb => F::Rgba8UnormSrgb,
            VekaTextureFormat::Bgra8Unorm => F::Bgra8Unorm,
            VekaTextureFormat::Bgra8UnormSrgb => F::Bgra8UnormSrgb,
            VekaTextureFormat::Rgba16Float => F::Rgba16Float,
        }
    }
}

/// The host's Vulkan objects (see `veka_gpu_from_vulkan`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaVulkanDevice {
    /// `vkGetInstanceProcAddr` of the host's loader.
    pub get_instance_proc_addr: *mut c_void,
    /// `VkInstance`, created with `api_version` and the `instance_extensions` (names, `count` of them).
    pub instance: *mut c_void,
    pub api_version: u32,
    pub instance_extensions: *const *const std::ffi::c_char,
    pub instance_extension_count: usize,
    /// `VkPhysicalDevice` and `VkDevice`, created with the `device_extensions`.
    pub physical_device: *mut c_void,
    pub device: *mut c_void,
    pub device_extensions: *const *const std::ffi::c_char,
    pub device_extension_count: usize,
    pub queue_family_index: u32,
    pub queue_index: u32,
}

#[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
unsafe fn names(list: *const *const std::ffi::c_char, count: usize) -> Vec<&'static std::ffi::CStr> {
    if list.is_null() {
        return Vec::new();
    }
    // SAFETY: `count` C strings (contract of the API). They are copied and leaked once: a GPU lives
    // for the whole program in practice, and wgpu wants `'static` names.
    (0..count)
        .filter_map(|i| unsafe { list.add(i).read().as_ref() })
        .map(|p| {
            let s = unsafe { std::ffi::CStr::from_ptr(p) }.to_owned();
            &*Box::leak(s.into_boxed_c_str())
        })
        .collect()
}

/// Veka on the host's Vulkan device: it submits to the host's queue and never destroys these objects,
/// which must outlive the GPU and every host made with it. NULL on error (`veka_last_error`). Give it to
/// `veka_host_new`, or free it with `veka_gpu_free`. Not available on macOS.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gpu_from_vulkan(device: *const VekaVulkanDevice) -> *mut VekaGpu {
    guard(std::ptr::null_mut(), || {
        #[cfg(all(not(target_vendor = "apple"), not(target_arch = "wasm32")))]
        {
            use ash::vk::{self, Handle};
            // SAFETY: contract of the API.
            let d = unsafe { device.as_ref() }.ok_or("NULL VekaVulkanDevice")?;
            if d.get_instance_proc_addr.is_null() {
                return Err("veka_gpu_from_vulkan: NULL get_instance_proc_addr".into());
            }
            let host = veka_app::host::VulkanDevice {
                // SAFETY: a `PFN_vkGetInstanceProcAddr` (contract of the API).
                get_instance_proc_addr: unsafe {
                    std::mem::transmute::<*mut c_void, vk::PFN_vkGetInstanceProcAddr>(
                        d.get_instance_proc_addr,
                    )
                },
                instance: vk::Instance::from_raw(d.instance as u64),
                api_version: d.api_version,
                instance_extensions: unsafe { names(d.instance_extensions, d.instance_extension_count) },
                physical_device: vk::PhysicalDevice::from_raw(d.physical_device as u64),
                device: vk::Device::from_raw(d.device as u64),
                device_extensions: unsafe { names(d.device_extensions, d.device_extension_count) },
                queue_family_index: d.queue_family_index,
                queue_index: d.queue_index,
            };
            let gpu = unsafe { Gpu::from_vulkan(&host) }.map_err(|e| e.to_string())?;
            Ok(Box::into_raw(Box::new(VekaGpu { gpu })))
        }
        #[cfg(not(all(not(target_vendor = "apple"), not(target_arch = "wasm32"))))]
        {
            let _ = device;
            Err("veka_gpu_from_vulkan: Vulkan is not available on this platform".into())
        }
    })
}

/// Veka on the host's Metal device and command queue (`id<MTLDevice>`, `id<MTLCommandQueue>`), which it
/// retains. NULL on error (`veka_last_error`). macOS only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gpu_from_metal(device: *mut c_void, queue: *mut c_void) -> *mut VekaGpu {
    guard(std::ptr::null_mut(), || {
        #[cfg(target_vendor = "apple")]
        {
            // SAFETY: contract of the API.
            let gpu = unsafe { Gpu::from_metal(device, queue) }.map_err(|e| e.to_string())?;
            Ok(Box::into_raw(Box::new(VekaGpu { gpu })))
        }
        #[cfg(not(target_vendor = "apple"))]
        {
            let _ = (device, queue);
            Err("veka_gpu_from_metal: Metal is only available on macOS".into())
        }
    })
}

/// Veka on the same GPU as the host's `ID3D12Device` (Windows). wgpu cannot take over a D3D12 device:
/// Veka opens its own on the host's adapter, and textures go between the two by NT shared handles
/// (`CreateSharedHandle` on resources made with `D3D12_HEAP_FLAG_SHARED`), without copy. The host
/// finishes its GPU work on a shared texture before `veka_host_render`; Veka finishes its own before
/// returning. NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gpu_from_d3d12(device: *mut c_void) -> *mut VekaGpu {
    guard(std::ptr::null_mut(), || {
        #[cfg(windows)]
        {
            // SAFETY: contract of the API.
            let gpu = unsafe { Gpu::from_d3d12(device) }.map_err(|e| e.to_string())?;
            Ok(Box::into_raw(Box::new(VekaGpu { gpu })))
        }
        #[cfg(not(windows))]
        {
            let _ = device;
            Err("veka_gpu_from_d3d12: D3D12 is only available on Windows".into())
        }
    })
}

/// Calls `body` again although no Veka state changed: data of the host that `body` reads changed (a
/// texture made after the host, a list of the game). Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_refresh(host: *mut VekaHost) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let vh = unsafe { host.as_mut() }.ok_or("NULL host")?;
        vh.host.refresh();
        Ok(0)
    })
}

/// Gives the address of an OpenGL function by its name (`wglGetProcAddress`, `eglGetProcAddress`,
/// `glXGetProcAddress`, SFML's `sf::Context::getFunction`…), NULL if unknown. `user` is the pointer given
/// to `veka_gpu_from_opengl`.
pub type VekaGlGetProc =
    Option<unsafe extern "C" fn(name: *const c_char, user: *mut c_void) -> *const c_void>;

/// Veka in the host's OpenGL context (OpenGL 3.3 or OpenGL ES 3.0), which is current on this thread now
/// and at each Veka call, and outlives the `VekaGpu`. Windows and Linux, in the library of the `veka/opengl`
/// plugin only (`plugins/opengl`); on macOS use Metal, or the pixel
/// fallback (`veka_host_render_rgba`). Veka changes the OpenGL state: the host restores its own after
/// each call (SFML: `resetGLStates()`). Textures are OpenGL texture names (`GL_TEXTURE_2D`); rows go from
/// the top of the picture. NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_gpu_from_opengl(
    get_proc_address: VekaGlGetProc,
    user: *mut c_void,
) -> *mut VekaGpu {
    guard(std::ptr::null_mut(), || {
        let get = get_proc_address.ok_or("NULL get_proc_address")?;
        #[cfg(all(
            feature = "opengl",
            any(windows, target_os = "linux", target_os = "android", target_os = "freebsd")
        ))]
        {
            let load = |name: &str| {
                let Ok(name) = std::ffi::CString::new(name) else {
                    return std::ptr::null();
                };
                // SAFETY: contract of the API.
                unsafe { get(name.as_ptr(), user) }
            };
            // SAFETY: contract of the API.
            let gpu = unsafe { Gpu::from_opengl(load) }.map_err(|e| e.to_string())?;
            Ok(Box::into_raw(Box::new(VekaGpu { gpu })))
        }
        #[cfg(not(all(
            feature = "opengl",
            any(windows, target_os = "linux", target_os = "android", target_os = "freebsd")
        )))]
        {
            let _ = (get, user);
            Err("veka_gpu_from_opengl: link the library of the veka/opengl plugin (Windows, Linux); on macOS use Metal or the pixel fallback".into())
        }
    })
}

/// Where `veka_host_render` draws: a texture of the host, on the GPU the host was made with.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaHostTarget {
    /// Vulkan: the `VkImage` (in `COLOR_ATTACHMENT_OPTIMAL` layout, left so). D3D12: the NT shared
    /// handle of a texture made with `ALLOW_RENDER_TARGET`. Metal: the `id<MTLTexture>` (usage
    /// `RenderTarget`). OpenGL: the texture name (`GL_TEXTURE_2D`, color-renderable, storage allocated).
    pub handle: u64,
    pub width: u32,
    pub height: u32,
    pub format: VekaTextureFormat,
    /// `true`: Veka draws over what the texture holds (the interface over the game), on every call.
    /// `false`: Veka clears it first, and does not draw at all at rest.
    pub keep: bool,
}

/// Advances the animations to `now` (the host's time, in seconds) and draws into the host's texture.
/// Returns 1 if Veka drew, 0 if not (`keep` false and nothing changed), -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_render(
    host: *mut VekaHost,
    now: f64,
    target: *const VekaHostTarget,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let t = unsafe { target.as_ref() }.ok_or("NULL VekaHostTarget")?;
        let vh = unsafe { host.as_mut() }.ok_or("NULL host")?;
        let key = (t.handle, t.width, t.height, t.format);
        if vh.target.as_ref().is_none_or(|(k, _)| *k != key) {
            // SAFETY: contract of the API.
            let texture = unsafe { target_texture(&vh.host, t) }?;
            vh.target = Some((key, texture));
        }
        let (_, texture) = vh.target.as_ref().expect("target");
        let texture = texture.clone();
        let drew = vh.host.render(now, &texture, t.keep);
        crate::host_windows::dispatch(host);
        dispatch_commands(host);
        Ok(i32::from(drew))
    })
}

/// A texture of the host shown by Veka (a game viewport, a sprite atlas). Opaque; free it with
/// `veka_texture_free`, before its host.
pub struct VekaTexture {
    host: *mut VekaHost,
    pub(crate) image: veka_ui::ImageData,
    _texture: veka_app::host::Texture,
}

/// Makes a texture of the host (Vulkan: a `VkImage` in `SHADER_READ_ONLY_OPTIMAL` layout, made with
/// `SAMPLED`; D3D12: the NT shared handle of a texture; Metal: an `id<MTLTexture>` with `ShaderRead`;
/// OpenGL: a texture name, `GL_TEXTURE_2D`) known to `host`, without copy. The host keeps
/// it alive until `veka_texture_free`. NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_texture_from_native(
    host: *mut VekaHost,
    handle: u64,
    width: u32,
    height: u32,
    format: VekaTextureFormat,
) -> *mut VekaTexture {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let vh = unsafe { host.as_mut() }.ok_or("NULL host")?;
        let texture = unsafe {
            vh.host.gpu().texture_from_native(
                handle,
                width,
                height,
                format.host(),
                veka_app::host::HostTextureUse::Sampled,
            )
        }
        .map_err(|e| e.to_string())?;
        let image = vh.host.add_texture(&texture);
        Ok(Box::into_raw(Box::new(VekaTexture {
            host,
            image,
            _texture: texture,
        })))
    })
}

/// An image view that shows the host's texture. Same modifiers as other images (`"resizable"`,
/// `"aspectRatio"`…).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_texture(texture: *const VekaTexture) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let t = unsafe { texture.as_ref() }.ok_or("NULL texture")?;
        Ok(boxed(veka_ui::views::Image(t.image.clone())))
    })
}

/// A part of the host's texture, in texture coordinates from 0 to 1 (a sprite of an atlas). `u0 > u1`
/// or `v0 > v1` flips it (OpenGL renders are upside down).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_texture_region(
    texture: *const VekaTexture,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let t = unsafe { texture.as_ref() }.ok_or("NULL texture")?;
        Ok(boxed(
            veka_ui::views::Image(t.image.clone()).image_region(u0, v0, u1, v1),
        ))
    })
}

/// How an image's pixels are sampled when it is drawn at another size.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFilter {
    /// Smoothed (bilinear): the default.
    Linear,
    /// Sharp pixels.
    Nearest,
    /// Smoothed when the image is drawn smaller than its pixels, sharp at 100 % or more.
    Auto,
}

/// Sets how `element` (an image: `veka_image_texture`, `veka_image_texture_region` or any other) samples
/// its pixels, like `sf::Texture::setSmooth`: `VEKA_FILTER_NEAREST` for sharp pixels, `VEKA_FILTER_AUTO`
/// for smooth when reduced and sharp at 100 % or more. Takes `element` and gives it back (`"interpolation"`
/// with `veka_modifier` does the same).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_texture_filter(
    element: *mut VekaElement,
    filter: VekaFilter,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let filter = match filter {
            VekaFilter::Linear => veka_ui::views::ImageFilter::Linear,
            VekaFilter::Nearest => veka_ui::views::ImageFilter::Nearest,
            VekaFilter::Auto => veka_ui::views::ImageFilter::Auto,
        };
        Ok(boxed(e.interpolation(filter)))
    })
}

/// The host changed what the texture holds (a game viewport, each frame): Veka draws again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_texture_changed(texture: *const VekaTexture) {
    // SAFETY: contract of the API: the texture and its host are alive.
    if let Some(t) = unsafe { texture.as_ref() }
        && let Some(h) = unsafe { t.host.as_mut() }
    {
        h.host.texture_changed();
    }
}

/// Forgets the host's texture (the views showing it draw nothing). Only Veka's handle is freed: the
/// texture stays the host's. Call it before `veka_host_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_texture_free(texture: *mut VekaTexture) {
    if texture.is_null() {
        return;
    }
    // SAFETY: contract of the API.
    let t = unsafe { Box::from_raw(texture) };
    if let Some(h) = unsafe { t.host.as_mut() } {
        h.host.remove_texture(&t.image);
    }
}
