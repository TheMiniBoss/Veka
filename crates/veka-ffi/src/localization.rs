//! Translations and the language of the interface: `.vktrad` catalogs (the JSON of Apple's
//! `.xcstrings`), as SwiftUI's string catalogs.
//!
//! Once a catalog is loaded, `veka_text`, `veka_button` and the other titles show the translation of
//! their text in the language of the system, when the catalog has one.

use std::cell::RefCell;
use std::ffi::{CString, c_char};

use veka_ui::{Locale, StringCatalog};

use crate::host::host_ref;
use crate::{VekaElement, VekaHost, boxed, guard, string, take};

thread_local! {
    static TEXT: RefCell<CString> = RefCell::new(CString::default());
}

/// Adds the translations of the `.vktrad` (or `.xcstrings`) file at `path` (UTF-8). 0, or -1 with
/// `veka_last_error` when the file can't be read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_strings_load(path: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let path = unsafe { string(path, "veka_strings_load") }?;
        veka_ui::add_string_catalog(StringCatalog::load(path)?);
        Ok(0)
    })
}

/// Adds the translations of `json`, the text of a `.vktrad` file (UTF-8, copied). 0, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_strings_load_source(json: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let json = unsafe { string(json, "veka_strings_load_source") }?;
        veka_ui::add_string_catalog(StringCatalog::parse(json)?);
        Ok(0)
    })
}

/// Forgets every catalog.
#[unsafe(no_mangle)]
pub extern "C" fn veka_strings_clear() {
    veka_ui::clear_string_catalogs();
}

/// The translation of `key` (UTF-8) in the language of the system, or `key` itself. Valid until the next
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_localized(key: *const c_char) -> *const c_char {
    guard(std::ptr::null(), || {
        // SAFETY: contract of the API.
        let key = unsafe { string(key, "veka_localized") }?;
        let text = veka_ui::translation(key).unwrap_or_else(|| key.to_owned());
        let c = CString::new(text.replace('\0', " ")).unwrap_or_default();
        Ok(TEXT.with(|t| {
            *t.borrow_mut() = c;
            t.borrow().as_ptr()
        }))
    })
}

/// A text shown as it is, never translated (a name, a value), as SwiftUI's `Text(verbatim:)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_verbatim(content: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let content = unsafe { string(content, "veka_text_verbatim") }?;
        Ok(boxed(veka_ui::views::Text(veka_ui::Verbatim(content))))
    })
}

/// The views inside `element` (consumed) speak `identifier` (`"fr-FR"`, `"ar"`): their texts are
/// translated and they read right to left for Arabic or Hebrew. Texts are translated when they are made,
/// so only those of the components below it change.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_locale(
    element: *mut VekaElement,
    identifier: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        let id = unsafe { string(identifier, "veka_locale") }?;
        Ok(boxed(element.locale(Locale::new(id))))
    })
}

/// The language of the system for a host app (`"fr-FR"`): its texts and formats follow it. 0, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_set_locale(host: *mut VekaHost, identifier: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(identifier, "veka_host_set_locale") }?;
        host_ref(host)?.set_locale(id);
        Ok(0)
    })
}
