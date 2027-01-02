//! The Win32 implementation.
//!
//! Messages arrive in `wndproc`, sometimes nested (for example `CreateWindowExW` sends `WM_SIZE` while the
//! app is handling an event). So they go in a queue, which is emptied only if the app is not already handling
//! an event.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::rc::Rc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, Win32WindowHandle,
    WindowHandle,
};
use veka_platform::{
    Appearance, Chrome, Color, ColorScheme, DragData, DropOperation, DropOperations, Ime, Instant, Key,
    Modifiers, MouseButton, Platform, PlatformApp, PlatformContext, PlatformError, PlatformEvent,
    PlatformWindow, Point, Rect, RegionKind, Result, Screen, ScrollPhase, Size, SystemBackdrop, Vector,
    WindowAction, WindowControl, WindowDesc, WindowId, WindowInfo, WindowLevel, WindowRegion,
};
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMSBT_MAINWINDOW, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT,
    DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CombineRgn, CreateRectRgn, CreateSolidBrush, DeleteObject, FillRect, GetDC,
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RGN_OR,
    ReleaseDC, ScreenToClient, SetWindowRgn, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, RevokeDragDrop};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::Ime::ISC_SHOWUICOMPOSITIONWINDOW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, MAPVK_VK_TO_CHAR, MapVirtualKeyW, ReleaseCapture, SetCapture, TME_LEAVE, TME_NONCLIENT,
    TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
    VK_ESCAPE, VK_F1, VK_F24, VK_HOME, VK_INSERT, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_RWIN, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetMessageW, GetWindowLongW, GetWindowPlacement,
    GetWindowRect, HCURSOR, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTMAXBUTTON,
    HTNOWHERE, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_BOTTOM, HWND_TOP, IDC_ARROW, IsIconic,
    IsWindowVisible, IsZoomed, LoadCursorW, LoadIconW, MA_NOACTIVATE, MINMAXINFO, MSG, NCCALCSIZE_PARAMS,
    PostMessageW, PostQuitMessage, RegisterClassExW, SIZE_MAXIMIZED, SIZE_MINIMIZED, SM_CXFRAME,
    SM_CXMINTRACK, SM_CXPADDEDBORDER, SM_CYFRAME, SM_CYMINTRACK, SPI_GETCLIENTAREAANIMATION,
    SPI_GETHIGHCONTRAST, SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOW, SW_SHOWNA, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetCursor,
    SetForegroundWindow, SetWindowLongW, SetWindowPlacement, SetWindowPos, SetWindowTextW, ShowWindow,
    SystemParametersInfoW, TranslateMessage, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WINDOWPLACEMENT,
    WINDOWPOS, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_DWMCOLORIZATIONCOLORCHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_GETOBJECT,
    WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_KEYDOWN,
    WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_NCCALCSIZE, WM_NCCREATE, WM_NCHITTEST,
    WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_PAINT,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFOCUS, WM_SETTINGCHANGE, WM_SIZE, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_WINDOWPOSCHANGING, WM_XBUTTONDOWN, WM_XBUTTONUP, WNDCLASSEXW, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX,
    WS_OVERLAPPEDWINDOW, WS_THICKFRAME, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

const CLASS: PCWSTR = w!("VekaWindow");
const BASE_DPI: f32 = 96.0;

/// The Windows platform. `WindowsPlatform::new().run(app)` opens the loop.
#[derive(Debug, Default)]
pub struct WindowsPlatform;

impl WindowsPlatform {
    pub fn new() -> Self {
        Self
    }
}

/// What the `WndProc` must know about a window. Shared between the window and the table of the HWNDs.
#[derive(Debug)]
struct WinData {
    id: WindowId,
    hwnd: Cell<HWND>,
    hinstance: HINSTANCE,
    scale: Cell<f32>,
    pixels: Cell<(u32, u32)>,
    min_size: Option<Size>,
    tracking: Cell<bool>,
    buttons: Cell<u32>,
    regions: RefCell<Vec<WindowRegion>>,
    /// Without the system's decoration (`Chrome::Hidden` or `Chrome::Custom`).
    custom: bool,
    resizable: bool,
    resize_margin: f32,
    info: Cell<WindowInfo>,
    /// The pointer is over a button announced to the system (non-client area).
    nc_tracking: Cell<bool>,
    /// The mode that the app forces on the title bar (`None`: the system's).
    scheme: Cell<Option<ColorScheme>>,
    /// Transparent window (`Chrome::Custom { transparent: true }`).
    transparent: bool,
    /// The areas that take clicks (client pixels), the last region sent to the system.
    hit_area: RefCell<Option<Vec<[i32; 4]>>>,
    /// The first half of a character outside the basic plane (`WM_CHAR` comes in UTF-16).
    high_surrogate: Cell<u16>,
    /// The area of the edited text (points), for the IME's window. `None`: the IME is off.
    ime_area: Cell<Option<Rect>>,
    /// The styles it was made with, to turn a content frame into a window frame.
    style: WINDOW_STYLE,
    ex_style: WINDOW_EX_STYLE,
    level: WindowLevel,
    /// `WindowDesc::activates`.
    activates: bool,
    /// Where the window was before it took the whole screen. `None`: not in full screen.
    before_fullscreen: Cell<Option<BeforeFullscreen>>,
    /// How its corners are rounded out of the full screen.
    corners: DWM_WINDOW_CORNER_PREFERENCE,
    /// Screen readers: the window's UI Automation provider (AccessKit).
    access: RefCell<Option<accesskit_windows::Adapter>>,
    /// The cursor asked by [`set_cursor`], over the content. `None`: the arrow.
    cursor: Cell<Option<isize>>,
}

/// What [`set_fullscreen`] gives back to the window when it leaves the full screen.
#[derive(Clone, Copy, Debug)]
struct BeforeFullscreen {
    style: i32,
    placement: WINDOWPLACEMENT,
    maximized: bool,
}

/// A Win32 window opened by Veka.
#[derive(Debug)]
pub struct Win32Window {
    data: Rc<WinData>,
}

impl Win32Window {
    pub fn hwnd(&self) -> HWND {
        self.data.hwnd.get()
    }

    /// The areas sent by [`PlatformWindow::set_regions`] (used by `Chrome::Custom`).
    pub fn regions(&self) -> Vec<WindowRegion> {
        self.data.regions.borrow().clone()
    }
}

impl HasWindowHandle for Win32Window {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.hwnd().0 as isize).ok_or(HandleError::Unavailable)?;
        let mut handle = Win32WindowHandle::new(hwnd);
        handle.hinstance = NonZeroIsize::new(self.data.hinstance.0 as isize);
        // SAFETY: the window exists as long as this `Win32Window` does (it is removed before
        // `DestroyWindow`).
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

impl HasDisplayHandle for Win32Window {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

impl PlatformWindow for Win32Window {
    fn id(&self) -> WindowId {
        self.data.id
    }

    fn size(&self) -> Size {
        let (w, h) = self.data.pixels.get();
        let s = self.data.scale.get();
        Size::new(w as f32 / s, h as f32 / s)
    }

    fn pixel_size(&self) -> (u32, u32) {
        self.data.pixels.get()
    }

    fn scale(&self) -> f32 {
        self.data.scale.get()
    }

    fn set_title(&self, title: &str) {
        // SAFETY : HWND valide (voir `window_handle`).
        unsafe {
            let _ = SetWindowTextW(self.hwnd(), &HSTRING::from(title));
        }
    }

    fn request_redraw(&self) {
        invalidate(self.hwnd().0 as isize);
    }

    fn redraw_requester(&self) -> Box<dyn Fn() + 'static> {
        let hwnd = self.hwnd().0 as isize;
        Box::new(move || invalidate(hwnd))
    }

    fn set_regions(&self, regions: &[WindowRegion]) {
        *self.data.regions.borrow_mut() = regions.to_vec();
    }

    fn set_color_scheme(&self, scheme: Option<ColorScheme>) {
        self.data.scheme.set(scheme);
        let system = APPEARANCE.with(|a| a.get()).scheme;
        // SAFETY : HWND valide (voir `window_handle`).
        unsafe { apply_scheme(self.hwnd(), scheme.unwrap_or(system)) };
    }

    fn set_hit_area(&self, area: Option<&[Rect]>) {
        if !self.data.transparent {
            return;
        }
        let s = self.data.scale.get();
        let px: Option<Vec<[i32; 4]>> = area.map(|a| {
            a.iter()
                .map(|r| {
                    [
                        (r.x() * s).floor() as i32 - 1,
                        (r.y() * s).floor() as i32 - 1,
                        (r.max_x() * s).ceil() as i32 + 1,
                        (r.max_y() * s).ceil() as i32 + 1,
                    ]
                })
                .collect()
        });
        if *self.data.hit_area.borrow() == px {
            return;
        }
        // SAFETY: valid HWND; the created region belongs to the system after `SetWindowRgn`.
        unsafe { set_window_region(self.hwnd(), px.as_deref()) };
        *self.data.hit_area.borrow_mut() = px;
    }

    fn set_ime_area(&self, area: Option<Rect>) {
        self.data.ime_area.set(area);
        // SAFETY : HWND valide (voir `window_handle`).
        unsafe { crate::text::set_ime_area(self.hwnd(), area, self.data.scale.get()) };
    }

    fn start_drag(&self, items: Vec<DragData>, operations: DropOperations) -> bool {
        crate::drag::request(self.hwnd(), items, operations);
        true
    }

    fn position(&self) -> Option<Point> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY : HWND valide (voir `window_handle`).
        unsafe { ClientToScreen(self.hwnd(), &mut p) }.as_bool().then(|| {
            let s = self.data.scale.get();
            Point::new(p.x as f32 / s, p.y as f32 / s)
        })
    }

    fn set_frame(&self, frame: Rect) {
        let screens = crate::screens();
        // SAFETY: a valid HWND (see `window_handle`).
        let current = unsafe { crate::screen::id_of(self.hwnd()) };
        let scale = Screen::at(&screens, frame.center(), current.as_deref()).map(|s| s.scale);
        self.place(frame, scale.unwrap_or(self.data.scale.get()));
    }

    fn set_frame_on(&self, screen: &str, frame: Rect) {
        match crate::screens().iter().find(|s| s.id == screen) {
            Some(s) => self.place(frame, s.scale),
            None => self.set_frame(frame),
        }
    }

    fn set_visible(&self, visible: bool) {
        if visible {
            self.perform(WindowAction::Activate);
        } else {
            // SAFETY : HWND valide (voir `window_handle`).
            unsafe {
                let _ = ShowWindow(self.hwnd(), SW_HIDE);
            }
        }
    }

    fn screen(&self) -> Option<String> {
        // SAFETY: a valid HWND (see `window_handle`).
        unsafe { crate::screen::id_of(self.hwnd()) }
    }

    fn is_visible(&self) -> bool {
        // SAFETY : HWND valide (voir `window_handle`).
        unsafe { IsWindowVisible(self.hwnd()) }.as_bool()
    }

    fn info(&self) -> WindowInfo {
        self.data.info.get()
    }

    fn update_accessibility(&self, tree: &mut dyn FnMut() -> veka_platform::accesskit::TreeUpdate) {
        let events = self
            .data
            .access
            .borrow_mut()
            .as_mut()
            .and_then(|a| a.update_if_active(tree));
        if let Some(events) = events {
            events.raise();
        }
    }

    fn perform(&self, action: WindowAction) {
        let hwnd = self.hwnd();
        // SAFETY: valid HWND; these calls send messages handled by `wndproc`.
        unsafe {
            match action {
                WindowAction::Minimize => {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                }
                WindowAction::ToggleMaximize => {
                    // The button of a window in full screen gives it back its size.
                    if self.data.before_fullscreen.get().is_some() {
                        set_fullscreen(hwnd, &self.data, false);
                        return;
                    }
                    let cmd = if IsZoomed(hwnd).as_bool() {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    };
                    let _ = ShowWindow(hwnd, cmd);
                }
                WindowAction::Close => {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                WindowAction::ToggleFullscreen => {
                    set_fullscreen(hwnd, &self.data, self.data.before_fullscreen.get().is_none());
                }
                WindowAction::Activate => {
                    let activates = self.data.activates;
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, if activates { SW_RESTORE } else { SW_SHOWNOACTIVATE });
                    }
                    if !IsWindowVisible(hwnd).as_bool() {
                        show(hwnd, activates);
                    }
                    if activates {
                        let _ = SetForegroundWindow(hwnd);
                    } else {
                        // In front of the windows of its level (`WM_WINDOWPOSCHANGING` keeps the desktop's).
                        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                        let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, flags);
                    }
                }
            }
        }
    }
}

/// Covers the screen of the window with its content, without a frame (Windows then hides the taskbar), or puts
/// the window back as it was.
///
/// # Safety
/// `hwnd` must be the window of `data`.
unsafe fn set_fullscreen(hwnd: HWND, data: &WinData, on: bool) {
    // SAFETY: a valid HWND (contract), and pointers to local variables.
    unsafe {
        if on {
            if data.before_fullscreen.get().is_some() {
                return;
            }
            // A maximized window keeps the taskbar: it is restored first, and maximized again after.
            let maximized = IsZoomed(hwnd).as_bool();
            if maximized || IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let mut placement = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(hwnd, &mut placement).is_err() {
                return;
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            data.before_fullscreen.set(Some(BeforeFullscreen {
                style,
                placement,
                maximized,
            }));
            SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as i32));
            corners(hwnd, DWMWCP_DONOTROUND);
            cover_screen(hwnd);
        } else {
            let Some(before) = data.before_fullscreen.take() else {
                return;
            };
            // Hidden meanwhile, it stays hidden.
            let shown = GetWindowLongW(hwnd, GWL_STYLE) & WS_VISIBLE.0 as i32;
            SetWindowLongW(hwnd, GWL_STYLE, before.style & !(WS_VISIBLE.0 as i32) | shown);
            corners(hwnd, data.corners);
            let mut placement = before.placement;
            placement.showCmd = if shown == 0 { SW_HIDE } else { SW_SHOWNA }.0 as u32;
            let _ = SetWindowPlacement(hwnd, &placement);
            let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, flags);
            if before.maximized && shown != 0 {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
        }
        set_info(
            data,
            WindowInfo {
                fullscreen: on,
                ..data.info.get()
            },
        );
    }
}

/// Puts a window in full screen over the whole screen it is on.
///
/// # Safety
/// `hwnd` must be a valid window.
unsafe fn cover_screen(hwnd: HWND) {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a valid HWND (contract), and a pointer to a local variable.
    unsafe {
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            let r = info.rcMonitor;
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

/// Rounds the corners of the window, or not (Windows 11; no effect before).
///
/// # Safety
/// `hwnd` must be a valid window.
unsafe fn corners(hwnd: HWND, corners: DWM_WINDOW_CORNER_PREFERENCE) {
    // SAFETY: a valid HWND (contract), and a pointer to a local variable.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corners as *const _ as *const c_void,
            std::mem::size_of_val(&corners) as u32,
        );
    }
}

/// Shows a hidden window, as large as it was, with the keyboard or without taking it (`SW_SHOWNA`).
///
/// # Safety
/// `hwnd` must be a valid window.
unsafe fn show(hwnd: HWND, activates: bool) {
    // SAFETY: valid HWND (contract).
    unsafe {
        let _ = ShowWindow(hwnd, if activates { SW_SHOW } else { SW_SHOWNA });
    }
}

/// Asks for a `WM_PAINT`. Does nothing if the window no longer exists (the system checks the HWND).
fn invalidate(hwnd: isize) {
    // SAFETY: `InvalidateRect` accepts a stale HWND and simply returns a failure.
    unsafe {
        let _ = InvalidateRect(Some(HWND(hwnd as *mut c_void)), None, false);
    }
}

struct Ctx {
    hinstance: HINSTANCE,
    windows: HashMap<WindowId, Win32Window>,
    next_id: u64,
    frequency: i64,
    /// Before `inbox`, which gets its messages.
    presses: Option<crate::presses::Watch>,
    inbox: crate::messages::Inbox,
}

impl Win32Window {
    /// Moves and sizes the content to `frame`, in points of a screen whose scale is `scale`.
    fn place(&self, frame: Rect, scale: f32) {
        let d = &self.data;
        // SAFETY: a valid HWND (see `window_handle`).
        unsafe { set_fullscreen(self.hwnd(), d, false) };
        let dpi = (scale * BASE_DPI).round() as u32;
        let r = outer_rect(frame, d.style, d.ex_style, dpi, d.custom);
        // Going to a screen of another scale, the window takes the size Windows suggests (`WM_DPICHANGED`):
        // once it is there, the size asked for is given again.
        for _ in 0..2 {
            let before = d.scale.get();
            // SAFETY: a valid HWND (see `window_handle`).
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd(),
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            if d.scale.get() == before {
                break;
            }
        }
    }
}

impl PlatformContext for Ctx {
    fn screens(&self) -> Vec<Screen> {
        crate::screens()
    }

    fn watch_presses(&mut self, watch: bool) {
        if !watch {
            self.presses = None;
        } else if self.presses.is_none() {
            self.presses = crate::presses::Watch::start(self.inbox.hwnd())
                .inspect_err(|e| eprintln!("Veka: the clicks in other apps are unknown: {e}"))
                .ok();
        }
    }

    fn create_window(&mut self, desc: WindowDesc) -> Result<WindowId> {
        let custom = desc.chrome != Chrome::System;
        let id = WindowId(self.next_id);
        self.next_id += 1;
        let style = if desc.resizable {
            WS_OVERLAPPEDWINDOW
        } else {
            WS_OVERLAPPEDWINDOW & !(WS_THICKFRAME | WS_MAXIMIZEBOX)
        };
        // Transparent window: no GDI surface, the content comes from DirectComposition (wgpu).
        let mut ex_style = if desc.is_transparent() {
            WS_EX_NOREDIRECTIONBITMAP
        } else {
            WINDOW_EX_STYLE(0)
        };
        if desc.level == WindowLevel::Floating {
            ex_style |= WS_EX_TOPMOST;
        }
        if !desc.activates {
            ex_style |= WS_EX_NOACTIVATE;
        }
        // `WS_EX_NOACTIVATE` alone takes the window off the taskbar.
        if !desc.in_task_switcher {
            ex_style |= WS_EX_TOOLWINDOW;
        } else if !desc.activates {
            ex_style |= WS_EX_APPWINDOW;
        }
        // The scale of the screen it opens on.
        let there = desc.position.and_then(|p| {
            let content = Rect::new(p.x, p.y, desc.size.width, desc.size.height);
            let screens = crate::screens();
            Screen::at(&screens, content.center(), None).map(|s| (s.scale * BASE_DPI).round() as u32)
        });
        // SAFETY: a call without a pointer.
        let dpi = there.unwrap_or_else(|| unsafe { GetDpiForSystem() });
        let data = Rc::new(WinData {
            id,
            hwnd: Cell::new(HWND::default()),
            hinstance: self.hinstance,
            scale: Cell::new(dpi as f32 / BASE_DPI),
            pixels: Cell::new((0, 0)),
            min_size: desc.min_size,
            tracking: Cell::new(false),
            buttons: Cell::new(0),
            regions: RefCell::new(Vec::new()),
            scheme: Cell::new(None),
            transparent: desc.chrome.is_transparent(),
            hit_area: RefCell::new(None),
            high_surrogate: Cell::new(0),
            ime_area: Cell::new(None),
            custom,
            resizable: desc.resizable,
            resize_margin: desc.resize_margin,
            info: Cell::new(WindowInfo {
                resizable: desc.resizable,
                ..WindowInfo::default()
            }),
            nc_tracking: Cell::new(false),
            style,
            ex_style,
            level: desc.level,
            activates: desc.activates,
            before_fullscreen: Cell::new(None),
            corners: rounding(desc.chrome),
            access: RefCell::new(None),
            cursor: Cell::new(None),
        });
        let (w, h) = outer_size(desc.size, style, ex_style, dpi, custom);
        // The window's top-left corner that puts the content at `desc.position`.
        let (x, y) = match desc.position {
            Some(p) => {
                let content = Rect::new(p.x, p.y, desc.size.width, desc.size.height);
                let r = outer_rect(content, style, ex_style, dpi, custom);
                (r.left, r.top)
            }
            None => (CW_USEDEFAULT, CW_USEDEFAULT),
        };
        let owner = desc.owner.and_then(|o| self.windows.get(&o)).map(|w| w.hwnd());
        // SAFETY: `data` lives at least until the end of the call; `WM_NCCREATE` takes a reference to it.
        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                CLASS,
                &HSTRING::from(desc.title.as_str()),
                style,
                x,
                y,
                w,
                h,
                owner,
                None,
                Some(self.hinstance),
                Some(Rc::as_ptr(&data) as *const c_void),
            )
        }
        .map_err(|e| PlatformError::Os(e.message()))?;
        // Screen readers: before the window is shown (AccessKit sets UI Automation up first).
        *data.access.borrow_mut() = Some(accesskit_windows::Adapter::new(
            accesskit_windows::HWND(hwnd.0),
            false,
            crate::access::Actions {
                window: id,
                inbox: self.inbox.address(),
            },
        ));

        // The window may open on a screen whose scale is not the system's. SAFETY: HWND just created.
        unsafe {
            let real = GetDpiForWindow(hwnd);
            let real = if real == 0 { dpi } else { real };
            // Windows opens no window smaller than a title bar, and lets it shrink afterwards.
            if real != dpi || custom {
                data.scale.set(real as f32 / BASE_DPI);
                let (w, h) = outer_size(desc.size, style, ex_style, real, custom);
                let _ = SetWindowPos(hwnd, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            apply_scheme(hwnd, APPEARANCE.with(|a| a.get()).scheme);
            // No IME as long as no field has the focus.
            crate::text::set_ime_area(hwnd, None, 1.0);
            if custom {
                decorate(hwnd, desc.chrome);
            }
            if desc.backdrop != SystemBackdrop::None {
                system_backdrop(hwnd, desc.backdrop);
            }
            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_ok() {
                data.pixels
                    .set(((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32));
            }
            if desc.level == WindowLevel::Desktop {
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
            }
            if desc.visible {
                show(hwnd, desc.activates);
            }
            // The swap chain covers it with the first frame.
            if let Some(c) = desc.first_color {
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                let brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(
                    byte(c.r) | byte(c.g) << 8 | byte(c.b) << 16,
                ));
                let dc = GetDC(Some(hwnd));
                FillRect(dc, &rect, brush);
                ReleaseDC(Some(hwnd), dc);
                let _ = DeleteObject(brush.into());
            }
        }
        let d = data.clone();
        crate::drag::register(
            hwnd,
            id,
            Rc::new(move |pt| {
                let mut p = POINT { x: pt.x, y: pt.y };
                // SAFETY: the window lives while OLE calls its target (revoked at `WM_DESTROY`).
                unsafe {
                    let _ = ScreenToClient(d.hwnd.get(), &mut p);
                }
                let scale = d.scale.get();
                Point::new(p.x as f32 / scale, p.y as f32 / scale)
            }),
        );
        self.windows.insert(id, Win32Window { data });
        Ok(id)
    }

    fn window(&self, id: WindowId) -> &dyn PlatformWindow {
        self.windows.get(&id).expect("unknown window")
    }

    fn close_window(&mut self, id: WindowId) {
        if let Some(window) = self.windows.remove(&id) {
            // SAFETY: the HWND is still valid, without any reference left on the app's side.
            unsafe {
                let _ = DestroyWindow(window.hwnd());
            }
        }
    }

    fn now(&self) -> Instant {
        let mut counter = 0i64;
        // SAFETY: a pointer to a local variable.
        unsafe {
            let _ = QueryPerformanceCounter(&mut counter);
        }
        Instant::from_nanos((counter as i128 * 1_000_000_000 / self.frequency as i128) as u64)
    }

    fn exit(&mut self) {
        // SAFETY: a call without a pointer.
        unsafe { PostQuitMessage(0) };
    }

    fn appearance(&self) -> Appearance {
        APPEARANCE.with(|a| a.get())
    }

    fn locale(&self) -> Option<veka_platform::LocaleInfo> {
        Some(crate::locale::read_locale())
    }

    fn set_status_item(&mut self, item: Option<&veka_platform::StatusItem>) {
        crate::tray::set_status_item(item);
    }

    fn request_notification_authorization(&mut self, app_id: &str) -> bool {
        crate::notify::request_authorization(app_id)
    }

    fn post_notification(&mut self, app_id: &str, notification: &veka_platform::Notification) -> bool {
        crate::notify::post(app_id, notification, self.inbox.address())
    }

    fn post_event(&mut self, event: PlatformEvent) {
        // The loop that gave the event being handled takes it next.
        push(event);
    }

    fn set_drop_operation(&mut self, operation: Option<DropOperation>) {
        crate::drag::set_answer(operation);
    }

    fn waker(&self) -> Option<veka_platform::Waker> {
        let inbox = self.inbox.address();
        Some(std::sync::Arc::new(move || inbox.post(crate::messages::WAKE)))
    }
}

/// How Windows rounds the corners of a window with this frame.
fn rounding(chrome: Chrome) -> DWM_WINDOW_CORNER_PREFERENCE {
    let radius = match chrome {
        Chrome::Custom { corner_radius, .. } => corner_radius,
        Chrome::System => return DWMWCP_DEFAULT,
        _ => 8.0,
    };
    // Windows 11 has only two radii: small (about 4 px) or normal (about 8 px).
    if radius <= 0.0 {
        DWMWCP_DONOTROUND
    } else if radius < 6.0 {
        DWMWCP_ROUNDSMALL
    } else {
        DWMWCP_ROUND
    }
}

/// The shadow and corners asked of DWM for a window without decoration, then the frame is computed again.
///
/// # Safety
///
/// `hwnd` must be a valid window.
unsafe fn decorate(hwnd: HWND, chrome: Chrome) {
    let shadow = !matches!(chrome, Chrome::Custom { shadow: false, .. });
    // A margin of one pixel is enough for DWM to draw the shadow; Veka covers that pixel.
    let margins = MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: i32::from(shadow),
        cyBottomHeight: 0,
    };
    let rounding = rounding(chrome);
    // SAFETY: valid HWND (contract) and pointers to local variables.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        // Fails without consequence on Windows 10 (square corners).
        corners(hwnd, rounding);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// DWM's material under the whole content (Windows 11 22H2 and later; no effect before).
///
/// # Safety
/// `hwnd` must be a valid window.
unsafe fn system_backdrop(hwnd: HWND, backdrop: SystemBackdrop) {
    let kind = match backdrop {
        SystemBackdrop::Mica => DWMSBT_MAINWINDOW,
        SystemBackdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
        SystemBackdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
        _ => return,
    };
    // The frame extended to the whole content: DWM draws the material in it, and Veka lets it show where it
    // draws something transparent.
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    // SAFETY: valid HWND (contract) and pointers to local variables.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &kind as *const _ as *const c_void,
            std::mem::size_of_val(&kind) as u32,
        );
    }
}

/// The outer size (borders included) for a content of `size` points. Without the system's decoration
/// (`custom`), the window is only its content.
fn outer_size(
    size: Size,
    style: WINDOW_STYLE,
    ex_style: WINDOW_EX_STYLE,
    dpi: u32,
    custom: bool,
) -> (i32, i32) {
    let scale = dpi as f32 / BASE_DPI;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: (size.width * scale).round() as i32,
        bottom: (size.height * scale).round() as i32,
    };
    if custom {
        return (rect.right, rect.bottom);
    }
    // SAFETY: a pointer to a local variable.
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rect, style, false, ex_style, dpi);
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}

/// The window rectangle (pixels on the screen) whose content is `content` (points on the screen).
fn outer_rect(content: Rect, style: WINDOW_STYLE, ex_style: WINDOW_EX_STYLE, dpi: u32, custom: bool) -> RECT {
    let scale = dpi as f32 / BASE_DPI;
    let mut rect = RECT {
        left: (content.x() * scale).round() as i32,
        top: (content.y() * scale).round() as i32,
        right: (content.max_x() * scale).round() as i32,
        bottom: (content.max_y() * scale).round() as i32,
    };
    if !custom {
        // SAFETY: a pointer to a local variable.
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut rect, style, false, ex_style, dpi);
        }
    }
    rect
}

struct Runner {
    app: Box<dyn PlatformApp>,
    ctx: Ctx,
}

thread_local! {
    static RUNNER: RefCell<Option<Runner>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<PlatformEvent>> = const { RefCell::new(VecDeque::new()) };
    static BY_HWND: RefCell<HashMap<isize, Rc<WinData>>> = RefCell::new(HashMap::new());
    static APPEARANCE: Cell<Appearance> = Cell::new(Appearance::default());
    /// The screens last given to the app by an event.
    static SCREENS: RefCell<Vec<Screen>> = const { RefCell::new(Vec::new()) };
}

/// Reads a DWORD of `HKEY_CURRENT_USER`.
pub(crate) fn read_dword(key: PCWSTR, value: PCWSTR) -> Option<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: a local buffer of the right size.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    err.is_ok().then_some(data)
}

/// Light or dark mode (Settings > Personalization > Colors) and accent color.
fn read_appearance() -> Appearance {
    let light = read_dword(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("AppsUseLightTheme"),
    );
    let scheme = match light {
        Some(0) => ColorScheme::Dark,
        _ => ColorScheme::Light,
    };
    // 0xAABBGGRR.
    let accent = read_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).map(|v| {
        Color::rgb(
            (v & 0xFF) as f32 / 255.0,
            ((v >> 8) & 0xFF) as f32 / 255.0,
            ((v >> 16) & 0xFF) as f32 / 255.0,
        )
    });
    // Animation effects: off = reduce motion.
    let mut animations = windows::core::BOOL(1);
    // SAFETY: `animations` is a BOOL valid during the call.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut animations as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let reduce_motion = ok.is_ok() && !animations.as_bool();
    // Transparency effects: 0 = off.
    let reduce_transparency = read_dword(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("EnableTransparency"),
    ) == Some(0);
    // A high contrast theme.
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    let mut contrast = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `contrast` is a valid HIGHCONTRASTW with its size during the call.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some(&mut contrast as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let increase_contrast = ok.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON);
    Appearance {
        scheme,
        accent,
        reduce_motion,
        reduce_transparency,
        increase_contrast,
        differentiate_without_color: false,
    }
}

/// Transparent window: the region of the window becomes the union of the drawn areas (client pixels). Outside
/// the region, the system sends clicks to the windows below, whatever their app; nothing is drawn there
/// anyway. `None`: the whole window.
///
/// # Safety
///
/// `hwnd` must be a valid window.
unsafe fn set_window_region(hwnd: HWND, area: Option<&[[i32; 4]]>) {
    // SAFETY: guaranteed by the caller; the intermediate regions are freed, the last one is given to the
    // system.
    unsafe {
        let Some(area) = area else {
            let _ = SetWindowRgn(hwnd, None, true);
            return;
        };
        // The client may be offset in the window (the region's coordinates: the window).
        let mut win = RECT::default();
        let _ = GetWindowRect(hwnd, &mut win);
        let mut origin = POINT::default();
        let _ = ClientToScreen(hwnd, &mut origin);
        let (dx, dy) = (origin.x - win.left, origin.y - win.top);
        let rgn = CreateRectRgn(0, 0, 0, 0);
        for r in area {
            let part = CreateRectRgn(r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy);
            CombineRgn(Some(rgn), Some(rgn), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
        }
        if SetWindowRgn(hwnd, Some(rgn), true) == 0 {
            let _ = DeleteObject(rgn.into());
        }
    }
}

/// The system's title bar dark or light, as the apps.
///
/// # Safety
///
/// `hwnd` must be a valid window.
unsafe fn apply_scheme(hwnd: HWND, scheme: ColorScheme) {
    let dark: i32 = (scheme == ColorScheme::Dark) as i32;
    // SAFETY: guaranteed by the caller; fails harmlessly before Windows 10 20H1.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Reads the system's appearance again; tells the app and the windows if it changed.
fn refresh_appearance() {
    let now = read_appearance();
    if APPEARANCE.with(|a| a.replace(now)) != now {
        BY_HWND.with(|m| {
            for data in m.borrow().values() {
                // SAFETY: the HWNDs of the table are alive (removed at WM_DESTROY).
                unsafe { apply_scheme(data.hwnd.get(), data.scheme.get().unwrap_or(now.scheme)) };
            }
        });
        push(PlatformEvent::AppearanceChanged { appearance: now });
    }
}

/// Tells the app the screens, if they changed.
fn refresh_screens() {
    let now = crate::screens();
    if SCREENS.with(|s| s.replace(now.clone())) != now {
        push(PlatformEvent::ScreensChanged { screens: now });
    }
}

/// A window of this thread (to own the clipboard), if there is one.
pub(crate) fn any_hwnd() -> Option<HWND> {
    BY_HWND.with(|m| m.borrow().keys().next().map(|&h| HWND(h as *mut c_void)))
}

pub(crate) fn push(event: PlatformEvent) {
    QUEUE.with(|q| q.borrow_mut().push_back(event));
}

/// Gives the waiting events to the app, unless it is already handling one.
pub(crate) fn pump() {
    RUNNER.with(|runner| {
        let Ok(mut guard) = runner.try_borrow_mut() else {
            return;
        };
        let Some(runner) = guard.as_mut() else { return };
        while let Some(event) = QUEUE.with(|q| q.borrow_mut().pop_front()) {
            runner.app.event(&mut runner.ctx, event);
        }
    });
}

/// Carries out a drag asked during the events, then tells the window that the press is over (OLE took
/// the button release).
fn drag_out() {
    let Some((hwnd, operation)) = crate::drag::run_pending() else {
        return;
    };
    let data = BY_HWND.with(|m| m.borrow().get(&(hwnd.0 as isize)).cloned());
    if let Some(data) = data {
        data.buttons.set(0);
        // SAFETY: no pointer.
        unsafe {
            let _ = ReleaseCapture();
        }
        push(PlatformEvent::PointerLeft { window: data.id });
        push(PlatformEvent::DragEnded {
            window: data.id,
            operation,
        });
        pump();
    }
}

impl Platform for WindowsPlatform {
    fn run(self, app: Box<dyn PlatformApp>) -> Result<()> {
        let os = |e: windows::core::Error| PlatformError::Os(e.message());
        // SAFETY: Win32 calls with local structures filled correctly.
        unsafe {
            // May fail if the executable's manifest already chose: its choice is kept.
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            // OLE: drag and drop with the other apps (a single-threaded apartment, as the dialogs use).
            let _ = OleInitialize(None);
            let hinstance: HINSTANCE = GetModuleHandleW(None).map_err(os)?.into();
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: hinstance,
                hCursor: LoadCursorW(None, IDC_ARROW).map_err(os)?,
                // The executable's icon (resource 1, as `winresource` names it) in the taskbar and
                // Alt+Tab, the default icon when it has none.
                hIcon: LoadIconW(Some(hinstance), PCWSTR(1 as _)).unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassExW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(os(windows::core::Error::from_thread()));
            }
            let mut frequency = 0i64;
            QueryPerformanceFrequency(&mut frequency).map_err(os)?;

            let ctx = Ctx {
                hinstance,
                windows: HashMap::new(),
                next_id: 1,
                frequency: frequency.max(1),
                presses: None,
                inbox: crate::messages::Inbox::open(hinstance)?,
            };
            APPEARANCE.with(|a| a.set(read_appearance()));
            RUNNER.with(|r| *r.borrow_mut() = Some(Runner { app, ctx }));
            push(PlatformEvent::Resumed);
            pump();

            let mut msg = MSG::default();
            loop {
                let got = GetMessageW(&mut msg, None, 0, 0);
                if got.0 == 0 || got.0 == -1 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                pump();
                drag_out();
            }

            // The end: what is still open is closed.
            let runner = RUNNER.with(|r| r.borrow_mut().take());
            if let Some(Runner { app, mut ctx }) = runner {
                // The app first: its renderers still use the windows.
                drop(app);
                let ids: Vec<WindowId> = ctx.windows.keys().copied().collect();
                for id in ids {
                    ctx.close_window(id);
                }
            }
            QUEUE.with(|q| q.borrow_mut().clear());
        }
        Ok(())
    }
}

/// A notch of the wheel (`WHEEL_DELTA`).
const WHEEL_DELTA: f32 = 120.0;
/// `MK_SHIFT` in the `wParam` of `WM_MOUSEWHEEL`.
const MK_SHIFT_BIT: usize = 0x0004;
const MK_CONTROL_BIT: usize = 0x0008;
/// A line, in points, for the wheel.
const LINE: f32 = 20.0;

/// Lines per notch of the wheel (a Windows setting, 3 by default).
fn wheel_lines() -> f32 {
    wheel_setting(SPI_GETWHEELSCROLLLINES)
}

/// Characters per notch of the horizontal wheel (3 by default).
fn wheel_chars() -> f32 {
    wheel_setting(SPI_GETWHEELSCROLLCHARS)
}

fn wheel_setting(action: SYSTEM_PARAMETERS_INFO_ACTION) -> f32 {
    let mut n: u32 = 3;
    // SAFETY: `n` is a u32 valid during the call.
    let ok = unsafe {
        SystemParametersInfoW(
            action,
            0,
            Some(&mut n as *mut u32 as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    match n {
        // "One screen at a time": about a page.
        u32::MAX => 20.0,
        n if ok.is_ok() => n.clamp(1, 100) as f32,
        _ => 3.0,
    }
}

fn point(lparam: LPARAM, scale: f32) -> Point {
    let x = (lparam.0 & 0xffff) as u16 as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as f32;
    Point::new(x / scale, y / scale)
}

fn button_of(msg: u32, wparam: WPARAM) -> Option<(MouseButton, bool)> {
    Some(match msg {
        WM_LBUTTONDOWN => (MouseButton::Primary, true),
        WM_LBUTTONUP => (MouseButton::Primary, false),
        WM_RBUTTONDOWN => (MouseButton::Secondary, true),
        WM_RBUTTONUP => (MouseButton::Secondary, false),
        WM_MBUTTONDOWN => (MouseButton::Middle, true),
        WM_MBUTTONUP => (MouseButton::Middle, false),
        // The side buttons: 1 is Back, 2 is Forward.
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            let n = (wparam.0 >> 16) & 0xffff;
            (MouseButton::Other(n as _), msg == WM_XBUTTONDOWN)
        }
        _ => return None,
    })
}

/// The modifiers held during the current message.
fn modifiers() -> Modifiers {
    // SAFETY: GetKeyState reads the keyboard state of the thread, without a pointer.
    let down = |vk: VIRTUAL_KEY| unsafe { GetKeyState(vk.0 as i32) } < 0;
    let mut m = Modifiers::NONE;
    if down(VK_SHIFT) {
        m |= Modifiers::SHIFT;
    }
    if down(VK_CONTROL) {
        m |= Modifiers::CONTROL;
    }
    if down(VK_MENU) {
        m |= Modifiers::ALT;
    }
    if down(VK_LWIN) || down(VK_RWIN) {
        m |= Modifiers::META;
    }
    m
}

/// The cursor over the content of the window `hwnd` (an `HCURSOR`), as a web page asks; `None`: the arrow.
pub fn set_cursor(hwnd: isize, cursor: Option<isize>) {
    let Some(data) = BY_HWND.with(|m| m.borrow().get(&hwnd).cloned()) else {
        return;
    };
    if data.cursor.replace(cursor) != cursor {
        show_cursor(cursor);
    }
}

fn show_cursor(cursor: Option<isize>) {
    // SAFETY: a cursor of the system, or one the page keeps while it asks for it.
    unsafe {
        let cursor = match cursor {
            Some(c) => Some(HCURSOR(c as *mut c_void)),
            None => LoadCursorW(None, IDC_ARROW).ok(),
        };
        SetCursor(cursor);
    }
}

/// The turn of the wheel (120 per notch, to the right and up) behind the `delta` of a
/// [`PlatformEvent::Scroll`].
pub fn wheel_units(delta: Vector) -> (i32, i32) {
    let units = |points: f32, per_notch: f32| (points / (per_notch * LINE) * WHEEL_DELTA).round() as i32;
    (units(delta.x, wheel_chars()), units(-delta.y, wheel_lines()))
}

/// The modifiers held now.
pub fn held_modifiers() -> Modifiers {
    modifiers()
}

/// The logical key of a virtual key, according to the keyboard layout.
pub fn key_of(vk: VIRTUAL_KEY) -> Option<Key> {
    Some(match vk {
        VK_RETURN => Key::Enter,
        VK_TAB => Key::Tab,
        VK_ESCAPE => Key::Escape,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_INSERT => Key::Insert,
        VK_LEFT => Key::ArrowLeft,
        VK_RIGHT => Key::ArrowRight,
        VK_UP => Key::ArrowUp,
        VK_DOWN => Key::ArrowDown,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        v if (VK_F1.0..=VK_F24.0).contains(&v.0) => Key::F((v.0 - VK_F1.0 + 1) as u8),
        _ => {
            // The character of the key without Shift, in the active layout (bit 31: dead key). SAFETY:
            // MapVirtualKeyW takes no pointer.
            let c = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
            let c = char::from_u32(c).filter(|c| *c != '\0' && !c.is_control())?;
            Key::Character(c.to_lowercase().next().unwrap_or(c))
        }
    })
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY (the whole function): the system calls with a valid HWND and parameters that follow the
    // documentation of each message.
    unsafe {
        if msg == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            let ptr = create.lpCreateParams as *const WinData;
            if !ptr.is_null() {
                Rc::increment_strong_count(ptr);
                let data = Rc::from_raw(ptr);
                data.hwnd.set(hwnd);
                BY_HWND.with(|m| m.borrow_mut().insert(hwnd.0 as isize, data));
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let Some(data) = BY_HWND.with(|m| m.borrow().get(&(hwnd.0 as isize)).cloned()) else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        let window = data.id;
        let scale = data.scale.get();

        match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT && data.cursor.get().is_some() => {
                show_cursor(data.cursor.get());
                return LRESULT(1);
            }
            WM_GETOBJECT => {
                let result = data.access.borrow_mut().as_mut().and_then(|a| {
                    a.handle_wm_getobject(
                        accesskit_windows::WPARAM(wparam.0),
                        accesskit_windows::LPARAM(lparam.0),
                        &mut crate::access::Activation {
                            hwnd: hwnd.0 as isize,
                        },
                    )
                });
                // Outside the borrow: UI Automation may send `WM_GETOBJECT` again.
                return match result {
                    Some(r) => LRESULT(r.into().0),
                    None => DefWindowProcW(hwnd, msg, wparam, lparam),
                };
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let focused = msg == WM_SETFOCUS;
                let events = data
                    .access
                    .borrow_mut()
                    .as_mut()
                    .and_then(|a| a.update_window_focus_state(focused));
                if let Some(events) = events {
                    events.raise();
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
                refresh_appearance();
                // The free area changes with the taskbar.
                refresh_screens();
                pump();
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_DISPLAYCHANGE => {
                if data.before_fullscreen.get().is_some() {
                    cover_screen(hwnd);
                }
                refresh_screens();
                pump();
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_PAINT => {
                let _ = ValidateRect(Some(hwnd), None);
                push(PlatformEvent::RedrawRequested { window });
            }
            WM_SIZE => {
                let width = (lparam.0 & 0xffff) as u32;
                let height = ((lparam.0 >> 16) & 0xffff) as u32;
                data.pixels.set((width, height));
                if wparam.0 as u32 != SIZE_MINIMIZED {
                    let maximized = wparam.0 as u32 == SIZE_MAXIMIZED;
                    set_info(
                        &data,
                        WindowInfo {
                            maximized,
                            ..data.info.get()
                        },
                    );
                }
                let size = Size::new(width as f32 / scale, height as f32 / scale);
                push(PlatformEvent::WindowResized {
                    window,
                    size,
                    width,
                    height,
                });
            }
            WM_MOVE => {
                // The content's top-left corner on the screen, in pixels (signed: other screens).
                let x = (lparam.0 & 0xffff) as u16 as i16 as f32;
                let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as f32;
                push(PlatformEvent::WindowMoved {
                    window,
                    position: Point::new(x / scale, y / scale),
                });
            }
            WM_DPICHANGED => {
                let dpi = (wparam.0 & 0xffff) as u32;
                let scale = dpi as f32 / BASE_DPI;
                data.scale.set(scale);
                push(PlatformEvent::ScaleChanged { window, scale });
                refresh_screens();
                if data.before_fullscreen.get().is_some() {
                    cover_screen(hwnd);
                } else {
                    let r = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            WM_GETMINMAXINFO => {
                if let Some(min) = data.min_size {
                    let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
                    let ex_style = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
                    let dpi = (scale * BASE_DPI).round() as u32;
                    let (w, h) = outer_size(min, style, ex_style, dpi, data.custom);
                    let info = &mut *(lparam.0 as *mut MINMAXINFO);
                    info.ptMinTrackSize.x = w;
                    info.ptMinTrackSize.y = h;
                }
                return LRESULT(0);
            }
            // A click works without the window taking the keyboard.
            WM_MOUSEACTIVATE if !data.activates => return LRESULT(MA_NOACTIVATE as isize),
            // Whatever brings a window of the desktop to the front (a click, the system) leaves it behind.
            WM_WINDOWPOSCHANGING if data.level == WindowLevel::Desktop => {
                let pos = &mut *(lparam.0 as *mut WINDOWPOS);
                pos.hwndInsertAfter = HWND_BOTTOM;
                pos.flags &= !SWP_NOZORDER;
                if own_size(hwnd, &data, pos) {
                    return LRESULT(0);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_WINDOWPOSCHANGING if own_size(hwnd, &data, &mut *(lparam.0 as *mut WINDOWPOS)) => {
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                let active = (wparam.0 & 0xffff) as u32 != WA_INACTIVE;
                set_info(
                    &data,
                    WindowInfo {
                        active,
                        ..data.info.get()
                    },
                );
                pump();
                // The system gives the keyboard focus to the window.
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_NCCALCSIZE if data.custom && wparam.0 != 0 => {
                // No frame: the content fills the whole window. For a maximized window, Windows places it one
                // frame past the screen: the frame is taken off so that nothing is lost.
                if IsZoomed(hwnd).as_bool() {
                    let dpi = GetDpiForWindow(hwnd);
                    let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let fx = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + pad;
                    let fy = GetSystemMetricsForDpi(SM_CYFRAME, dpi) + pad;
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    let r = &mut params.rgrc[0];
                    r.left += fx;
                    r.right -= fx;
                    r.top += fy;
                    r.bottom -= fy;
                }
                return LRESULT(0);
            }
            WM_NCHITTEST if data.custom => {
                return LRESULT(hit_test(hwnd, &data, lparam) as isize);
            }
            WM_NCMOUSEMOVE if data.custom => {
                let position = client_point(hwnd, lparam, scale);
                if wparam.0 as u32 == HTMAXBUTTON && !data.nc_tracking.get() {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut track).is_ok() {
                        data.nc_tracking.set(true);
                    }
                }
                push(PlatformEvent::PointerMoved { window, position });
                pump();
                if wparam.0 as u32 == HTMAXBUTTON {
                    return LRESULT(0);
                }
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_NCMOUSELEAVE if data.custom => {
                data.nc_tracking.set(false);
                push(PlatformEvent::PointerLeft { window });
            }
            // The maximize button is announced to the system (Snap Layouts): its clicks arrive here.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK
                if data.custom && wparam.0 as u32 == HTMAXBUTTON =>
            {
                let position = client_point(hwnd, lparam, scale);
                let pressed = msg != WM_NCLBUTTONUP;
                push(PlatformEvent::PointerButton {
                    window,
                    position,
                    button: MouseButton::Primary,
                    pressed,
                    modifiers: modifiers(),
                });
            }
            WM_MOUSEMOVE => {
                if !data.tracking.get() {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut track).is_ok() {
                        data.tracking.set(true);
                    }
                }
                push(PlatformEvent::PointerMoved {
                    window,
                    position: point(lparam, scale),
                });
            }
            WM_MOUSELEAVE => {
                data.tracking.set(false);
                push(PlatformEvent::PointerLeft { window });
            }
            WM_CAPTURECHANGED => data.buttons.set(0),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let raw = ((wparam.0 >> 16) & 0xffff) as u16 as i16;
                let amount = raw as f32 / WHEEL_DELTA;
                // ⌃ + wheel, and a precision touchpad's pinch (sent as ⌃ + wheel): a pinch, 10 % per notch.
                let pinch = msg == WM_MOUSEWHEEL && (wparam.0 & MK_CONTROL_BIT) != 0;
                if pinch {
                    push(PlatformEvent::Magnify {
                        window,
                        position: client_point(hwnd, lparam, scale),
                        delta: amount * 0.1,
                        phase: ScrollPhase::Wheel,
                    });
                }
                let horizontal = msg == WM_MOUSEHWHEEL || (wparam.0 & MK_SHIFT_BIT) != 0;
                // A notch is worth 120: less comes from a precision touchpad (or a fine wheel).
                let notch = raw % 120 == 0;
                let delta = if horizontal {
                    // `WM_MOUSEHWHEEL`: positive to the right; Shift + wheel up: to the left.
                    let sign = if msg == WM_MOUSEHWHEEL { 1.0 } else { -1.0 };
                    Vector::new(sign * amount * wheel_chars() * LINE, 0.0)
                } else {
                    Vector::new(0.0, -amount * wheel_lines() * LINE)
                };
                if !pinch {
                    push(PlatformEvent::Scroll {
                        window,
                        position: client_point(hwnd, lparam, scale),
                        delta,
                        phase: if notch {
                            ScrollPhase::Wheel
                        } else {
                            ScrollPhase::Changed
                        },
                    });
                }
            }
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP => {
                let vk = VIRTUAL_KEY(wparam.0 as u16);
                // Once for a key held: bit 30, it was down already; bit 31, it goes up.
                let changes = (lparam.0 >> 30) & 1 == 0 || (lparam.0 >> 31) & 1 == 1;
                if changes && matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN) {
                    push(PlatformEvent::ModifiersChanged {
                        window,
                        modifiers: modifiers(),
                    });
                }
                if let Some(key) = key_of(vk) {
                    let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                    push(PlatformEvent::Key {
                        window,
                        key,
                        modifiers: modifiers(),
                        pressed,
                        // Bit 30: the key was already down.
                        repeat: pressed && (lparam.0 >> 30) & 1 == 1,
                    });
                }
                // Alt+F4, Alt+Space… are left to the system.
                if msg == WM_SYSKEYDOWN || msg == WM_SYSKEYUP {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }
            }
            WM_CHAR => {
                let unit = wparam.0 as u16;
                let ch = if (0xD800..0xDC00).contains(&unit) {
                    data.high_surrogate.set(unit);
                    None
                } else if (0xDC00..0xE000).contains(&unit) {
                    let high = data.high_surrogate.replace(0);
                    char::decode_utf16([high, unit]).next().and_then(|r| r.ok())
                } else {
                    char::from_u32(unit as u32)
                };
                if let Some(ch) = ch.filter(|c| !c.is_control()) {
                    push(PlatformEvent::Char { window, ch });
                }
            }
            // The IME writes in the field (underlined): no composition window of the system.
            WM_IME_SETCONTEXT => {
                let lparam = LPARAM(lparam.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            WM_IME_STARTCOMPOSITION => {
                if let Some(area) = data.ime_area.get() {
                    crate::text::place_ime(hwnd, area, scale);
                }
            }
            WM_IME_COMPOSITION => {
                for ime in crate::text::composition(hwnd, lparam.0 as u32) {
                    push(PlatformEvent::Ime { window, ime });
                }
            }
            WM_IME_ENDCOMPOSITION => push(PlatformEvent::Ime {
                window,
                ime: Ime::Preedit {
                    text: String::new(),
                    cursor: None,
                },
            }),
            WM_CLOSE => push(PlatformEvent::CloseRequested { window }),
            WM_DESTROY => {
                let _ = RevokeDragDrop(hwnd);
                BY_HWND.with(|m| m.borrow_mut().remove(&(hwnd.0 as isize)));
                push(PlatformEvent::WindowClosed { window });
            }
            _ => {
                let Some((button, pressed)) = button_of(msg, wparam) else {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                };
                // The mouse is kept during a press, to receive the release outside the window.
                if pressed {
                    if data.buttons.get() == 0 {
                        SetCapture(hwnd);
                    }
                    data.buttons.set(data.buttons.get() + 1);
                } else {
                    let left = data.buttons.get().saturating_sub(1);
                    data.buttons.set(left);
                    if left == 0 {
                        let _ = ReleaseCapture();
                    }
                }
                push(PlatformEvent::PointerButton {
                    window,
                    position: point(lparam, scale),
                    button,
                    pressed,
                    modifiers: modifiers(),
                });
            }
        }
        pump();
        LRESULT(0)
    }
}

/// Updates the state of the window and tells the app if it changed.
fn set_info(data: &WinData, info: WindowInfo) {
    if data.info.get() != info {
        data.info.set(info);
        push(PlatformEvent::WindowStateChanged {
            window: data.id,
            info,
        });
    }
}

/// The pointer's position (screen coordinates in `lparam`), in points in the window.
///
/// # Safety
///
/// `hwnd` must be a valid window.
unsafe fn client_point(hwnd: HWND, lparam: LPARAM, scale: f32) -> Point {
    let mut p = POINT {
        x: (lparam.0 & 0xffff) as u16 as i16 as i32,
        y: ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32,
    };
    // SAFETY: valid HWND (contract), local pointer.
    unsafe {
        let _ = ScreenToClient(hwnd, &mut p);
    }
    Point::new(p.x as f32 / scale, p.y as f32 / scale)
}

/// Whether `pos` makes a window without the system's decoration smaller than a title bar. `DefWindowProcW` would
/// refuse it: it must not see the message, and the smallest size of the window is then kept here.
///
/// # Safety
///
/// `hwnd` must be a valid window.
unsafe fn own_size(hwnd: HWND, data: &WinData, pos: &mut WINDOWPOS) -> bool {
    // SAFETY: the contract of the function.
    unsafe {
        let minimized = IsIconic(hwnd).as_bool() || pos.x <= -32000;
        if !data.custom || pos.flags.contains(SWP_NOSIZE) || minimized || IsZoomed(hwnd).as_bool() {
            return false;
        }
        let dpi = GetDpiForWindow(hwnd);
        let least = [SM_CXMINTRACK, SM_CYMINTRACK].map(|m| GetSystemMetricsForDpi(m, dpi));
        if pos.cx >= least[0] && pos.cy >= least[1] {
            return false;
        }
        if let Some(min) = data.min_size {
            let (w, h) = outer_size(min, data.style, data.ex_style, dpi, true);
            pos.cx = pos.cx.max(w);
            pos.cy = pos.cy.max(h);
        }
        true
    }
}

/// What the system must do at the given point: edges, drag, maximize button or content.
///
/// # Safety
///
/// `hwnd` must be a valid window.
unsafe fn hit_test(hwnd: HWND, data: &WinData, lparam: LPARAM) -> u32 {
    let scale = data.scale.get();
    // In full screen, the window neither moves nor resizes.
    if data.before_fullscreen.get().is_some() {
        return HTCLIENT;
    }
    // SAFETY: the contract of the function.
    let p = unsafe { client_point(hwnd, lparam, scale) };
    let (w, h) = data.pixels.get();
    let (w, h) = (w as f32 / scale, h as f32 / scale);
    // SAFETY : HWND valide.
    let zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    if data.resizable && !zoomed {
        let m = data.resize_margin;
        let (left, right) = (p.x < m, p.x >= w - m);
        let (top, bottom) = (p.y < m, p.y >= h - m);
        let ht = match (top, bottom, left, right) {
            (true, _, true, _) => HTTOPLEFT,
            (true, _, _, true) => HTTOPRIGHT,
            (_, true, true, _) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, ..) => HTTOP,
            (_, true, ..) => HTBOTTOM,
            (_, _, true, _) => HTLEFT,
            (_, _, _, true) => HTRIGHT,
            _ => HTNOWHERE,
        };
        if ht != HTNOWHERE {
            return ht;
        }
    }
    let regions = data.regions.borrow();
    for region in regions.iter().rev() {
        if region.rect.contains(p) {
            return match region.kind {
                RegionKind::Drag => HTCAPTION,
                RegionKind::Control(WindowControl::Maximize) if data.resizable => HTMAXBUTTON,
                _ => HTCLIENT,
            };
        }
    }
    HTCLIENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_QUIT};

    /// A window goes over its whole screen and comes back where it was, twice (the second time maximized).
    #[test]
    fn a_window_takes_the_whole_screen_and_comes_back() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        struct Seen {
            rect: [i32; 4],
            info: (bool, bool),
            style: u32,
        }
        struct App {
            seen: Rc<RefCell<Vec<Seen>>>,
        }
        impl App {
            fn look(&self, w: &dyn PlatformWindow, hwnd: HWND) {
                let mut r = RECT::default();
                // SAFETY: a live window of this thread.
                let style = unsafe {
                    GetWindowRect(hwnd, &mut r).unwrap();
                    GetWindowLongW(hwnd, GWL_STYLE) as u32
                };
                self.seen.borrow_mut().push(Seen {
                    rect: [r.left, r.top, r.right, r.bottom],
                    info: (w.info().fullscreen, w.info().maximized),
                    style: style & (WS_OVERLAPPEDWINDOW.0 | WS_VISIBLE.0),
                });
            }
        }
        impl PlatformApp for App {
            fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent) {
                if event != PlatformEvent::Resumed {
                    return;
                }
                let id = ctx.create_window(WindowDesc::new("Fullscreen")).unwrap();
                let w = ctx.window(id);
                let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) else {
                    panic!("no handle");
                };
                let hwnd = HWND(h.hwnd.get() as *mut c_void);
                self.look(w, hwnd);
                w.perform(WindowAction::ToggleFullscreen);
                self.look(w, hwnd);
                // SAFETY: a live window of this thread.
                self.seen.borrow_mut().push(unsafe {
                    let mut m = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    assert!(
                        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m).as_bool()
                    );
                    let r = m.rcMonitor;
                    Seen {
                        rect: [r.left, r.top, r.right, r.bottom],
                        info: (true, false),
                        style: WS_VISIBLE.0,
                    }
                });
                w.perform(WindowAction::ToggleFullscreen);
                self.look(w, hwnd);
                w.perform(WindowAction::ToggleMaximize);
                self.look(w, hwnd);
                w.perform(WindowAction::ToggleFullscreen);
                self.look(w, hwnd);
                w.perform(WindowAction::ToggleFullscreen);
                self.look(w, hwnd);
                ctx.exit();
            }
        }
        let seen = Rc::new(RefCell::new(Vec::new()));
        WindowsPlatform::new()
            .run(Box::new(App { seen: seen.clone() }))
            .unwrap();
        let seen = seen.borrow();
        let [before, full, screen, after, maximized, full_again, back] = seen[..] else {
            panic!("{seen:?}");
        };
        assert_eq!(full, screen);
        assert_eq!(after, before);
        assert_eq!(maximized.info, (false, true));
        assert_eq!(full_again, screen);
        assert_eq!(back, maximized);
    }

    /// A loop of messages as Windows runs them for a dialog or a moved window: no thread message goes through.
    fn modal_loop(time: std::time::Duration) {
        let start = std::time::Instant::now();
        let mut msg = MSG::default();
        while start.elapsed() < time {
            // SAFETY: a local structure, and the messages of this thread.
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// What another thread asks while a dialog is open arrives once it is closed.
    #[test]
    fn a_dialog_loses_no_wake() {
        struct App(Rc<Cell<bool>>);
        impl PlatformApp for App {
            fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent) {
                match event {
                    PlatformEvent::Resumed => {
                        let wake = ctx.waker().unwrap();
                        std::thread::spawn(move || wake()).join().unwrap();
                        modal_loop(std::time::Duration::from_millis(50));
                        // Ends the loop if the wake was lost.
                        // SAFETY: no pointer.
                        let thread = unsafe { GetCurrentThreadId() };
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_secs(5));
                            // SAFETY: no pointer; the thread may be over.
                            unsafe {
                                let _ = PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0));
                            }
                        });
                    }
                    PlatformEvent::Wake => {
                        self.0.set(true);
                        ctx.exit();
                    }
                    _ => {}
                }
            }
        }
        let woken = Rc::new(Cell::new(false));
        WindowsPlatform::new().run(Box::new(App(woken.clone()))).unwrap();
        assert!(woken.get());
    }

    /// Without the system's decoration, a window is as small as asked: not as high as a title bar.
    #[test]
    fn a_window_can_be_smaller_than_a_title_bar() {
        struct App(Rc<RefCell<Vec<Size>>>);
        impl PlatformApp for App {
            fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent) {
                if event != PlatformEvent::Resumed {
                    return;
                }
                let small = |title: &str| {
                    WindowDesc::new(title)
                        .chrome(Chrome::transparent())
                        .size(Size::new(46.0, 30.0))
                        .resizable(false)
                };
                let id = ctx.create_window(small("Small")).unwrap();
                let w = ctx.window(id);
                self.0.borrow_mut().push(w.size());
                w.set_frame(Rect::new(40.0, 40.0, 300.0, 20.0));
                self.0.borrow_mut().push(w.size());
                let limited = small("Limited").min_size(Size::new(40.0, 24.0));
                let id = ctx.create_window(limited).unwrap();
                let w = ctx.window(id);
                w.set_frame(Rect::new(40.0, 40.0, 10.0, 10.0));
                self.0.borrow_mut().push(w.size());
                ctx.exit();
            }
        }
        let sizes = Rc::new(RefCell::new(Vec::new()));
        WindowsPlatform::new().run(Box::new(App(sizes.clone()))).unwrap();
        let wanted = [(46.0, 30.0), (300.0, 20.0), (40.0, 24.0)];
        for (size, (w, h)) in sizes.borrow().iter().zip(wanted) {
            assert!(
                (size.width - w).abs() < 1.0 && (size.height - h).abs() < 1.0,
                "{size:?} {w} {h}"
            );
        }
        assert_eq!(sizes.borrow().len(), 3);
    }
}
