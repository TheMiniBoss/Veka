//! The icon of the app in the notification area (`Shell_NotifyIconW`), with its menu.
//!
//! A hidden window of its own receives the clicks on the icon; a click opens the menu
//! (`TrackPopupMenu`), and the chosen line goes back to the app as
//! [`PlatformEvent::StatusItemCommand`].

use std::cell::RefCell;
use std::ffi::c_void;

use veka_platform::menu::MenuItem;
use veka_platform::{PlatformEvent, StatusIcon, StatusItem};
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject,
    HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, GetCursorPos, HICON, HMENU, ICONINFO, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, PostMessageW, RegisterClassExW, SetForegroundWindow, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE, WM_APP, WM_CONTEXTMENU, WM_LBUTTONUP, WM_NULL,
    WM_RBUTTONUP, WNDCLASSEXW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("VekaStatusItem");
/// The message the icon sends to the hidden window (the mouse message in `lParam`).
const WM_VEKA_TRAY: u32 = WM_APP + 2;
const ICON_ID: u32 = 1;

struct Tray {
    hwnd: HWND,
    icon: Option<HICON>,
    menu: Vec<MenuItem>,
}

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Whether the taskbar is dark (Settings > Personalization > Colors, "Windows mode").
fn dark_taskbar() -> bool {
    crate::win::read_dword(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("SystemUsesLightTheme"),
    ) != Some(1)
}

/// An icon of `icon`, in white on a dark taskbar and in black on a light one.
fn make_icon(icon: &StatusIcon) -> Option<HICON> {
    let (w, h) = (icon.width as i32, icon.height as i32);
    if w <= 0 || h <= 0 || icon.rgba.len() < (w * h * 4) as usize {
        return None;
    }
    let shade: u8 = if dark_taskbar() { 255 } else { 0 };
    let mut bgra = Vec::with_capacity(icon.rgba.len());
    for px in icon.rgba.chunks_exact(4) {
        let a = px[3];
        let c = (shade as u16 * a as u16 / 255) as u8;
        bgra.extend([c, c, c, a]);
    }
    icon_of(w, h, &bgra)
}

/// An icon of `w × h` pixels, in BGRA with premultiplied alpha, rows from the top.
pub(crate) fn icon_of(w: i32, h: i32, bgra: &[u8]) -> Option<HICON> {
    if w <= 0 || h <= 0 || bgra.len() < (w * h * 4) as usize {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // Negative: rows from the top.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the DIB section owns `w × h` BGRA pixels, written within that size; the mask is a
    // zeroed one-bit bitmap of the same size (rows padded to 16 bits). Both bitmaps are deleted once the
    // icon (which copies them) is made.
    unsafe {
        let mut bits: *mut c_void = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(color.0));
            return None;
        }
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        pixels.copy_from_slice(&bgra[..pixels.len()]);
        let stride = ((w + 15) / 16 * 2) as usize;
        let zeros = vec![0u8; stride * h as usize];
        let mask = CreateBitmap(w, h, 1, 1, Some(zeros.as_ptr() as *const c_void));
        let made = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        });
        let _ = DeleteObject(HGDIOBJ(mask.0));
        let _ = DeleteObject(HGDIOBJ(color.0));
        made.ok()
    }
}

/// The hidden window that receives the clicks on the icon (made once).
fn window() -> Option<HWND> {
    // SAFETY: a class with a static name and a window procedure of this module; the window is never
    // shown.
    unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Veka"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance),
            None,
        )
        .ok()
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..Default::default()
    }
}

/// Shows `item` in the notification area (`None`: removes it).
pub(crate) fn set_status_item(item: Option<&StatusItem>) {
    let Some(item) = item else {
        if let Some(old) = TRAY.with(|t| t.borrow_mut().take()) {
            // SAFETY: the icon of this window, then its handles.
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data(old.hwnd));
                if let Some(icon) = old.icon {
                    let _ = DestroyIcon(icon);
                }
            }
        }
        return;
    };
    let existing = TRAY.with(|t| t.borrow().as_ref().map(|t| t.hwnd));
    let (hwnd, adding) = match existing {
        Some(hwnd) => (hwnd, false),
        None => match window() {
            Some(hwnd) => (hwnd, true),
            None => return,
        },
    };
    let icon = item.icon.as_ref().and_then(make_icon);
    let mut nid = data(hwnd);
    nid.uFlags = NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    nid.uCallbackMessage = WM_VEKA_TRAY;
    if let Some(icon) = icon {
        nid.uFlags |= NIF_ICON;
        nid.hIcon = icon;
    }
    let tip = wide(&item.title);
    let n = tip.len().min(nid.szTip.len() - 1);
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    nid.szTip[n] = 0;
    // SAFETY: a filled NOTIFYICONDATAW of this window.
    unsafe {
        let _ = Shell_NotifyIconW(if adding { NIM_ADD } else { NIM_MODIFY }, &nid);
    }
    TRAY.with(|t| {
        let mut t = t.borrow_mut();
        let old = t.replace(Tray {
            hwnd,
            icon,
            menu: item.menu.items.clone(),
        });
        if let Some(Tray { icon: Some(old), .. }) = old
            && Some(old) != icon
        {
            // SAFETY: the former icon, no longer shown.
            unsafe {
                let _ = DestroyIcon(old);
            }
        }
    });
}

/// Fills `menu` with `items`; an action's command is its id + 1 (0 means "nothing chosen").
///
/// # Safety
/// `menu` is a live menu.
unsafe fn fill(menu: HMENU, items: &[MenuItem]) {
    for item in items {
        // SAFETY: `menu` is live; titles are NUL-terminated and live during the call.
        unsafe {
            match item {
                MenuItem::Separator => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                MenuItem::Header(title) => {
                    let t = wide(title);
                    let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(t.as_ptr()));
                }
                MenuItem::Submenu {
                    title,
                    enabled,
                    items,
                } => {
                    let Ok(sub) = CreatePopupMenu() else { continue };
                    fill(sub, items);
                    let t = wide(title);
                    let mut flags = MF_POPUP | MF_STRING;
                    if !enabled {
                        flags |= MF_GRAYED;
                    }
                    // The parent destroys the submenu with itself.
                    let _ = AppendMenuW(menu, flags, sub.0 as usize, PCWSTR(t.as_ptr()));
                }
                MenuItem::Action {
                    id,
                    title,
                    enabled,
                    checked,
                    ..
                } => {
                    let t = wide(title);
                    let mut flags: MENU_ITEM_FLAGS = MF_STRING;
                    if !enabled {
                        flags |= MF_GRAYED;
                    }
                    if *checked == Some(true) {
                        flags |= MF_CHECKED;
                    }
                    let _ = AppendMenuW(menu, flags, *id as usize + 1, PCWSTR(t.as_ptr()));
                }
            }
        }
    }
}

/// Opens the menu at the pointer; the chosen line goes to the app.
fn show_menu(hwnd: HWND) {
    let Some(items) = TRAY.with(|t| t.borrow().as_ref().map(|t| t.menu.clone())) else {
        return;
    };
    // SAFETY: a menu made and destroyed here, shown for this window (in the foreground, so that a click
    // elsewhere closes it, as Windows asks).
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        fill(menu, &items);
        let mut pt = Default::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        )
        .0;
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        chosen
    };
    if chosen > 0 {
        crate::win::push(PlatformEvent::StatusItemCommand {
            id: chosen as u32 - 1,
        });
        crate::win::pump();
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_VEKA_TRAY {
        let event = (lparam.0 & 0xFFFF) as u32;
        if event == WM_LBUTTONUP || event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
            show_menu(hwnd);
        }
        return LRESULT(0);
    }
    // SAFETY: the default procedure, with the message as it came.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
