//! The clipboard: text, and typed data (`"krampus/actor"`) for the apps that know its kind.

use std::ffi::{CString, c_char};

use crate::{guard, string};

thread_local! {
    static TEXT: std::cell::RefCell<CString> = std::cell::RefCell::default();
    static DATA: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The text of the clipboard (`""` when it has none). Valid until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn veka_clipboard_text() -> *const c_char {
    let text =
        CString::new(veka_ui::clipboard_text().unwrap_or_default().replace('\0', " ")).unwrap_or_default();
    TEXT.with(|t| {
        *t.borrow_mut() = text;
        t.borrow().as_ptr()
    })
}

/// Puts `text` on the clipboard.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_clipboard_set_text(text: *const c_char) {
    guard((), || {
        // SAFETY: API contract.
        let t = unsafe { string(text, "veka_clipboard_set_text") }?;
        veka_ui::set_clipboard_text(t);
        Ok(())
    })
}

/// Puts `text` (may be NULL) and `len` bytes of `data` of `kind` on the clipboard. Other apps see the text;
/// those that know `kind` read the data with `veka_clipboard_data`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_clipboard_set(
    text: *const c_char,
    kind: *const c_char,
    data: *const u8,
    len: usize,
) {
    guard((), || {
        // SAFETY: API contract.
        let text = if text.is_null() {
            None
        } else {
            Some(unsafe { string(text, "veka_clipboard_set") }?.to_owned())
        };
        let kind = unsafe { string(kind, "veka_clipboard_set: kind") }?;
        if data.is_null() && len > 0 {
            return Err("veka_clipboard_set: data NULL".into());
        }
        // SAFETY: `len` bytes (API contract).
        let bytes = if len == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(data, len) }.to_vec()
        };
        veka_ui::write_clipboard(veka_ui::ClipboardContent {
            text,
            data: vec![(kind.to_owned(), bytes)],
        });
        Ok(())
    })
}

/// The data of `kind` on the clipboard and its length in `len`, or NULL when there is none. Valid until
/// the next call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_clipboard_data(kind: *const c_char, len: *mut usize) -> *const u8 {
    guard(std::ptr::null(), || {
        // SAFETY: API contract.
        let kind = unsafe { string(kind, "veka_clipboard_data") }?;
        let Some(d) = veka_ui::clipboard_data(kind) else {
            if !len.is_null() {
                // SAFETY: API contract.
                unsafe { *len = 0 };
            }
            return Ok(std::ptr::null());
        };
        if !len.is_null() {
            // SAFETY: API contract.
            unsafe { *len = d.len() };
        }
        Ok(DATA.with(|b| {
            *b.borrow_mut() = d;
            b.borrow().as_ptr()
        }))
    })
}
