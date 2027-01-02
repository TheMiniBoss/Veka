//! Plugins in a C host: load them (`veka_plugins_load`, `veka_plugin_load`) with the same checks as Veka's
//! own apps, then use their `.vk` functions and views in the host's `.vk` files, or their views directly from
//! C (`veka_plugin_view`).

use std::ffi::c_char;
use std::path::Path;

pub use veka_lang::Val;
use veka_project::library::Source;
use veka_project::semver::Version;
use veka_project::{InstalledPlugin, PluginLibrary, PluginManifest};
use veka_ui::schema::Value;

use crate::value::{VekaParam, VekaValue, params};
use crate::{VekaElement, boxed, guard, string, take_all};

/// Whether the safe mode asks to load no plugin (`VEKA_SAFE_MODE=1`).
fn safe_mode() -> bool {
    std::env::var_os("VEKA_SAFE_MODE").is_some_and(|v| !v.is_empty() && v != "0")
}

/// Loads these plugins; their errors (sentences) are returned.
fn load(plugins: &[InstalledPlugin]) -> Vec<String> {
    crate::install_plugin_views();
    let veka = Version::veka();
    let mut report = veka_app::plugins::Report::default();
    let mut ok = Vec::new();
    for p in plugins {
        match p.manifest.veka {
            Some(r) if !r.matches(veka) => report.errors.push(format!(
                "{} needs another version of Veka ({}), this one is {veka}",
                p.title(),
                r
            )),
            _ => ok.push(p.clone()),
        }
    }
    veka_app::plugins::load_plugins(&ok, &mut report);
    report.errors
}

// --- From Rust ------------------------------------------------------------------------------------------

/// Rust: loads the plugin whose package is the folder `dir`, like `veka_plugin_load`.
pub fn load_plugin(dir: &Path) -> Result<(), String> {
    if safe_mode() {
        return Err("safe mode (VEKA_SAFE_MODE): plugins are not loaded".into());
    }
    let text = std::fs::read_to_string(dir.join("plugin.vk"))
        .map_err(|e| format!("{}: no plugin.vk ({e})", dir.display()))?;
    let manifest = PluginManifest::parse(&text).map_err(|d| {
        let d: Vec<String> = d.iter().map(ToString::to_string).collect();
        format!("{}/plugin.vk: {}", dir.display(), d.join("; "))
    })?;
    result(load(&[InstalledPlugin {
        manifest,
        dir: dir.to_path_buf(),
        source: Source::Bundled,
    }]))
    .map(|_| ())
}

/// Rust: a view of a loaded plugin, like `veka_plugin_view`: `plugin_view("dock.Space", vec![("layout",
/// plugin_state(&layout))], panels)`. The values are `.vk` values (`Val::from("scene")`, `Val::Bool(false)`).
pub fn plugin_view(
    name: &str,
    args: Vec<(&str, Val)>,
    children: Vec<veka_ui::Element>,
) -> Result<veka_ui::Element, String> {
    crate::install_plugin_views();
    let args: Vec<(Option<String>, Val)> = args.into_iter().map(|(l, v)| (Some(l.to_string()), v)).collect();
    use veka_lang::System;
    match veka_app::plugins::PluginSystem.view(name, &args, children) {
        Some(r) => r,
        None => Err(format!("no loaded plugin has the view `{name}`")),
    }
}

/// Rust: a function of a loaded plugin, like `prefix.name(…)` in `.vk`: `plugin_call("dock.show",
/// vec![Val::from(layout), Val::from("scene")])`.
pub fn plugin_call(name: &str, args: Vec<Val>) -> Result<Val, String> {
    use veka_lang::System;
    match veka_app::plugins::PluginSystem.call(name, &args) {
        Some(r) => r,
        None => Err(format!("no loaded plugin has the function `{name}`")),
    }
}

/// Rust: a state given to a view of a plugin like `$name` in `.vk`: the plugin reads and changes it.
pub fn plugin_state<T: PluginState>(state: &veka_ui::State<T>) -> Val {
    Val::Binding(T::binding(*state))
}

/// The types of state a view of a plugin can read and change.
pub trait PluginState: Clone + 'static {
    #[doc(hidden)]
    fn to_value(self) -> Value;
    #[doc(hidden)]
    fn from_value(v: &Value) -> Option<Self>;
    #[doc(hidden)]
    fn binding(s: veka_ui::State<Self>) -> veka_ui::schema::Binding {
        let g = s;
        veka_ui::schema::Binding {
            get: std::rc::Rc::new(move || g.get().to_value()),
            set: std::rc::Rc::new(move |v| {
                if let Some(t) = Self::from_value(&v) {
                    s.set(t);
                }
            }),
        }
    }
}

impl PluginState for String {
    fn to_value(self) -> Value {
        Value::String(self.into())
    }
    fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::String(s) => Some(s.to_string()),
            _ => None,
        }
    }
}

impl PluginState for i64 {
    fn to_value(self) -> Value {
        Value::Int(self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        match *v {
            Value::Int(i) => Some(i),
            Value::Float(f) => Some(f as i64),
            _ => None,
        }
    }
}

impl PluginState for f64 {
    fn to_value(self) -> Value {
        Value::Float(self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        match *v {
            Value::Int(i) => Some(i as f64),
            Value::Float(f) => Some(f),
            _ => None,
        }
    }
}

impl PluginState for bool {
    fn to_value(self) -> Value {
        Value::Bool(self)
    }
    fn from_value(v: &Value) -> Option<Self> {
        match *v {
            Value::Bool(b) => Some(b),
            _ => None,
        }
    }
}

fn result(errors: Vec<String>) -> Result<i32, String> {
    if errors.is_empty() {
        Ok(0)
    } else {
        Err(errors.join("\n"))
    }
}

/// Loads the plugin whose package is the folder `dir` (its `plugin.vk` and its library), with the checks of
/// Veka's own apps: its interface (`abi`), the version of Veka it needs, and the safe mode (a plugin that
/// crashed Veka while loading is skipped once; `VEKA_SAFE_MODE=1` loads none). Its `.vk` functions and views
/// work in the `.vk` files loaded **after** it. A plugin already loaded is not loaded again.
///
/// Call it on the UI thread, before `veka_app_run` or `veka_host_new`. Returns 0, or -1 with the reason in
/// `veka_last_error`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_plugin_load(dir: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let dir = Path::new(unsafe { string(dir, "folder of the plugin") }?);
        load_plugin(dir).map(|()| 0)
    })
}

/// Loads every plugin of the folder `dir` (each package in its own folder, `dir/veka/dock/plugin.vk` or
/// `dir/dock/plugin.vk`), like `veka_plugin_load`; when two have the same id, the newest version. Returns 0
/// when all loaded, -1 otherwise: `veka_last_error` gives one reason per line, and the others are loaded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_plugins_load(dir: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: contract of the API.
        let dir = Path::new(unsafe { string(dir, "folder of the plugins") }?);
        if safe_mode() {
            return Err("safe mode (VEKA_SAFE_MODE): plugins are not loaded".into());
        }
        if !dir.is_dir() {
            return Err(format!("{}: not a folder", dir.display()));
        }
        let mut all = PluginLibrary::with_places(vec![(Source::Bundled, dir.to_path_buf())]).all();
        // The newest of each id.
        all.sort_by(|a, b| (&a.manifest.id, b.manifest.version).cmp(&(&b.manifest.id, a.manifest.version)));
        all.dedup_by(|b, a| a.manifest.id == b.manifest.id);
        result(load(&all))
    })
}

thread_local! {
    /// The text of the last `veka_plugin_call_text`.
    static CALLED: std::cell::RefCell<std::ffi::CString> = std::cell::RefCell::new(std::ffi::CString::default());
}

/// Calls the function `name` of a loaded plugin (`"prefix.name"`, `"dock.activate"`) with `count` arguments
/// (`veka_string`, `veka_number`, `veka_int`, `veka_bool`…) and gives its result as text: a text as it is,
/// a list one item per line, a number or a boolean written out. The text stays valid until the next call
/// (copy it to keep it). NULL with the reason in `veka_last_error` when the function is unknown or fails.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_plugin_call_text(
    name: *const c_char,
    args: *const VekaValue,
    count: usize,
) -> *const c_char {
    guard(std::ptr::null(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "name of the function") }?;
        if count > 0 && args.is_null() {
            return Err(format!("{name}: arguments NULL"));
        }
        let named: Vec<VekaParam> = (0..count)
            .map(|i| VekaParam {
                name: c"argument".as_ptr(),
                // SAFETY: `count` values (contract of the API).
                value: unsafe { *args.add(i) },
            })
            .collect();
        // SAFETY: the values given by the C code.
        let values = unsafe { params(named.as_ptr(), named.len()) }?;
        let vals: Vec<Val> = values.0.iter().map(|(_, v)| Val::from_binding(v)).collect();
        let text = match plugin_call(name, vals)? {
            Val::Str(s) => s.to_string(),
            Val::Array(items) => items
                .iter()
                .map(|v| match v {
                    Val::Str(s) => s.to_string(),
                    v => v.to_string(),
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Val::Unit => String::new(),
            v => v.to_string(),
        };
        let c = std::ffi::CString::new(text).map_err(|_| format!("{name}: a text with a NUL"))?;
        Ok(CALLED.with(|t| {
            *t.borrow_mut() = c;
            t.borrow().as_ptr()
        }))
    })
}

/// A view of a loaded plugin from C: `name` is `"prefix.Name"` (`"dock.Space"`), `params` its labelled
/// arguments (`veka_string`, `veka_number`, a state with `veka_state_value`…), `children` the views of its
/// block (consumed). NULL with the reason in `veka_last_error` when the view is unknown; an error of the
/// plugin while building is shown in red in place of the view.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_plugin_view(
    name: *const c_char,
    params_ptr: *const VekaParam,
    params_count: usize,
    children: *const *mut VekaElement,
    children_count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(children, children_count) }?;
        let name = unsafe { string(name, "name of the view") }?;
        let params = unsafe { params(params_ptr, params_count) }?;
        let mut args = Vec::new();
        for (label, value) in params.0.iter() {
            let v = match value {
                Value::Binding(b) => Val::Binding(b.clone()),
                Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::String(_)
                | Value::Enum(_)
                | Value::Color(_)
                | Value::Array(_) => Val::from_binding(value),
                _ => {
                    return Err(format!(
                        "{name}: `{label}`: a plugin view takes values and states only"
                    ));
                }
            };
            args.push((Some(label.to_string()), v));
        }
        use veka_lang::System;
        match veka_app::plugins::PluginSystem.view(name, &args, children) {
            Some(r) => r.map(boxed),
            None => Err(format!("no loaded plugin has the view `{name}`")),
        }
    })
}
