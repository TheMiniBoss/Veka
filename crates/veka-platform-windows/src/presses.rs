//! Knows when the mouse is pressed in a window of another app (`PlatformContext::watch_presses`), with the raw
//! input of Windows: unlike a hook, it never slows the mouse down.

use windows::Win32::Foundation::{HWND, LPARAM, POINT};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK,
    RIDEV_REMOVE, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowThreadProcessId, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_5_DOWN,
    RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_DOWN, WindowFromPoint,
};

const DOWN: u32 = RI_MOUSE_LEFT_BUTTON_DOWN
    | RI_MOUSE_RIGHT_BUTTON_DOWN
    | RI_MOUSE_MIDDLE_BUTTON_DOWN
    | RI_MOUSE_BUTTON_4_DOWN
    | RI_MOUSE_BUTTON_5_DOWN;

/// The raw input of the mouse goes to the hidden window of the main thread while this lives.
pub(crate) struct Watch;

impl Watch {
    pub(crate) fn start(inbox: HWND) -> windows::core::Result<Self> {
        // SAFETY: `inbox` is a window of this thread.
        unsafe {
            RegisterRawInputDevices(
                &[mouse(RIDEV_INPUTSINK, inbox)],
                size_of::<RAWINPUTDEVICE>() as u32,
            )?
        };
        Ok(Self)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: undoes `start`; Windows asks for no window to remove a device.
        unsafe {
            let _ = RegisterRawInputDevices(
                &[mouse(RIDEV_REMOVE, HWND::default())],
                size_of::<RAWINPUTDEVICE>() as u32,
            );
        }
    }
}

fn mouse(flags: windows::Win32::UI::Input::RAWINPUTDEVICE_FLAGS, target: HWND) -> RAWINPUTDEVICE {
    RAWINPUTDEVICE {
        // The mouse, in the generic desktop page of HID.
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: flags,
        hwndTarget: target,
    }
}

/// Whether the `WM_INPUT` of `lparam` presses a button over a window of another app.
pub(crate) fn pressed_elsewhere(lparam: LPARAM) -> bool {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: `lparam` is the handle a `WM_INPUT` carries, and `raw` has the size given: a mouse fits in it. The
    // union is read as its `dwType` tells.
    unsafe {
        let read = GetRawInputData(
            HRAWINPUT(lparam.0 as *mut _),
            RID_INPUT,
            Some((&raw mut raw).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if read == u32::MAX || read == 0 || raw.header.dwType != RIM_TYPEMOUSE.0 {
            return false;
        }
        if u32::from(raw.data.mouse.Anonymous.Anonymous.usButtonFlags) & DOWN == 0 {
            return false;
        }
        let mut at = POINT::default();
        if GetCursorPos(&mut at).is_err() {
            return false;
        }
        let mut process = 0;
        GetWindowThreadProcessId(WindowFromPoint(at), Some(&mut process));
        process != GetCurrentProcessId()
    }
}
