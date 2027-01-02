//! The application and its windows.

use std::ffi::{c_char, c_void};

use veka_app::App;
use veka_platform::{Chrome, Size, SystemBackdrop, WindowDesc, WindowLevel};
use veka_ui::Element;
use veka_ui::schema::Params;

use crate::{VekaContext, VekaElement, build, context, guard, set_error, string, take};

/// Une application. Opaque.
pub struct VekaApp {
    pub(crate) app: App,
}

/// Declares the states of the window (called again before each `body`).
pub type VekaSetupFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;

/// Builds the content of the window. The element returned is consumed by Veka.
pub type VekaBodyFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement>;

/// The view of a C window: `setup` then `body`, called again when a state changes.
pub(crate) fn window_view(
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> impl Fn() -> Element + 'static {
    move || {
        // SAFETY: functions and `user` come from C, valid as long as the application runs.
        unsafe {
            if let Some(setup) = setup {
                setup(context(), user);
            }
            let element = match body {
                Some(body) => body(context(), user),
                None => std::ptr::null_mut(),
            };
            take(element).unwrap_or_else(|_| {
                set_error("body returned NULL (see the error before)");
                build("VStack", Params::new(), vec![]).expect("pile vide")
            })
        }
    }
}

/// Creates an empty application.
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_new() -> *mut VekaApp {
    guard(std::ptr::null_mut(), || {
        // The views of plugins work in the app's `.vk` files.
        crate::install_plugin_views();
        Ok(Box::into_raw(Box::new(VekaApp { app: App::new() })))
    })
}

/// Adds a window of `width` × `height` points. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_window(
    app: *mut VekaApp,
    title: *const c_char,
    width: f32,
    height: f32,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("application NULL".into());
        }
        if body.is_none() {
            return Err("veka_app_add_window: NULL body".into());
        }
        // SAFETY: contract of the API.
        let title = unsafe { string(title, "title") }?;
        let app = unsafe { &mut *app };
        let desc = WindowDesc::new(title).size(Size::new(width, height));
        app.app = std::mem::take(&mut app.app).window_with(desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Decoration of a window.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaChrome {
    /// Title bar and buttons of the system.
    System,
    /// System title bar hidden (macOS keeps its traffic lights).
    Hidden,
    /// No decoration from the system: Veka draws everything.
    Custom,
}

/// All the settings of a window.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWindowDesc {
    pub title: *const c_char,
    /// Size of the content, in points.
    pub width: f32,
    pub height: f32,
    /// Taille minimale (0 : aucune).
    pub min_width: f32,
    pub min_height: f32,
    pub resizable: bool,
    pub chrome: VekaChrome,
    /// `VEKA_CHROME_CUSTOM` : fond transparent.
    pub transparent: bool,
    /// `VEKA_CHROME_CUSTOM`: shadow of the system.
    pub shadow: bool,
    /// `VEKA_CHROME_CUSTOM`: radius of the corners, in points.
    pub corner_radius: f32,
    /// Width of the resize borders, in points (0: 6 points).
    pub resize_margin: f32,
    /// System material behind the content (Mica, Acrylic, macOS vibrancy).
    pub backdrop: VekaSystemBackdrop,
}

/// System material behind the content of a window: Windows 11 (Mica, Mica Alt, Acrylic) and macOS (window
/// background, sidebar, HUD). Veka draws over it, on a transparent background.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSystemBackdrop {
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

/// Default settings: 480 × 320, resizable, decoration of the system.
#[unsafe(no_mangle)]
pub extern "C" fn veka_window_desc_default(title: *const c_char) -> VekaWindowDesc {
    VekaWindowDesc {
        title,
        width: 480.0,
        height: 320.0,
        min_width: 0.0,
        min_height: 0.0,
        resizable: true,
        chrome: VekaChrome::System,
        transparent: false,
        shadow: true,
        corner_radius: 8.0,
        resize_margin: 6.0,
        backdrop: VekaSystemBackdrop::None,
    }
}

/// Adds a window with all its settings. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_window_ex(
    app: *mut VekaApp,
    desc: *const VekaWindowDesc,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() || desc.is_null() {
            return Err("NULL app or settings".into());
        }
        if body.is_none() {
            return Err("veka_app_add_window_ex: NULL body".into());
        }
        // SAFETY: contract of the API.
        let (app, d) = unsafe { (&mut *app, *desc) };
        let desc = unsafe { window_desc(&d) }?;
        app.app = std::mem::take(&mut app.app).window_with(desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// The Rust settings of a C window.
pub(crate) unsafe fn window_desc(d: &VekaWindowDesc) -> Result<WindowDesc, String> {
    {
        // SAFETY: contract of the API.
        let title = unsafe { string(d.title, "titre") }?;
        let mut desc = WindowDesc::new(title)
            .size(Size::new(d.width, d.height))
            .resizable(d.resizable)
            .chrome(match d.chrome {
                VekaChrome::System => Chrome::System,
                VekaChrome::Hidden => Chrome::Hidden,
                VekaChrome::Custom => Chrome::Custom {
                    transparent: d.transparent,
                    shadow: d.shadow,
                    corner_radius: d.corner_radius,
                },
            });
        if d.min_width > 0.0 || d.min_height > 0.0 {
            desc = desc.min_size(Size::new(d.min_width, d.min_height));
        }
        if d.resize_margin > 0.0 {
            desc = desc.resize_margin(d.resize_margin);
        }
        desc = desc.backdrop(match d.backdrop {
            VekaSystemBackdrop::None => SystemBackdrop::None,
            VekaSystemBackdrop::Mica => SystemBackdrop::Mica,
            VekaSystemBackdrop::MicaAlt => SystemBackdrop::MicaAlt,
            VekaSystemBackdrop::Acrylic => SystemBackdrop::Acrylic,
        });
        Ok(desc)
    }
}

/// Declares a window without opening it, under the name `id` (as SwiftUI's `Window(id:)`). It opens with
/// `veka_open_window(id)`, and comes to the front if it is open already. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_window_group(
    app: *mut VekaApp,
    id: *const c_char,
    desc: *const VekaWindowDesc,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() || desc.is_null() {
            return Err("NULL app or settings".into());
        }
        if body.is_none() {
            return Err("veka_app_window_group: NULL body".into());
        }
        // SAFETY: contract of the API.
        let (app, d) = unsafe { (&mut *app, *desc) };
        let id = unsafe { string(id, "name of the window") }?;
        let desc = unsafe { window_desc(&d) }?;
        app.app = std::mem::take(&mut app.app).window_group(id, desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Skips a rule of the Veka Guidelines (`"VG-SPACING-01"`, UTF-8, copied) in Veka Design Check, which
/// runs in debug builds of Veka and prints its warnings in the console. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_design_allow(app: *mut VekaApp, rule: *const c_char) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_design_allow: NULL application".into());
        }
        // SAFETY: the API's contract.
        let (app, rule) = unsafe { (&mut *app, string(rule, "veka_app_design_allow")?) };
        app.app = std::mem::take(&mut app.app).design_allow([rule]);
        Ok(0)
    })
}

/// Declares the settings window of the app, as SwiftUI's `Settings` scene: the « Settings… » command
/// (Command or Ctrl + comma) opens it, and `veka_open_window("settings")` too. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_settings(
    app: *mut VekaApp,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_settings: NULL application".into());
        }
        if body.is_none() {
            return Err("veka_app_settings: NULL body".into());
        }
        // SAFETY: the API's contract.
        let app = unsafe { &mut *app };
        app.app = std::mem::take(&mut app.app).settings(window_view(setup, body, user));
        Ok(0)
    })
}

/// Where a window stands among the windows of every app.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowLevel {
    /// Among the other windows: the one used last is in front.
    Normal,
    /// In front of the ordinary windows of every app: a dock, a bar, a palette.
    Floating,
    /// Behind the windows of every app, over the desktop.
    Desktop,
}

/// What makes a window a dock or a bar, next to its [`VekaWindowDesc`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaShellWindow {
    pub level: VekaWindowLevel,
    /// `false`: a click works in the window without taking the keyboard from the app in use.
    pub activates: bool,
    /// `false`: not in the taskbar nor in Alt+Tab.
    pub in_task_switcher: bool,
    /// `false`: it opens hidden, until `veka_show_window`.
    pub visible: bool,
    /// `true`: the content's top-left corner goes to `x`, `y`, in points from the main screen's.
    pub has_position: bool,
    pub x: f32,
    pub y: f32,
}

/// An ordinary window: `VEKA_WINDOW_LEVEL_NORMAL`, takes the keyboard, in the task switcher, visible, where
/// the system puts it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_shell_window_default() -> VekaShellWindow {
    VekaShellWindow {
        level: VekaWindowLevel::Normal,
        activates: true,
        in_task_switcher: true,
        visible: true,
        has_position: false,
        x: 0.0,
        y: 0.0,
    }
}

/// Adds a window opened at launch, as `veka_app_add_window_ex`, with a name and the settings of a dock or a
/// bar. `veka_set_window_frame`, `veka_hide_window`, `veka_show_window` and `veka_open_window` know it by
/// `id`. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_shell_window(
    app: *mut VekaApp,
    id: *const c_char,
    desc: *const VekaWindowDesc,
    shell: *const VekaShellWindow,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() || desc.is_null() || shell.is_null() {
            return Err("NULL app or settings".into());
        }
        if body.is_none() {
            return Err("veka_app_add_shell_window: NULL body".into());
        }
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "name of the window") }?;
        // SAFETY: contract of the API.
        let (app, d, s) = unsafe { (&mut *app, *desc, *shell) };
        let mut desc = unsafe { window_desc(&d) }?
            .id(id)
            .level(match s.level {
                VekaWindowLevel::Normal => WindowLevel::Normal,
                VekaWindowLevel::Floating => WindowLevel::Floating,
                VekaWindowLevel::Desktop => WindowLevel::Desktop,
            })
            .activates(s.activates)
            .in_task_switcher(s.in_task_switcher)
            .visible(s.visible);
        if s.has_position {
            desc = desc.position(veka_ui::Point::new(s.x, s.y));
        }
        app.app = std::mem::take(&mut app.app).window_with(desc, window_view(setup, body, user));
        Ok(0)
    })
}

/// Shows the window named `id` again after `veka_hide_window`, or opens it. Call it in an action. Returns 0,
/// or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_show_window(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "name of the window") }?;
        veka_ui::window::show_window(id);
        Ok(0)
    })
}

/// Hides the window named `id` without closing it: its views keep their states. Call it in an action.
/// Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hide_window(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "name of the window") }?;
        veka_ui::window::hide_window(id);
        Ok(0)
    })
}

/// Moves and sizes the content of the open window named `id`, in points from the main screen's top-left
/// corner. Call it in an action. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_window_frame(
    id: *const c_char,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "name of the window") }?;
        veka_ui::window::set_window_frame(id, veka_ui::Rect::new(x, y, width, height));
        Ok(0)
    })
}

/// Captures the screen behind the window named `id`, a transparent one, while it shows: its glass, its Abstract
/// Waves and its blurred materials bend it. Off by default. macOS asks the user for the permission to record the
/// screen (macOS 12.3 or later). On Windows, nothing is asked, but the window is missing from the screenshots and
/// from a shared screen. `veka_behind_window` needs none of this, when the app has the picture. Call it in an action
/// or once the window is open (`veka_on_appear`). Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_capture_behind_window(id: *const c_char, capture: bool) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "window name") }?;
        veka_ui::window::capture_behind_window(id, capture);
        Ok(0)
    })
}

/// A screen of the computer (`veka_screens`). Its rectangles are in points on the desktop, from the top-left
/// corner of the main screen, y down. On Windows, where each screen has its own scale, they are the pixels of
/// the desktop divided by the scale of this screen: place a window with `veka_set_window_frame_on`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaScreen {
    /// What the system calls it (`\\\\.\\DISPLAY1` on Windows, the number of the display on macOS), UTF-8, ended
    /// by 0.
    pub id: [c_char; 64],
    /// Its name for the user, UTF-8, ended by 0, cut if it is longer.
    pub name: [c_char; 128],
    /// The whole screen.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// What the system's own bars (taskbar, menu bar, Dock) leave free.
    pub work_x: f32,
    pub work_y: f32,
    pub work_width: f32,
    pub work_height: f32,
    /// Pixels per point.
    pub scale: f32,
    /// The main screen: the one of the taskbar, or of the menu bar.
    pub primary: bool,
}

/// `text` in a buffer of C, ended by 0, cut between two characters.
fn c_text<const N: usize>(text: &str) -> [c_char; N] {
    let mut out = [0; N];
    let end = (0..=text.len().min(N - 1))
        .rev()
        .find(|&i| text.is_char_boundary(i));
    for (o, b) in out.iter_mut().zip(text[..end.unwrap_or(0)].bytes()) {
        *o = b as c_char;
    }
    out
}

fn c_screen(s: &veka_ui::Screen) -> VekaScreen {
    VekaScreen {
        id: c_text(&s.id),
        name: c_text(&s.name),
        x: s.frame.x(),
        y: s.frame.y(),
        width: s.frame.width(),
        height: s.frame.height(),
        work_x: s.work_area.x(),
        work_y: s.work_area.y(),
        work_width: s.work_area.width(),
        work_height: s.work_area.height(),
        scale: s.scale,
        primary: s.primary,
    }
}

/// Writes the screens of the computer to `out`, the main one first, at most `capacity`, and gives how many
/// there are. `out` may be NULL to count them. Known once the app exists; a view that calls it is built again
/// when they change. On the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_screens(out: *mut VekaScreen, capacity: usize) -> usize {
    guard(0, || {
        let screens = veka_ui::window::screens();
        if !out.is_null() {
            for (i, s) in screens.iter().take(capacity).enumerate() {
                // SAFETY: contract of the API: `capacity` places at `out`.
                unsafe { out.add(i).write(c_screen(s)) };
            }
        }
        Ok(screens.len())
    })
}

/// What `veka_app_on_screens_change` calls.
pub type VekaScreensFn = Option<unsafe extern "C" fn(user: *mut c_void)>;

/// Calls `f(user)` when the screens change: one plugged in or unplugged, another resolution or scale, a
/// taskbar that moves. Read them with `veka_screens`. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_on_screens_change(
    app: *mut VekaApp,
    f: VekaScreensFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let app = unsafe { app.as_mut() }.ok_or("NULL app")?;
        let f = f.ok_or("NULL function")?;
        app.app = std::mem::take(&mut app.app).on_screens_change(move |_| {
            // SAFETY: the caller's function, with its own pointer.
            unsafe { f(user) }
        });
        Ok(0)
    })
}

/// Whether the windows open with the size and the place they were left with: yes by default for the ordinary
/// windows, and not for those of `veka_app_add_shell_window` with a position, another level or no keyboard. `false`:
/// none of them does. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_restore_windows(app: *mut VekaApp, restore: bool) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let app = unsafe { app.as_mut() }.ok_or("NULL app")?;
        app.app = std::mem::take(&mut app.app).restore_windows(restore);
        Ok(0)
    })
}

/// As `veka_set_window_frame`, onto the screen whose id is `screen` (`VekaScreen.id`): the frame is in the
/// coordinates of that screen's rectangle. Returns 0, or -1 if there is no such screen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_window_frame_on(
    id: *const c_char,
    screen: *const c_char,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let (id, screen) = unsafe { (string(id, "window name")?, string(screen, "screen id")?) };
        let screens = veka_ui::window::screens();
        let on = screens
            .iter()
            .find(|s| s.id == screen)
            .ok_or_else(|| format!("no screen `{screen}`"))?;
        veka_ui::window::set_window_frame_on(id, on, veka_ui::Rect::new(x, y, width, height));
        Ok(0)
    })
}

/// The system's handle of the open window named `id`: its `HWND` on Windows, its `NSView*` on macOS. For what
/// Veka does not do itself: an app bar, a thumbnail of DWM. NULL if it is not open, or off the main thread. The
/// window stays Veka's: do not destroy it, nor replace its procedure.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_window_native_handle(id: *const c_char) -> *mut c_void {
    guard(std::ptr::null_mut(), || {
        use veka_app::RawWindowHandle as H;
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "window name") }?;
        Ok(match veka_app::window_handle(id) {
            Some(H::Win32(h)) => h.hwnd.get() as *mut c_void,
            Some(H::AppKit(h)) => h.ns_view.as_ptr(),
            _ => std::ptr::null_mut(),
        })
    })
}

/// The GPU that draws the open window named `id`: the LUID of its adapter on Windows (`HighPart` in the high 32
/// bits), the `registryID` of its device on macOS. The textures of a live image must come from it. 0 if the
/// window is not open.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_window_gpu(id: *const c_char) -> u64 {
    guard(0, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "window name") }?;
        Ok(veka_app::window_gpu(id).unwrap_or(0))
    })
}

/// Opens the window declared under the name `id` (`veka_app_window_group`, or `window` of a `.vk`), or brings
/// it to the front if it is open already. To call in an action. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_open_window(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "name of the window") }?;
        veka_ui::window::open_window(id);
        Ok(0)
    })
}

/// Closes the window of the current view (SwiftUI's `dismissWindow()`). To call in an action.
#[unsafe(no_mangle)]
pub extern "C" fn veka_dismiss_window() {
    veka_ui::window::dismiss_window();
}

/// Closes the window declared under the name `id`, if it is open. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_dismiss_window_id(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "name of the window") }?;
        veka_ui::window::dismiss_window_id(id);
        Ok(0)
    })
}

/// Opens the windows and blocks until the last one closes. Frees `app`. Returns 0, or 1 on error (see
/// `veka_last_error`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_run(app: *mut VekaApp) -> i32 {
    guard(1, || {
        if app.is_null() {
            return Err("application NULL".into());
        }
        // SAFETY: contract of the API; the application is consumed.
        let app = unsafe { Box::from_raw(app) };
        app.app.run().map(|()| 0).map_err(|e| e.to_string())
    })
}

/// Frees an application that was not run.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_free(app: *mut VekaApp) {
    if !app.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { Box::from_raw(app) });
    }
}

/// Whether the app shows in the Dock (macOS).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaActivationPolicy {
    /// An ordinary app, in the Dock and the app switcher.
    Regular = 0,
    /// An app of the menu bar: no icon in the Dock, no menu bar of its own. Its windows still open.
    Accessory = 1,
}

/// Sets whether the app shows in the Dock, as `NSApplication.ActivationPolicy`. No effect outside macOS.
/// Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_activation_policy(app: *mut VekaApp, policy: VekaActivationPolicy) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_activation_policy: NULL application".into());
        }
        // SAFETY: the API's contract.
        let app = unsafe { &mut *app };
        let policy = match policy {
            VekaActivationPolicy::Regular => veka_app::ActivationPolicy::Regular,
            VekaActivationPolicy::Accessory => veka_app::ActivationPolicy::Accessory,
        };
        app.app = std::mem::take(&mut app.app).activation_policy(policy);
        Ok(0)
    })
}
