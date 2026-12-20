//! Screen readers (Narrator, NVDA, JAWS): the tree of each window goes to UI Automation through AccessKit.

use std::ffi::c_void;
use std::sync::Mutex;

use veka_platform::WindowId;
use veka_platform::accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

/// Posted to the loop's thread when a screen reader asked something.
pub(crate) const WM_VEKA_ACCESS: u32 = WM_APP + 2;

/// What screen readers asked, from UI Automation's threads, for the loop.
static REQUESTS: Mutex<Vec<(WindowId, ActionRequest)>> = Mutex::new(Vec::new());

/// The requests waiting, in order.
pub(crate) fn take_requests() -> Vec<(WindowId, ActionRequest)> {
    REQUESTS
        .lock()
        .map(|mut r| std::mem::take(&mut *r))
        .unwrap_or_default()
}

/// The first time a screen reader looks at a window: the tree comes with the next frame.
pub(crate) struct Activation {
    pub hwnd: isize,
}

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // SAFETY: `InvalidateRect` takes a stale HWND and just fails.
        unsafe {
            let _ = InvalidateRect(Some(HWND(self.hwnd as *mut c_void)), None, false);
        }
        None
    }
}

/// What a screen reader asks: queued for the loop's thread, which is woken.
pub(crate) struct Actions {
    pub window: WindowId,
    pub thread: u32,
}

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        if let Ok(mut r) = REQUESTS.lock() {
            r.push((self.window, request));
        }
        // SAFETY: a message without pointers; a finished thread just makes it fail.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_VEKA_ACCESS, WPARAM(0), LPARAM(0));
        }
    }
}

/// Screen readers for a window Veka does not own (host mode: Unreal, Unity…): the host gives its HWND and
/// forwards `WM_GETOBJECT` with [`NativeAccess::handle_wm_getobject`].
pub struct NativeAccess {
    adapter: accesskit_windows::Adapter,
    requests: std::sync::Arc<Mutex<Vec<ActionRequest>>>,
    /// A screen reader started listening: the next frame gives the tree.
    wants_tree: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

struct HostActions(std::sync::Arc<Mutex<Vec<ActionRequest>>>);

impl ActionHandler for HostActions {
    fn do_action(&mut self, request: ActionRequest) {
        if let Ok(mut r) = self.0.lock() {
            r.push(request);
        }
    }
}

struct HostActivation(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl ActivationHandler for HostActivation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        None
    }
}

impl NativeAccess {
    /// For the window `hwnd` of the host (not while it handles `WM_GETOBJECT`).
    pub fn new(hwnd: isize, focused: bool) -> Self {
        let requests = std::sync::Arc::new(Mutex::new(Vec::new()));
        let adapter = accesskit_windows::Adapter::new(
            accesskit_windows::HWND(hwnd as *mut c_void),
            focused,
            HostActions(requests.clone()),
        );
        Self {
            adapter,
            requests,
            wants_tree: Default::default(),
        }
    }

    /// Answers `WM_GETOBJECT`: `Some(result)` to return from the window procedure, `None` to give the
    /// message to `DefWindowProc`.
    pub fn handle_wm_getobject(&mut self, wparam: usize, lparam: isize) -> Option<isize> {
        let mut activation = HostActivation(self.wants_tree.clone());
        let r = self.adapter.handle_wm_getobject(
            accesskit_windows::WPARAM(wparam),
            accesskit_windows::LPARAM(lparam),
            &mut activation,
        )?;
        Some(r.into().0)
    }

    /// A screen reader waits for the tree (give it with the next frame).
    pub fn wants_tree(&self) -> bool {
        self.wants_tree.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Gives the tree, if a screen reader listens.
    pub fn update(&mut self, tree: &mut dyn FnMut() -> TreeUpdate) {
        self.wants_tree.store(false, std::sync::atomic::Ordering::Relaxed);
        if let Some(events) = self.adapter.update_if_active(tree) {
            events.raise();
        }
    }

    /// The host's window took or lost the keyboard focus.
    pub fn set_focused(&mut self, focused: bool) {
        if let Some(events) = self.adapter.update_window_focus_state(focused) {
            events.raise();
        }
    }

    /// What screen readers asked since the last call.
    pub fn take_requests(&self) -> Vec<ActionRequest> {
        self.requests
            .lock()
            .map(|mut r| std::mem::take(&mut *r))
            .unwrap_or_default()
    }
}
