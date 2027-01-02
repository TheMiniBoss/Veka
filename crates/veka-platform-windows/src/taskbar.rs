//! The badge and the progress on the button of the app in the taskbar (`ITaskbarList3`).
//!
//! They belong to a button, so to a window: each window gets them when Windows makes its button
//! (`TaskbarButtonCreated`), and again at each change.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::OnceLock;

use veka_platform::{AppProgress, Color};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOCLIP, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FW_BOLD, GdiFlush, HGDIOBJ,
    OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    ITaskbarList3, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON, RegisterWindowMessageW};
use windows::core::{HSTRING, w};

thread_local! {
    static TASKBAR: RefCell<Option<ITaskbarList3>> = const { RefCell::new(None) };
    static BADGE: RefCell<String> = const { RefCell::new(String::new()) };
    static PROGRESS: Cell<Option<AppProgress>> = const { Cell::new(None) };
}

/// The message a window gets when its button is made (also when the Explorer starts again).
pub(crate) fn button_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: a static name.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) })
}

fn taskbar() -> Option<ITaskbarList3> {
    TASKBAR.with(|t| {
        let mut t = t.borrow_mut();
        if t.is_none() {
            // SAFETY: COM is initialized by the loop of this thread (`OleInitialize`).
            *t = unsafe {
                CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                    .and_then(|list| list.HrInit().map(|()| list))
                    .ok()
            };
        }
        t.clone()
    })
}

/// What a badge shows: two digits at most, or the start of a text.
fn short(label: &str) -> String {
    match label.parse::<u64>() {
        Ok(n) if n > 99 => "99+".into(),
        _ => label.chars().take(3).collect(),
    }
}

const SIZE: i32 = 32;

/// The badge: `label` in a disc of the accent color of Windows, as BGRA with premultiplied alpha.
fn draw_badge(label: &str, accent: Option<Color>) -> Option<Vec<u8>> {
    // Drawn four times larger, then averaged: GDI does not know transparency.
    const K: i32 = 4;
    const BIG: i32 = SIZE * K;
    let disc = accent.unwrap_or(Color::rgb(0.77, 0.17, 0.11));
    let light = 0.299 * disc.r + 0.587 * disc.g + 0.114 * disc.b > 0.62;
    let ink = if light { 0.0 } else { 1.0 };
    let mut text: Vec<u16> = short(label).encode_utf16().collect();
    let height = match text.len() {
        0 | 1 => 0.78,
        2 => 0.66,
        _ => 0.5,
    } * BIG as f32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: BIG,
            // Negative: rows from the top.
            biHeight: -BIG,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the bitmap owns `BIG × BIG` pixels of four bytes, read after GDI is done; every object made here
    // is deleted, once the former ones are back in the DC.
    let coverage: Vec<u8> = unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let font = CreateFontW(
            -height as i32,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let (old_bitmap, old_font) = (
            SelectObject(dc, HGDIOBJ(bitmap.0)),
            SelectObject(dc, HGDIOBJ(font.0)),
        );
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: BIG,
            bottom: BIG,
        };
        if !text.is_empty() {
            DrawTextW(
                dc,
                &mut text,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP | DT_NOPREFIX,
            );
        }
        let _ = GdiFlush();
        let pixels = std::slice::from_raw_parts(bits as *const u8, (BIG * BIG * 4) as usize);
        // White on black: one channel is how much of the pixel the text covers.
        let coverage = pixels.chunks_exact(4).map(|p| p[1]).collect();
        SelectObject(dc, old_bitmap);
        SelectObject(dc, old_font);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(dc);
        coverage
    };
    let radius = BIG as f32 / 2.0;
    let mut out = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (mut inside, mut letter) = (0.0f32, 0.0f32);
            for sy in 0..K {
                for sx in 0..K {
                    let (px, py) = (x * K + sx, y * K + sy);
                    let (dx, dy) = (px as f32 + 0.5 - radius, py as f32 + 0.5 - radius);
                    if dx.hypot(dy) <= radius {
                        inside += 1.0;
                        letter += f32::from(coverage[(py * BIG + px) as usize]) / 255.0;
                    }
                }
            }
            let n = (K * K) as f32;
            let (alpha, letter) = (inside / n, letter / n);
            for c in [disc.b, disc.g, disc.r] {
                let v = c * (alpha - letter) + ink * letter;
                out.push((v * 255.0).round() as u8);
            }
            out.push((alpha * 255.0).round() as u8);
        }
    }
    Some(out)
}

fn make_badge(label: &str) -> Option<HICON> {
    let pixels = draw_badge(label, crate::win::accent())?;
    crate::tray::icon_of(SIZE, SIZE, &pixels)
}

/// Gives the badge and the progress to the windows `to`.
fn apply(to: &[HWND], badge: bool, progress: bool) {
    let Some(list) = taskbar() else { return };
    if badge {
        let label = BADGE.with(|b| b.borrow().clone());
        let icon = (!label.is_empty()).then(|| make_badge(&label)).flatten();
        for &hwnd in to {
            // SAFETY: a live window of this thread; Windows copies the icon. One without a button refuses.
            unsafe {
                let _ = list.SetOverlayIcon(hwnd, icon.unwrap_or_default(), &HSTRING::from(&label));
            }
        }
        if let Some(icon) = icon {
            // SAFETY: made above, and copied by the taskbar.
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
    }
    if progress {
        let (state, value) = match PROGRESS.get() {
            None => (TBPF_NOPROGRESS, None),
            Some(AppProgress::Indeterminate) => (TBPF_INDETERMINATE, None),
            Some(AppProgress::Value(v)) => (TBPF_NORMAL, Some(v)),
            Some(AppProgress::Paused(v)) => (TBPF_PAUSED, Some(v)),
            Some(AppProgress::Error(v)) => (TBPF_ERROR, Some(v)),
        };
        for &hwnd in to {
            // SAFETY: a live window of this thread.
            unsafe {
                let _ = list.SetProgressState(hwnd, state);
                if let Some(v) = value {
                    let _ = list.SetProgressValue(hwnd, (f64::from(v) * 1000.0).round() as u64, 1000);
                }
            }
        }
    }
}

/// The button of `hwnd` was just made.
pub(crate) fn window_ready(hwnd: HWND) {
    let badge = BADGE.with(|b| !b.borrow().is_empty());
    let progress = PROGRESS.get().is_some();
    if badge || progress {
        apply(&[hwnd], badge, progress);
    }
}

/// A number or a short text over the button of the app in the taskbar (`""`: none).
pub fn set_app_badge(label: &str) {
    BADGE.with(|b| *b.borrow_mut() = label.to_owned());
    apply(&crate::win::hwnds(), true, false);
}

/// The progress of the app on its button in the taskbar.
pub fn set_app_progress(progress: Option<AppProgress>) {
    PROGRESS.set(progress);
    apply(&crate::win::hwnds(), false, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_is_a_disc_with_its_number() {
        assert_eq!(
            [short("7"), short("99"), short("100"), short("new!")],
            ["7", "99", "99+", "new"]
        );
        let blue = Color::rgb(0.0, 0.3, 0.8);
        let pixels = draw_badge("8", Some(blue)).unwrap();
        let at = |x: i32, y: i32| &pixels[((y * SIZE + x) * 4) as usize..][..4];
        assert_eq!(at(0, 0), [0, 0, 0, 0]);
        // The edge of the disc, away from the number.
        assert_eq!(at(3, SIZE / 2), [204, 77, 0, 255]);
        let white = pixels.chunks_exact(4).filter(|p| p[..3] == [255; 3]).count();
        assert!((20..400).contains(&white), "{white}");
        assert!(make_badge("8").is_some());
    }
}
