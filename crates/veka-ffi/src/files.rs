//! Control groups and the Open and Save dialogs of the system in C. Each modifier takes `element`
//! (consumed) and gives it back with the modifier. Callbacks get the context and `user`; `user` must stay
//! valid while the view exists.

use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;

use veka_ui::ContentType;
use veka_ui::views::{Bind, ControlGroup, ControlGroupStyle};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, string, take, take_all};

/// The look of a `veka_control_group`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaControlGroupStyle {
    /// Joined buttons in one frame.
    Automatic = 0,
    /// Joined, as the back and forward buttons of a toolbar.
    Navigation = 1,
    /// Buttons apart, each in its own frame.
    Palette = 2,
}

/// The paths chosen in the Open dialog (`count`, UTF-8, valid during the call).
pub type VekaFilesFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, paths: *const *const c_char, count: usize, user: *mut c_void),
>;

/// The path written by the Save dialog (UTF-8, valid during the call), or NULL and `error` on failure.
pub type VekaSavedFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, path: *const c_char, error: *const c_char, user: *mut c_void),
>;

/// The bytes to save: write their length in `len` and return them (they must stay valid until the next
/// call); NULL to give up with an error.
pub type VekaBytesFn = Option<unsafe extern "C" fn(len: *mut usize, user: *mut c_void) -> *const u8>;

/// A group of related controls, as SwiftUI's `ControlGroup`: the `count` `items` (consumed), usually
/// buttons, side by side in one frame. In a menu of the system, its buttons become lines.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_control_group(
    items: *const *mut VekaElement,
    count: usize,
    style: VekaControlGroupStyle,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let items = unsafe { take_all(items, count) }?;
        let style = match style {
            VekaControlGroupStyle::Automatic => ControlGroupStyle::Automatic,
            VekaControlGroupStyle::Navigation => ControlGroupStyle::Navigation,
            VekaControlGroupStyle::Palette => ControlGroupStyle::Palette,
        };
        Ok(boxed(ControlGroup(items).control_group_style(style)))
    })
}

/// Shows the Open dialog of the system when `is_presented` (a boolean state) becomes true, as SwiftUI's
/// `.fileImporter`: for files with one of the `count` `extensions` (`"png"`; 0: any file), one or more
/// (`multiple`). `done` gets the chosen paths; it is not called when the user cancels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_file_importer(
    element: *mut VekaElement,
    is_presented: *mut VekaState,
    extensions: *const *const c_char,
    count: usize,
    multiple: bool,
    done: VekaFilesFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let done = done.ok_or("veka_file_importer : fonction NULL")?;
        let mut allowed = Vec::new();
        for i in 0..count {
            // SAFETY: `count` strings at `extensions`, by the contract of the API.
            let ext = unsafe { string(*extensions.add(i), "veka_file_importer : extensions") }?;
            allowed.push(ContentType::new(ext.to_uppercase(), &[ext]));
        }
        let s = state::<bool>(is_presented)?;
        let user = user as usize;
        Ok(boxed(e.file_importer(
            Bind::from(s),
            allowed,
            multiple,
            move |r| {
                let Ok(paths) = r else { return };
                let c: Vec<CString> = paths.iter().map(|p| path_string(p)).collect();
                let ptrs: Vec<*const c_char> = c.iter().map(|s| s.as_ptr()).collect();
                // SAFETY: function and `user` given by the C, valid while the view exists.
                unsafe { done(context(), ptrs.as_ptr(), ptrs.len(), user as *mut c_void) };
            },
        )))
    })
}

/// Shows the Save dialog of the system when `is_presented` (a boolean state) becomes true, as SwiftUI's
/// `.fileExporter`, proposing `default_name` with the `extension` (`"txt"`), then writes there the bytes
/// that `contents` gives. `done` (may be NULL) gets the path written, or the error; it is not called
/// when the user cancels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_file_exporter(
    element: *mut VekaElement,
    is_presented: *mut VekaState,
    extension: *const c_char,
    default_name: *const c_char,
    contents: VekaBytesFn,
    done: VekaSavedFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let contents = contents.ok_or("veka_file_exporter : contents NULL")?;
        // SAFETY: contract of the API.
        let ext = unsafe { string(extension, "veka_file_exporter : extension") }?;
        let name = unsafe { string(default_name, "veka_file_exporter : default_name") }?.to_owned();
        let s = state::<bool>(is_presented)?;
        let user = user as usize;
        let read = move || {
            let mut len = 0usize;
            // SAFETY: function and `user` given by the C; `len` bytes at the pointer it returns.
            let data = unsafe { contents(&mut len, user as *mut c_void) };
            if data.is_null() {
                return Err("veka_file_exporter : contents a renvoyé NULL".to_owned());
            }
            Ok(if len == 0 {
                Vec::new()
            } else {
                // SAFETY: as above.
                unsafe { std::slice::from_raw_parts(data, len) }.to_vec()
            })
        };
        let on_done = move |r: Result<PathBuf, String>| {
            let Some(done) = done else { return };
            let (path, error) = match r {
                Ok(p) => (Some(path_string(&p)), None),
                Err(e) => (None, Some(CString::new(e).unwrap_or_default())),
            };
            let ptr = |s: &Option<CString>| s.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
            // SAFETY: function and `user` given by the C, valid while the view exists.
            unsafe { done(context(), ptr(&path), ptr(&error), user as *mut c_void) };
        };
        let content_type = ContentType::new(ext.to_uppercase(), &[ext]);
        Ok(boxed(e.file_exporter_bytes(
            Bind::from(s),
            read,
            content_type,
            name,
            on_done,
        )))
    })
}

fn path_string(p: &std::path::Path) -> CString {
    CString::new(p.to_string_lossy().into_owned()).unwrap_or_default()
}
