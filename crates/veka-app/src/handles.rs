//! The system's own handle of an open window, for the code that must talk to the system about it.

use std::cell::RefCell;

use raw_window_handle::RawWindowHandle;
use veka_platform::{PlatformWindow, WindowId};
use veka_render_wgpu::{Gpu, gpu_views::NativeGpu};

struct Open {
    name: String,
    id: WindowId,
    handle: Option<RawWindowHandle>,
    gpu: u64,
}

thread_local! {
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn opened(name: &str, id: WindowId, window: &dyn PlatformWindow, gpu: &Gpu) {
    let open = Open {
        name: name.to_owned(),
        id,
        handle: window.window_handle().ok().map(|h| h.as_raw()),
        gpu: NativeGpu::of(gpu).adapter_id,
    };
    OPEN.with(|o| o.borrow_mut().push(open));
}

pub(crate) fn closed(id: WindowId) {
    OPEN.with(|o| o.borrow_mut().retain(|w| w.id != id));
}

/// The system's handle of the open window named `id`: its `HWND` on Windows, its `NSView` on macOS. For what
/// Veka does not do itself: an app bar that reserves an edge of the screen, a thumbnail of DWM.
///
/// Known from the first frame of the window (its `.on_appear`) to its closing; `None` for a window that is
/// not open, and off the main thread. The window stays Veka's: do not destroy it, nor replace its procedure.
pub fn window_handle(id: &str) -> Option<RawWindowHandle> {
    OPEN.with(|o| o.borrow().iter().find(|w| w.name == id).and_then(|w| w.handle))
}

/// The GPU that draws the open window named `id`: the LUID of its adapter on Windows (`HighPart` in the high
/// 32 bits), the `registryID` of its device on macOS. The textures of a [`LiveImage`](crate::LiveImage) must
/// come from the same one, on a computer that has two.
pub fn window_gpu(id: &str) -> Option<u64> {
    let gpu = OPEN.with(|o| o.borrow().iter().find(|w| w.name == id).map(|w| w.gpu));
    gpu.filter(|&g| g != 0)
}
