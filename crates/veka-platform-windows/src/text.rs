//! Text on Windows (step 9): the clipboard (`CF_UNICODETEXT`) and the IME (IMM32).

use veka_platform::{Ime, Rect};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, POINT, RECT};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC,
    IACE_DEFAULT, IME_COMPOSITION_STRING, ImmAssociateContextEx, ImmGetCompositionStringW, ImmGetContext,
    ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};
use windows::core::w;

/// `CF_UNICODETEXT` (in `Win32_System_Ole`, not imported for one constant).
const CF_UNICODETEXT: u32 = 13;

thread_local! {
    /// A "message-only" window, created if needed when this thread has no Veka window (host mode): without an
    /// owner, `EmptyClipboard` makes `SetClipboardData` fail.
    static OWNER: std::cell::Cell<Option<HWND>> = const { std::cell::Cell::new(None) };
}

/// The window that owns the clipboard: a Veka window of this thread, otherwise a hidden window.
fn clipboard_owner() -> Option<HWND> {
    if let Some(h) = super::win::any_hwnd() {
        return Some(h);
    }
    OWNER.with(|cell| {
        if cell.get().is_none() {
            // SAFETY: the `STATIC` class is predefined; the window, a child of `HWND_MESSAGE`, never shows
            // and lives until the end of the thread.
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!("VekaClipboard"),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )
            };
            cell.set(hwnd.ok());
        }
        cell.get()
    })
}

/// Opens the clipboard for the time of `f`. A window must own it to be able to write in it.
fn with_clipboard<T>(f: impl FnOnce() -> Option<T>) -> Option<T> {
    let owner = clipboard_owner();
    // SAFETY: `owner` is a window of this thread, or none; the clipboard is closed afterwards.
    unsafe {
        // Another app may hold it for a moment: tries again a little.
        let mut open = false;
        for _ in 0..5 {
            if OpenClipboard(owner).is_ok() {
                open = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if !open {
            return None;
        }
        let r = f();
        let _ = CloseClipboard();
        r
    }
}

/// The text of the system clipboard.
pub fn clipboard_text() -> Option<String> {
    with_clipboard(|| {
        // SAFETY: clipboard open; the memory is locked while it is read and the text stops at the first zero,
        // within the size of the block.
        unsafe {
            IsClipboardFormatAvailable(CF_UNICODETEXT).ok()?;
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let mem = HGLOBAL(handle.0);
            let size = windows::Win32::System::Memory::GlobalSize(mem) / 2;
            let ptr = GlobalLock(mem) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(ptr, size);
            let len = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            let text = String::from_utf16_lossy(&units[..len]);
            let _ = GlobalUnlock(mem);
            Some(text)
        }
    })
}

/// The number of the clipboard format of rich text, the one Word and WordPad use.
fn rtf_format() -> u32 {
    // SAFETY: a static string.
    unsafe { RegisterClipboardFormatW(w!("Rich Text Format")) }
}

/// The rich text (RTF) on the clipboard, if any.
pub fn clipboard_rtf() -> Option<Vec<u8>> {
    let format = rtf_format();
    with_clipboard(|| {
        // SAFETY: the clipboard is open; the block is locked while read, within its size.
        unsafe {
            IsClipboardFormatAvailable(format).ok()?;
            let handle = GetClipboardData(format).ok()?;
            let mem = HGLOBAL(handle.0);
            let size = windows::Win32::System::Memory::GlobalSize(mem);
            let ptr = GlobalLock(mem) as *const u8;
            if ptr.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(ptr, size);
            let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            let out = bytes[..len].to_vec();
            let _ = GlobalUnlock(mem);
            Some(out)
        }
    })
}

/// Puts `bytes` on the open clipboard under `format`.
///
/// # Safety
/// The clipboard is open.
unsafe fn put(format: u32, bytes: &[u8]) -> Option<()> {
    // SAFETY: the block has the size of the bytes and belongs to the system once given to it.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        let _ = GlobalUnlock(mem);
        if SetClipboardData(format, Some(HANDLE(mem.0))).is_err() {
            let _ = GlobalFree(Some(mem));
            return None;
        }
        Some(())
    }
}

/// Puts a text and its rich form (RTF) on the clipboard.
pub fn set_clipboard_rtf(text: &str, rtf: &[u8]) {
    let units: Vec<u8> = text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut rich = rtf.to_vec();
    rich.push(0);
    let format = rtf_format();
    with_clipboard(|| {
        // SAFETY: the clipboard is open.
        unsafe {
            EmptyClipboard().ok()?;
            put(CF_UNICODETEXT, &units)?;
            put(format, &rich)
        }
    });
}

/// Puts text in the system clipboard. Line ends become `\r\n`.
pub fn set_clipboard_text(text: &str) {
    let units: Vec<u16> = text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    with_clipboard(|| {
        // SAFETY: clipboard open; the block allocated has the size of the text, and it belongs to the system
        // after `SetClipboardData` (it is only freed on failure).
        unsafe {
            EmptyClipboard().ok()?;
            let mem = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).ok()?;
            let ptr = GlobalLock(mem) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(mem));
                return None;
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
            let _ = GlobalUnlock(mem);
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_err() {
                let _ = GlobalFree(Some(mem));
            }
            Some(())
        }
    });
}

/// Connects the IME (`Some`) or cuts it (`None`) for the window, and places its candidate window under the
/// area (in points).
///
/// # Safety
/// `hwnd` must be a valid window of this thread.
pub unsafe fn set_ime_area(hwnd: HWND, area: Option<Rect>, scale: f32) {
    // SAFETY: see the function.
    unsafe {
        let Some(area) = area else {
            // No field: keys come as they are, without composition.
            let _ = ImmAssociateContextEx(hwnd, HIMC::default(), 0);
            return;
        };
        let _ = ImmAssociateContextEx(hwnd, HIMC::default(), IACE_DEFAULT);
        place_ime(hwnd, area, scale);
    }
}

/// Places the windows of the IME under the area.
///
/// # Safety
/// `hwnd` must be a valid window of this thread.
pub unsafe fn place_ime(hwnd: HWND, area: Rect, scale: f32) {
    let rect = RECT {
        left: (area.x() * scale).floor() as i32,
        top: (area.y() * scale).floor() as i32,
        right: (area.max_x() * scale).ceil() as i32,
        bottom: (area.max_y() * scale).ceil() as i32,
    };
    // SAFETY: see the function; the context is given back after use.
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.is_invalid() {
            return;
        }
        let comp = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: POINT {
                x: rect.left,
                y: rect.top,
            },
            rcArea: rect,
        };
        let _ = ImmSetCompositionWindow(himc, &comp);
        let cand = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_EXCLUDE,
            ptCurrentPos: POINT {
                x: rect.left,
                y: rect.bottom,
            },
            rcArea: rect,
        };
        let _ = ImmSetCandidateWindow(himc, &cand);
        let _ = ImmReleaseContext(hwnd, himc);
    }
}

/// Reads `WM_IME_COMPOSITION`: first the chosen text, then the text under way.
///
/// # Safety
/// `hwnd` must be a valid window of this thread.
pub unsafe fn composition(hwnd: HWND, flags: u32) -> Vec<Ime> {
    let mut out = Vec::new();
    // SAFETY: see the function; the buffers have the size told by IMM32.
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.is_invalid() {
            return out;
        }
        if flags & GCS_RESULTSTR.0 != 0
            && let Some(text) = read(himc, GCS_RESULTSTR)
        {
            out.push(Ime::Commit(String::from_utf16_lossy(&text)));
        }
        if flags & GCS_COMPSTR.0 != 0 {
            let text = read(himc, GCS_COMPSTR).unwrap_or_default();
            let cursor = if flags & GCS_CURSORPOS.0 != 0 {
                let pos = ImmGetCompositionStringW(himc, GCS_CURSORPOS, None, 0);
                (pos >= 0).then(|| {
                    let b = byte_offset(&text, pos as usize);
                    (b, b)
                })
            } else {
                None
            };
            out.push(Ime::Preedit {
                text: String::from_utf16_lossy(&text),
                cursor,
            });
        }
        let _ = ImmReleaseContext(hwnd, himc);
    }
    out
}

/// A string of the composition, in UTF-16.
unsafe fn read(himc: HIMC, kind: IME_COMPOSITION_STRING) -> Option<Vec<u16>> {
    // SAFETY: the size is asked for first, then the buffer has exactly this size.
    unsafe {
        let bytes = ImmGetCompositionStringW(himc, kind, None, 0);
        if bytes < 0 {
            return None;
        }
        let mut buf = vec![0u16; bytes as usize / 2];
        if !buf.is_empty() {
            ImmGetCompositionStringW(himc, kind, Some(buf.as_mut_ptr().cast()), bytes as u32);
        }
        Some(buf)
    }
}

/// The position in UTF-8 bytes that matches `units` UTF-16 units of the text.
fn byte_offset(text: &[u16], units: usize) -> usize {
    char::decode_utf16(text[..units.min(text.len())].iter().copied())
        .map(|c| c.map_or(3, char::len_utf8))
        .sum()
}

/// Opens a web address (or any URL) with its app: the default browser for `https`. False when nothing
/// opened it.
pub fn open_url(url: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` ends with 0 and lives until the call returns.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Above 32: it worked (the documented convention of `ShellExecute`).
    r.0 as isize > 32
}
