//! The `.vk` language from C: load a file, build its views, give it data (`VekaData`) and receive its events.

use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;
use std::rc::Rc;

use veka_lang::{Program, Val};

use crate::app::{VekaApp, VekaWindowDesc, window_desc};
use crate::{VekaElement, boxed, guard, set_error, string};

/// A loaded `.vk` file. Opaque; to free with `veka_vk_free`.
pub struct VekaVk {
    program: Program,
}

impl VekaVk {
    /// The functions and views of the loaded plugins (`veka_plugins_load`) work in the file.
    fn new(program: Program) -> Self {
        program.set_system(Rc::new(veka_app::plugins::PluginSystem));
        Self { program }
    }
}

/// A piece of data for (or from) a `.vk` file: number, text, boolean, array, record. Opaque. Those that C
/// creates belong to it until it gives them (`veka_data_push`, `veka_data_set`, `veka_vk_set_model` consume
/// them).
///
/// (On the Rust side, a `VekaData` pointer is a pointer to a `Val`.)
pub struct VekaData {
    _private: [u8; 0],
}

/// The kind of a `VekaData`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDataKind {
    None,
    Bool,
    Int,
    Float,
    String,
    Array,
    Record,
    /// Color, symbol, paint…: only readable as text.
    Other,
}

fn data(value: Val) -> *mut VekaData {
    Box::into_raw(Box::new(value)).cast()
}

fn lend(v: &Val) -> *const VekaData {
    (v as *const Val).cast()
}

unsafe fn take_data(d: *mut VekaData) -> Result<Val, String> {
    if d.is_null() {
        return Err("NULL data".into());
    }
    // SAFETY: obtained from `data` and not consumed yet (contract of the API).
    Ok(*unsafe { Box::from_raw(d.cast::<Val>()) })
}

unsafe fn borrow_data<'a>(d: *const VekaData) -> Option<&'a Val> {
    // SAFETY: `d` is NULL or valid data (contract of the API).
    unsafe { d.cast::<Val>().as_ref() }
}

unsafe fn borrow_data_mut<'a>(d: *mut VekaData) -> Option<&'a mut Val> {
    // SAFETY: `d` is NULL or data of the C side, not borrowed elsewhere (contract of the API).
    unsafe { d.cast::<Val>().as_mut() }
}

fn errors_text(p: &Program) -> Option<String> {
    let e: Vec<String> = p
        .errors()
        .iter()
        .filter(|d| d.is_error())
        .map(ToString::to_string)
        .collect();
    (!e.is_empty()).then(|| e.join("\n"))
}

/// Loads a `.vk` file from its text. NULL if the text has errors (`veka_last_error` gives them, one per line,
/// with their position).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_load(source: *const c_char) -> *mut VekaVk {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let source = unsafe { string(source, ".vk text") }?;
        let program = Program::new(source);
        match errors_text(&program) {
            Some(e) => Err(e),
            None => Ok(Box::into_raw(Box::new(VekaVk::new(program)))),
        }
    })
}

/// Loads a `.vk` file from the disk; its `import`s are relative to its folder.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_load_file(path: *const c_char) -> *mut VekaVk {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let path = PathBuf::from(unsafe { string(path, "path") }?);
        let source = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        // `import "@author/name"`: an add-on of the file's project; `Image(symbol:)`: its custom symbols.
        let imports = veka_project::loader_for_file(&path);
        // A wrong `.vkglyph` only loses its own symbols.
        let _ = veka_project::load_symbols_for_file(&path);
        let program = Program::with_loader(&source, veka_charts::schema::schema(), move |p| imports.load(p));
        // The views of plugins resolve their resources from the file's folder (`source_dir`).
        program.set_source_dir(path.parent().map(std::path::Path::to_path_buf));
        match errors_text(&program) {
            Some(e) => Err(e),
            None => Ok(Box::into_raw(Box::new(VekaVk::new(program)))),
        }
    })
}

/// Replaces the text of the file; the states of the views shown keep their values. Returns 0, or -1 if the
/// new text has errors (the old one then stays in place).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_reload(vk: *mut VekaVk, source: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let vk = unsafe { vk.as_ref() }.ok_or("NULL .vk file")?;
        let source = unsafe { string(source, ".vk text") }?;
        vk.program
            .reload(source)
            .map(|()| 0)
            .map_err(|e| e.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))
    })
}

/// The view `name` of the file, as an element (to give to a stack or to return from `body`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_view(vk: *mut VekaVk, name: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let vk = unsafe { vk.as_ref() }.ok_or("NULL .vk file")?;
        let name = unsafe { string(name, "name of the view") }?;
        if vk.program.module().view(name).is_none() {
            return Err(format!("no view `{name}` in the file"));
        }
        Ok(boxed(vk.program.view(name)))
    })
}

/// Gives its data to the file (`model` in the `.vk`); consumes `model`. The views shown are evaluated again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_set_model(vk: *mut VekaVk, model: *mut VekaData) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let model = unsafe { take_data(model) }?;
        let vk = unsafe { vk.as_ref() }.ok_or("NULL .vk file")?;
        vk.program.set_model(model);
        Ok(0)
    })
}

/// Receives an `emit` that no view of the file listens to. `value` is only valid during the call (NULL for an
/// event without a value).
pub type VekaVkEventFn = Option<
    unsafe extern "C" fn(
        view: *const c_char,
        event: *const c_char,
        value: *const VekaData,
        user: *mut c_void,
    ),
>;

/// Installs the event callback of the file (replaces the previous one).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_on_event(vk: *mut VekaVk, f: VekaVkEventFn, user: *mut c_void) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let vk = unsafe { vk.as_ref() }.ok_or("NULL .vk file")?;
        let f = f.ok_or("rappel NULL")?;
        let user = user as usize;
        vk.program.on_event(move |view, event, value| {
            let (view, event) = (cstring(view), cstring(event));
            let value = if matches!(value, Val::Unit) {
                std::ptr::null()
            } else {
                lend(value)
            };
            // SAFETY: function and `user` come from C; strings and value valid during the call.
            unsafe { f(view.as_ptr(), event.as_ptr(), value, user as *mut c_void) };
        });
        Ok(0)
    })
}

fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', " ")).unwrap_or_default()
}

/// Frees a `.vk` file (the views built already stay valid).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vk_free(vk: *mut VekaVk) {
    if !vk.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { Box::from_raw(vk) });
    }
}

/// Adds a window that shows the view `view` of the file `path`, hot reloaded in debug. Returns the loaded
/// file (for `veka_vk_set_model` and `veka_vk_on_event`), to free with `veka_vk_free`; NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_add_window_vk(
    app: *mut VekaApp,
    desc: *const VekaWindowDesc,
    path: *const c_char,
    view: *const c_char,
) -> *mut VekaVk {
    guard(std::ptr::null_mut(), || {
        if app.is_null() || desc.is_null() {
            return Err("NULL app or settings".into());
        }
        // SAFETY: contract of the API.
        let (app, d) = unsafe { (&mut *app, *desc) };
        let desc = unsafe { window_desc(&d) }?;
        let path = unsafe { string(path, "path") }?;
        let view = unsafe { string(view, "name of the view") }?;
        let program = app.app.window_vk_program(desc, path, view);
        Ok(Box::into_raw(Box::new(VekaVk { program })))
    })
}

// --- Data -------------------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn veka_data_int(v: i64) -> *mut VekaData {
    data(Val::Int(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_data_float(v: f64) -> *mut VekaData {
    data(Val::Float(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_data_bool(v: bool) -> *mut VekaData {
    data(Val::Bool(v))
}

/// A text (copied). NULL if `s` is not a UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_string(s: *const c_char) -> *mut VekaData {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        Ok(data(Val::from(unsafe { string(s, "text") }?)))
    })
}

/// An empty array (`veka_data_push` fills it).
#[unsafe(no_mangle)]
pub extern "C" fn veka_data_array() -> *mut VekaData {
    data(Val::from(Vec::new()))
}

/// An empty record (`veka_data_set` fills it).
#[unsafe(no_mangle)]
pub extern "C" fn veka_data_record() -> *mut VekaData {
    data(Val::record(Vec::<(&str, Val)>::new()))
}

/// Adds `item` at the end of the array `array`; consumes `item`. Returns 0, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_push(array: *mut VekaData, item: *mut VekaData) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let item = unsafe { take_data(item) }?;
        let array = unsafe { borrow_data_mut(array) }.ok_or("NULL array")?;
        match array {
            Val::Array(a) => {
                Rc::make_mut(a).push(item);
                Ok(0)
            }
            v => Err(format!(
                "veka_data_push: an array is expected, found {}",
                v.type_name()
            )),
        }
    })
}

/// Gives the value `value` to the field `key` of the record `record`; consumes `value`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_set(
    record: *mut VekaData,
    key: *const c_char,
    value: *mut VekaData,
) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let value = unsafe { take_data(value) }?;
        let key = unsafe { string(key, "field") }?;
        let record = unsafe { borrow_data_mut(record) }.ok_or("enregistrement NULL")?;
        if !matches!(record, Val::Record(_)) {
            return Err(format!(
                "veka_data_set: a record is expected, found {}",
                record.type_name()
            ));
        }
        *record = record.with(key, value);
        Ok(0)
    })
}

/// Frees data that C gave to nobody.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_free(d: *mut VekaData) {
    // SAFETY: contract of the API.
    drop(unsafe { take_data(d) });
}

/// The kind of `d` (`VEKA_DATA_KIND_NONE` for NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_kind(d: *const VekaData) -> VekaDataKind {
    // SAFETY: contract of the API.
    match unsafe { borrow_data(d) } {
        None | Some(Val::Unit) => VekaDataKind::None,
        Some(Val::Bool(_)) => VekaDataKind::Bool,
        Some(Val::Int(_)) => VekaDataKind::Int,
        Some(Val::Float(_)) => VekaDataKind::Float,
        Some(Val::Str(_)) => VekaDataKind::String,
        Some(Val::Array(_) | Val::Range(..)) => VekaDataKind::Array,
        Some(Val::Record(_)) => VekaDataKind::Record,
        Some(_) => VekaDataKind::Other,
    }
}

/// A number (integer or not); 0 otherwise.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_as_float(d: *const VekaData) -> f64 {
    // SAFETY: contract of the API.
    unsafe { borrow_data(d) }.and_then(Val::as_f64).unwrap_or(0.0)
}

/// An integer (a number is rounded towards zero); 0 otherwise.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_as_int(d: *const VekaData) -> i64 {
    // SAFETY: contract of the API.
    match unsafe { borrow_data(d) } {
        Some(Val::Int(i)) => *i,
        Some(v) => v.as_f64().map_or(0, |f| f as i64),
        None => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_as_bool(d: *const VekaData) -> bool {
    // SAFETY: contract of the API.
    unsafe { borrow_data(d) }.and_then(Val::as_bool).unwrap_or(false)
}

/// The data as text, copied into `buffer` (`size` bytes, final zero included). Returns the full length in
/// bytes (without the zero), even if it does not fit.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_text(d: *const VekaData, buffer: *mut c_char, size: usize) -> usize {
    // SAFETY: contract of the API.
    let text = unsafe { borrow_data(d) }
        .map(ToString::to_string)
        .unwrap_or_default();
    let bytes = text.as_bytes();
    if !buffer.is_null() && size > 0 {
        let n = bytes.len().min(size - 1);
        // SAFETY: `buffer` has `size` bytes (contract of the API).
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), buffer, n);
            *buffer.add(n) = 0;
        }
    }
    bytes.len()
}

/// The number of elements of an array (or of fields of a record); 0 otherwise.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_len(d: *const VekaData) -> usize {
    // SAFETY: contract of the API.
    match unsafe { borrow_data(d) } {
        Some(Val::Array(a)) => a.len(),
        Some(Val::Record(r)) => r.len(),
        Some(v @ Val::Range(..)) => v.items().map_or(0, |i| i.len()),
        _ => 0,
    }
}

/// The element `i` of an array, borrowed (valid as long as `d` is); NULL out of the array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_at(d: *const VekaData, i: usize) -> *const VekaData {
    // SAFETY: contract of the API.
    match unsafe { borrow_data(d) } {
        Some(Val::Array(a)) => a.get(i).map_or(std::ptr::null(), lend),
        _ => std::ptr::null(),
    }
}

/// The field `key` of a record, borrowed (valid as long as `d` is); NULL if it is missing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_data_get(d: *const VekaData, key: *const c_char) -> *const VekaData {
    // SAFETY: contract of the API.
    let Ok(key) = (unsafe { string(key, "field") }) else {
        set_error("veka_data_get: invalid field");
        return std::ptr::null();
    };
    match unsafe { borrow_data(d) } {
        Some(Val::Record(r)) => r
            .iter()
            .find(|(k, _)| &**k == key)
            .map_or(std::ptr::null(), |(_, v)| lend(v)),
        _ => std::ptr::null(),
    }
}
