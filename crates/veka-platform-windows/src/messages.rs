//! What the other threads tell the main one. A hidden window gets their messages: the loops that Windows runs itself
//! (a file dialog, a window being moved or resized, a menu) deliver what is posted to a window, and drop what is
//! posted to a thread.

use veka_platform::{PlatformError, PlatformEvent, Result};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_MESSAGE, PostMessageW, RegisterClassExW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_INPUT, WNDCLASSEXW,
};
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("VekaMessages");

/// A `Waker` was called.
pub(crate) const WAKE: u32 = WM_APP + 1;
/// A screen reader asked something (see `access::take_requests`).
pub(crate) const ACCESS: u32 = WM_APP + 2;
/// A notification was clicked (see `notify::take_clicks`).
pub(crate) const NOTIFY: u32 = WM_APP + 3;

/// The hidden window of the main thread, until the end of its loop.
pub(crate) struct Inbox(HWND);

/// Where the other threads post.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Address(isize);

impl Inbox {
    pub(crate) fn open(hinstance: HINSTANCE) -> Result<Self> {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: local structures filled correctly. A class registered before makes the second call fail, and the
        // window is made from the first one. The window never shows, and is destroyed with `Inbox`.
        let hwnd = unsafe {
            RegisterClassExW(&class);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(hinstance),
                None,
            )
        };
        hwnd.map(Self).map_err(|e| PlatformError::Os(e.message()))
    }

    pub(crate) fn hwnd(&self) -> HWND {
        self.0
    }

    pub(crate) fn address(&self) -> Address {
        Address(self.0.0 as isize)
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        // SAFETY: a window of this thread, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

impl Address {
    /// From any thread. Once the loop is over, nothing happens.
    pub(crate) fn post(self, message: u32) {
        // SAFETY: a message without pointers; a window that is gone only makes the call fail.
        unsafe {
            let _ = PostMessageW(Some(HWND(self.0 as *mut _)), message, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WAKE => crate::win::push(PlatformEvent::Wake),
        ACCESS => {
            for (window, request) in crate::access::take_requests() {
                crate::win::push(PlatformEvent::AccessibilityAction { window, request });
            }
        }
        NOTIFY => crate::notify::take_clicks()
            .into_iter()
            .for_each(crate::win::push),
        WM_INPUT if crate::presses::pressed_elsewhere(lparam) => {
            crate::win::push(PlatformEvent::PressedElsewhere);
        }
        _ => {}
    }
    // While the app handles an event (it opened a dialog, for example), the event waits for the end of that one.
    crate::win::pump();
    // SAFETY: the parameters the system gave. It also frees the raw input.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
