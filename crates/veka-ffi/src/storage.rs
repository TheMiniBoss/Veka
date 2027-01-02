//! Settings that outlive the app, as SwiftUI's `@AppStorage` and `@SceneStorage`: states kept in the
//! app's `settings.json` (or the host app's own storage).
//!
//! `veka_app_storage_new_*` and `veka_scene_storage_new_*` are called where `veka_state_new_*` are, in
//! the same order each time, and give a state used as any other (`veka_toggle`, `veka_state_set_*`…).

use std::ffi::{CStr, c_char, c_void};

use veka_foundation::Color;
use veka_ui::{AppStorage, SceneStorage, State, StorageBackend, UserDefaults};

use crate::host::host_ref;
use crate::state::VekaState;
use crate::value::VekaColor;
use crate::{VekaContext, VekaHost, guard, string};

fn handle<T>(state: State<T>) -> *mut VekaState {
    state.to_bits() as usize as *mut VekaState
}

/// A stored state: the app's (`scene` false) or the window's.
fn stored<T: veka_ui::Storable>(
    scene: bool,
    key: *const c_char,
    initial: Result<T, String>,
    what: &str,
) -> *mut VekaState {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let key = unsafe { string(key, what) }?;
        let initial = initial?;
        Ok(handle(if scene {
            SceneStorage::new(key, initial)
        } else {
            AppStorage::new(key, initial)
        }))
    })
}

/// A C text (NULL: "").
fn text(p: *const c_char) -> Result<String, String> {
    if p.is_null() {
        return Ok(String::new());
    }
    // SAFETY: contract of the API (a valid text).
    unsafe { CStr::from_ptr(p) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| "text that is not UTF-8".into())
}

/// A whole number setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
/// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_new_int(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: i64,
) -> *mut VekaState {
    stored::<i64>(false, key, Ok(initial), "veka_app_storage_new_int")
}

/// A whole number value kept for this window under `key` (the tab it shows), found again when the window opens
/// again.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_scene_storage_new_int(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: i64,
) -> *mut VekaState {
    stored::<i64>(true, key, Ok(initial), "veka_scene_storage_new_int")
}

/// A number setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
/// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_new_number(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: f64,
) -> *mut VekaState {
    stored::<f64>(false, key, Ok(initial), "veka_app_storage_new_number")
}

/// A number value kept for this window under `key` (the tab it shows), found again when the window opens
/// again.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_scene_storage_new_number(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: f64,
) -> *mut VekaState {
    stored::<f64>(true, key, Ok(initial), "veka_scene_storage_new_number")
}

/// A boolean setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
/// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_new_bool(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: bool,
) -> *mut VekaState {
    stored::<bool>(false, key, Ok(initial), "veka_app_storage_new_bool")
}

/// A boolean value kept for this window under `key` (the tab it shows), found again when the window opens
/// again.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_scene_storage_new_bool(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: bool,
) -> *mut VekaState {
    stored::<bool>(true, key, Ok(initial), "veka_scene_storage_new_bool")
}

/// A color setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
/// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_new_color(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: VekaColor,
) -> *mut VekaState {
    stored::<Color>(false, key, Ok(Color::from(initial)), "veka_app_storage_new_color")
}

/// A color value kept for this window under `key` (the tab it shows), found again when the window opens
/// again.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_scene_storage_new_color(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: VekaColor,
) -> *mut VekaState {
    stored::<Color>(
        true,
        key,
        Ok(Color::from(initial)),
        "veka_scene_storage_new_color",
    )
}

/// A text (NULL: "") setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view
/// with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_new_string(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: *const c_char,
) -> *mut VekaState {
    stored::<String>(false, key, text(initial), "veka_app_storage_new_string")
}

/// A text (NULL: "") value kept for this window under `key` (the tab it shows), found again when the window opens
/// again.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_scene_storage_new_string(
    _cx: *mut VekaContext,
    key: *const c_char,
    initial: *const c_char,
) -> *mut VekaState {
    stored::<String>(true, key, text(initial), "veka_scene_storage_new_string")
}

/// Names the app (`"com.example.notes"`, UTF-8, copied): its settings are kept in `settings.json` in the
/// folder of its data. `veka_app_run` uses the name of the program when none is given. Returns 0, or -1
/// on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_set_id(id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "veka_app_set_id") }?;
        veka_ui::set_app_id(id);
        Ok(0)
    })
}

/// Forgets the setting `key` of the app: the views that keep it go back to their initial value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_storage_remove(key: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let key = unsafe { string(key, "veka_app_storage_remove") }?;
        UserDefaults::standard().remove(key);
        Ok(0)
    })
}

/// Returns once every change of the settings is written (before the host app quits).
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_flush() {
    UserDefaults::standard().flush();
}

/// Gives the stored settings (a JSON text) that the host kept last time, or NULL the first time. The text
/// is copied before the function returns.
pub type VekaStorageLoadFn = Option<unsafe extern "C" fn(user: *mut c_void) -> *const c_char>;
/// Keeps `contents` (UTF-8 JSON, valid during the call), all the settings, after each change.
pub type VekaStorageSaveFn = Option<unsafe extern "C" fn(contents: *const c_char, user: *mut c_void)>;

struct HostStorage {
    load: unsafe extern "C" fn(user: *mut c_void) -> *const c_char,
    save: unsafe extern "C" fn(contents: *const c_char, user: *mut c_void),
    user: *mut c_void,
}

impl StorageBackend for HostStorage {
    fn load(&self) -> Option<String> {
        // SAFETY: contract of `veka_app_storage_set_backend`.
        let p = unsafe { (self.load)(self.user) };
        if p.is_null() {
            return None;
        }
        // SAFETY: a valid text during the call (contract).
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }

    fn save(&self, contents: &str) {
        let Ok(c) = std::ffi::CString::new(contents) else {
            return;
        };
        // SAFETY: contract of `veka_app_storage_set_backend`.
        unsafe { (self.save)(c.as_ptr(), self.user) }
    }
}

/// Host mode: the settings are kept by the host app (its save system, a game's profile) instead of a
/// file. `load` is called now; `save` after each change. `user` is given back to both and stays valid as
/// long as the interface. Returns 0, or -1 on error.
// `user` is only given back to the C's own functions.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_storage_set_backend(
    load: VekaStorageLoadFn,
    save: VekaStorageSaveFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        let load = load.ok_or("veka_app_storage_set_backend: NULL load")?;
        let save = save.ok_or("veka_app_storage_set_backend: NULL save")?;
        veka_ui::set_standard_defaults(UserDefaults::with_backend(HostStorage { load, save, user }));
        Ok(0)
    })
}

/// Host mode: names the window of `host`'s view for `veka_scene_storage_new_*` (`"inventory"`, UTF-8,
/// copied). Views with the same id find the same values. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_set_scene_id(host: *mut VekaHost, id: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "veka_host_set_scene_id") }?;
        host_ref(host)?.set_scene_id(id);
        Ok(0)
    })
}
