//! Document apps, as SwiftUI's `DocumentGroup`: one window per document, the File menu (New, Open, Open
//! Recent, Save, Save As, Revert to Saved, Close), the edited mark in the title, the alert when an edited
//! document closes, and a copy every 30 seconds brought back after a crash. A document is its bytes.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};

use veka_app::BytesDocument;
use veka_platform::{Size, WindowDesc};
use veka_ui::{ContentType, Element, State};

use crate::app::VekaApp;
use crate::state::VekaState;
use crate::{VekaContext, VekaElement, build, context, guard, set_error, string, take};

/// A document of `veka_app_document_group`. Opaque: valid while its window is open.
pub struct VekaDocument {
    _private: u8,
}

/// Builds the editor of `doc`, called again when a state or the document changes. The element returned
/// is consumed by Veka.
pub type VekaDocumentEditorFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, doc: *mut VekaDocument, user: *mut c_void) -> *mut VekaElement,
>;

thread_local! {
    static TEXT: RefCell<CString> = RefCell::default();
    static BYTES: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn doc(d: *mut VekaDocument) -> Result<BytesDocument, String> {
    if d.is_null() {
        return Err("document NULL".into());
    }
    // SAFETY: contract of the API (a document given to the editor, still open).
    Ok(unsafe { BytesDocument::from_raw(d as *const c_void) })
}

/// Makes `app` a document app: its documents are files of the kind `type_name` (« Note »), with the
/// `count` extensions of `extensions` (without dot, the first for new files), shown by `editor`. Veka
/// gives the File menu and the rest. A new document is empty. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_document_group(
    app: *mut VekaApp,
    type_name: *const c_char,
    extensions: *const *const c_char,
    count: usize,
    editor: VekaDocumentEditorFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("application NULL".into());
        }
        let editor = editor.ok_or("veka_app_document_group : editor NULL")?;
        // SAFETY: contract of the API.
        let name = unsafe { string(type_name, "veka_app_document_group") }?.to_owned();
        let mut exts = Vec::with_capacity(count);
        for i in 0..count {
            // SAFETY: `count` valid texts (contract).
            let e = unsafe { string(*extensions.add(i), "veka_app_document_group") }?;
            exts.push(e.to_owned());
        }
        if exts.is_empty() {
            return Err("veka_app_document_group : no extension".into());
        }
        let refs: Vec<&str> = exts.iter().map(String::as_str).collect();
        let types = vec![ContentType::new(name, &refs)];
        let user = user as usize;
        // SAFETY: contract of the API.
        let a = unsafe { &mut *app };
        a.app = std::mem::take(&mut a.app).document_group_bytes(
            types,
            WindowDesc::new("Untitled").size(Size::new(720.0, 520.0)),
            Vec::new,
            move |d: BytesDocument| -> Element {
                // SAFETY: the C's function and `user`, valid as long as the app runs.
                let e = unsafe { editor(context(), d.as_raw() as *mut VekaDocument, user as *mut c_void) };
                // SAFETY: an element given by Veka.
                unsafe { take(e) }.unwrap_or_else(|_| {
                    set_error("the editor returned NULL (see the previous error)");
                    build("VStack", Default::default(), vec![]).expect("an empty stack")
                })
            },
        );
        Ok(0)
    })
}

/// The document's text (UTF-8, invalid bytes replaced). Valid until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn veka_document_text(d: *mut VekaDocument) -> *const c_char {
    guard(std::ptr::null(), || {
        let text = doc(d)?.text().replace('\0', " ");
        let c = CString::new(text).unwrap_or_default();
        Ok(TEXT.with(|t| {
            *t.borrow_mut() = c;
            t.borrow().as_ptr()
        }))
    })
}

/// Replaces the document's content by `text` (UTF-8, copied): the document is edited.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_document_set_text(d: *mut VekaDocument, text: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let text = unsafe { string(text, "veka_document_set_text") }?;
        doc(d)?.set_text(text);
        Ok(0)
    })
}

/// The document's bytes, `*len` of them. Valid until the next call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_document_bytes(d: *mut VekaDocument, len: *mut usize) -> *const u8 {
    guard(std::ptr::null(), || {
        let bytes = doc(d)?.bytes();
        Ok(BYTES.with(|b| {
            *b.borrow_mut() = bytes;
            let b = b.borrow();
            if !len.is_null() {
                // SAFETY: a valid pointer (contract).
                unsafe { *len = b.len() };
            }
            b.as_ptr()
        }))
    })
}

/// Replaces the document's content by the `len` bytes of `data` (copied).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_document_set_bytes(d: *mut VekaDocument, data: *const u8, len: usize) -> i32 {
    guard(-1, || {
        let bytes = if len == 0 {
            Vec::new()
        } else if data.is_null() {
            return Err("veka_document_set_bytes : data NULL".into());
        } else {
            // SAFETY: `len` readable bytes (contract).
            unsafe { std::slice::from_raw_parts(data, len) }.to_vec()
        };
        doc(d)?.set_bytes(bytes);
        Ok(0)
    })
}

/// A text state tied to the document's text, for a `veka_text_editor` or a `veka_text_field`: what is typed
/// edits the document. Called in the editor, in the same order each time, as `veka_state_new_*`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_document_text_state(_cx: *mut VekaContext, d: *mut VekaDocument) -> *mut VekaState {
    guard(std::ptr::null_mut(), || {
        let doc = doc(d)?;
        let now = doc.text();
        let state = State::new_with(|| now.clone());
        if state.with(|t| *t != now) {
            state.update_quietly(|t| *t = now);
        }
        state.on_write(move |t: &String| doc.set_text(t));
        Ok(state.to_bits() as usize as *mut VekaState)
    })
}
