//! The screens of the computer.

use veka_platform::{Rect, Screen};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::{BOOL, PCWSTR};

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// # Safety
///
/// `monitor` comes from the system.
unsafe fn info(monitor: HMONITOR) -> Option<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `cbSize` says it is the long structure; `monitorInfo` is its first field.
    unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) }
        .as_bool()
        .then_some(info)
}

/// # Safety
///
/// `monitor` comes from the system.
unsafe fn screen(monitor: HMONITOR) -> Option<Screen> {
    // SAFETY: contract of the function, and pointers to local variables.
    unsafe {
        let info = info(monitor)?;
        let (mut dpi, mut dpi_y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let scale = dpi as f32 / 96.0;
        let points = |r: RECT| {
            Rect::new(
                r.left as f32 / scale,
                r.top as f32 / scale,
                (r.right - r.left) as f32 / scale,
                (r.bottom - r.top) as f32 / scale,
            )
        };
        let id = text(&info.szDevice);
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let known = EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut device, 0).as_bool();
        let name = known
            .then(|| text(&device.DeviceString))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.clone());
        Some(Screen {
            id,
            name,
            frame: points(info.monitorInfo.rcMonitor),
            work_area: points(info.monitorInfo.rcWork),
            scale,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        })
    }
}

unsafe extern "system" fn found(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
    // SAFETY: `out` is the list `screens` gave, alive during the enumeration.
    unsafe {
        let out = &mut *(out.0 as *mut Vec<Screen>);
        out.extend(screen(monitor));
    }
    true.into()
}

/// The screens of the computer, the main one first. Works before the app runs.
pub fn screens() -> Vec<Screen> {
    let mut out: Vec<Screen> = Vec::new();
    // SAFETY: calls without pointers, but `out`, which outlives the enumeration. Before the app runs, the
    // process may not have said yet that it knows the scale of each screen: this thread says it here.
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = EnumDisplayMonitors(None, None, Some(found), LPARAM(&raw mut out as isize));
        if !before.is_invalid() {
            SetThreadDpiAwarenessContext(before);
        }
    }
    out.sort_by_key(|s| !s.primary);
    out
}

/// The id of the screen that holds most of the window.
///
/// # Safety
///
/// `hwnd` is a valid window.
pub(crate) unsafe fn id_of(hwnd: HWND) -> Option<String> {
    // SAFETY: contract of the function.
    unsafe { info(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)) }.map(|i| text(&i.szDevice))
}
