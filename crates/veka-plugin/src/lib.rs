//! Write a Veka plugin in Rust.
//!
//! A plugin is a dynamic library (`crate-type = ["cdylib"]`) with a `plugin.vk` manifest. Veka loads it
//! when it starts, if the project activates it, and calls its entry function, written by
//! [`veka_plugin!`]:
//!
//! ```no_run
//! use veka_plugin::{Plugin, Value};
//!
//! fn init(plugin: &mut Plugin) -> Result<(), String> {
//!     // `.vk`: `hello.greet("Ada")` (the prefix is the plugin's)
//!     plugin.function("greet", |args| match args {
//!         [Value::Text(name)] => Ok(Value::Text(format!("Hello, {name}!"))),
//!         _ => Err("greet(name): one text expected".into()),
//!     })?;
//!     Ok(())
//! }
//!
//! veka_plugin::veka_plugin!(init);
//! ```
//!
//! A Rust plugin goes only through this crate, never through `veka-ui` directly: Veka has no stable Rust
//! interface, and the editor contains Veka statically. The C interface underneath is [`abi`]
//! (`veka_plugin.h`).

pub mod abi;

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use abi::{VekaPlugin, VekaPluginApi, VekaPluginCall, VekaPluginHost, VekaPluginValue};

/// A `.vk` value, as a plugin function receives and gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    /// No value: what a function without a result gives.
    #[default]
    Nothing,
    Bool(bool),
    Int(i64),
    Number(f64),
    Text(String),
    List(Vec<Value>),
    /// `{ name: value, … }`, in order.
    Record(Vec<(String, Value)>),
    /// A value this interface does not describe (a color, a view…). Given back, it becomes `Nothing`.
    Other,
}

impl Value {
    /// A number, whole or not.
    pub fn as_number(&self) -> Option<f64> {
        match *self {
            Value::Int(i) => Some(i as f64),
            Value::Number(n) => Some(n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    /// The field `name` of a record.
    pub fn field(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Record(f) => f.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v.into())
    }
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Number(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Text(v.into())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Text(v)
    }
}
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(v: Vec<T>) -> Self {
        Value::List(v.into_iter().map(Into::into).collect())
    }
}
impl From<()> for Value {
    fn from((): ()) -> Self {
        Value::Nothing
    }
}

type Function = dyn Fn(&[Value]) -> Result<Value, String>;

/// What the plugin keeps while Veka runs: its functions and what to do when Veka closes.
struct State {
    functions: Vec<*mut Registered>,
    on_shutdown: Vec<Box<dyn FnOnce()>>,
}

struct Registered {
    api: *const VekaPluginApi,
    function: Box<Function>,
}

/// The plugin being loaded: what [`veka_plugin!`]'s function receives to register its functions.
pub struct Plugin {
    api: *const VekaPluginApi,
    host: *mut VekaPluginHost,
    state: Box<State>,
}

impl Plugin {
    /// Registers the `.vk` function `name`, called as `prefix.name(…)` (the prefix is the plugin's:
    /// `prefix` in `plugin.vk`, or the second part of its id). It runs on the UI thread.
    pub fn function(
        &mut self,
        name: &str,
        f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
    ) -> Result<&mut Self, String> {
        let c = CString::new(name).map_err(|_| format!("`{name}`: no 0 byte in a name"))?;
        let reg = Box::into_raw(Box::new(Registered {
            api: self.api,
            function: Box::new(f),
        }));
        // SAFETY: `api` and `host` come from Veka for the time of the entry function.
        let ok =
            unsafe { ((*self.api).register_function)(self.host, c.as_ptr(), Some(trampoline), reg.cast()) };
        if !ok {
            // SAFETY: made just above, not given to Veka.
            drop(unsafe { Box::from_raw(reg) });
            return Err(format!(
                "the function `{name}` cannot be registered (an invalid or taken name)"
            ));
        }
        self.state.functions.push(reg);
        Ok(self)
    }

    /// Runs `f` once when Veka closes.
    pub fn on_shutdown(&mut self, f: impl FnOnce() + 'static) {
        self.state.on_shutdown.push(Box::new(f));
    }

    /// A message for the person running Veka.
    pub fn log(&self, message: &str) {
        self.log_at(abi::VEKA_PLUGIN_LOG_INFO, message);
    }

    /// A warning: something went wrong, the plugin goes on.
    pub fn warn(&self, message: &str) {
        self.log_at(abi::VEKA_PLUGIN_LOG_WARNING, message);
    }

    fn log_at(&self, level: u32, message: &str) {
        let c = CString::new(message.replace('\0', " ")).unwrap_or_default();
        // SAFETY: `api` and `host` come from Veka.
        unsafe { ((*self.api).log)(self.host, level, c.as_ptr()) }
    }

    /// A handle that asks Veka to evaluate the views again, from any thread (what the plugin's functions
    /// return changed, after work in the background).
    pub fn refresher(&self) -> Refresher {
        Refresher(Arc::new(RefresherInner {
            api: self.api,
            host: self.host,
        }))
    }
}

/// Asks Veka to evaluate the views again ([`Plugin::refresher`]).
#[derive(Clone)]
pub struct Refresher(Arc<RefresherInner>);

struct RefresherInner {
    api: *const VekaPluginApi,
    host: *mut VekaPluginHost,
}

// SAFETY: `request_refresh` may be called from any thread, and Veka keeps the table and the host while the
// plugin is loaded (until the process ends).
unsafe impl Send for RefresherInner {}
unsafe impl Sync for RefresherInner {}

impl Refresher {
    pub fn refresh(&self) {
        // SAFETY: see above.
        unsafe { ((*self.0.api).request_refresh)(self.0.host) }
    }
}

impl std::fmt::Debug for Refresher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Refresher")
    }
}

impl std::fmt::Debug for Plugin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Plugin").finish_non_exhaustive()
    }
}

/// Writes the entry function `veka_plugin_entry` of the plugin, which calls `init` to register its
/// functions. `init` returns an error (a sentence) to refuse loading.
#[macro_export]
macro_rules! veka_plugin {
    ($init:path) => {
        /// The entry of the plugin, called by Veka once, when it loads it.
        ///
        /// # Safety
        /// Called by Veka only, with its table of functions.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn veka_plugin_entry(
            api: *const $crate::abi::VekaPluginApi,
            api_abi: u32,
            out: *mut $crate::abi::VekaPlugin,
        ) -> i32 {
            // SAFETY: the arguments come from Veka.
            unsafe { $crate::__entry(api, api_abi, out, $init) }
        }
    };
}

#[doc(hidden)]
/// # Safety
/// `api` and `out` come from Veka (`veka_plugin_entry`).
pub unsafe fn __entry(
    api: *const VekaPluginApi,
    api_abi: u32,
    out: *mut VekaPlugin,
    init: fn(&mut Plugin) -> Result<(), String>,
) -> i32 {
    if api.is_null() || out.is_null() || !abi::abi_accepts(api_abi, abi::VEKA_PLUGIN_ABI) {
        // Veka refuses it before calling, from `plugin.vk`; this one is not meant for this Veka.
        return 1;
    }
    // SAFETY: checked above; Veka owns `out` during the call.
    let out = unsafe { &mut *out };
    let mut plugin = Plugin {
        api,
        host: out.host,
        state: Box::new(State {
            functions: Vec::new(),
            on_shutdown: Vec::new(),
        }),
    };
    let result = catch_unwind(AssertUnwindSafe(|| init(&mut plugin)));
    let message = match result {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(p) => Some(format!("the plugin panicked while loading: {}", panic_text(&*p))),
    };
    if let Some(m) = message {
        plugin.log_at(abi::VEKA_PLUGIN_LOG_ERROR, &m);
        // Veka forgets the functions of a refused plugin: they can be freed.
        // SAFETY: the plugin's own state.
        unsafe { free(&plugin.state) };
        return 1;
    }
    out.abi = abi::VEKA_PLUGIN_ABI;
    out.user = Box::into_raw(plugin.state).cast();
    out.shutdown = Some(shutdown);
    0
}

unsafe extern "C" fn shutdown(user: *mut c_void) {
    if user.is_null() {
        return;
    }
    // SAFETY: made by `__entry` with `Box::into_raw`, called once by Veka.
    let mut state = unsafe { Box::from_raw(user.cast::<State>()) };
    for f in std::mem::take(&mut state.on_shutdown) {
        let _ = catch_unwind(AssertUnwindSafe(f));
    }
    // SAFETY: Veka calls no function of the plugin after `shutdown`.
    unsafe { free(&state) };
}

/// # Safety
/// Veka no longer calls the functions of `state`.
unsafe fn free(state: &State) {
    for f in &state.functions {
        // SAFETY: made by `Plugin::function` with `Box::into_raw`.
        drop(unsafe { Box::from_raw(*f) });
    }
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(no message)".into())
}

unsafe extern "C" fn trampoline(user: *mut c_void, call: *mut VekaPluginCall) {
    // SAFETY: `user` is the `Registered` given to `register_function`, alive while the plugin is loaded.
    let reg = unsafe { &*user.cast::<Registered>() };
    // SAFETY: the table and the call come from Veka for the time of this call.
    let api = unsafe { &*reg.api };
    let args: Vec<Value> = (0..unsafe { (api.arg_count)(call) })
        .map(|i| unsafe { read(api, call, (api.arg)(call, i)) })
        .collect();
    let result = catch_unwind(AssertUnwindSafe(|| (reg.function)(&args)));
    let result = match result {
        Ok(r) => r,
        Err(p) => Err(format!("the plugin panicked: {}", panic_text(&*p))),
    };
    match result {
        Ok(v) => unsafe {
            let made = write(api, call, &v);
            (api.set_result)(call, made);
        },
        Err(e) => {
            let c = CString::new(e.replace('\0', " ")).unwrap_or_default();
            unsafe { (api.set_error)(call, c.as_ptr()) }
        }
    }
}

/// # Safety
/// `call` and `v` come from Veka for the time of the call.
unsafe fn read(api: &VekaPluginApi, call: *mut VekaPluginCall, v: *const VekaPluginValue) -> Value {
    if v.is_null() {
        return Value::Nothing;
    }
    let text = |p: *const c_char, len: usize| -> String {
        if p.is_null() {
            return String::new();
        }
        // SAFETY: Veka gives `len` bytes of UTF-8.
        let bytes = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), len) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    // SAFETY: valid during the call.
    unsafe {
        match (api.kind)(call, v) {
            abi::VEKA_PLUGIN_KIND_NOTHING => Value::Nothing,
            abi::VEKA_PLUGIN_KIND_BOOL => Value::Bool((api.get_bool)(call, v)),
            abi::VEKA_PLUGIN_KIND_INT => Value::Int((api.get_int)(call, v)),
            abi::VEKA_PLUGIN_KIND_NUMBER => Value::Number((api.get_number)(call, v)),
            abi::VEKA_PLUGIN_KIND_STRING => {
                let mut len = 0;
                let p = (api.get_string)(call, v, &mut len);
                Value::Text(text(p, len))
            }
            abi::VEKA_PLUGIN_KIND_LIST => Value::List(
                (0..(api.len)(call, v))
                    .map(|i| read(api, call, (api.item)(call, v, i)))
                    .collect(),
            ),
            abi::VEKA_PLUGIN_KIND_RECORD => Value::Record(
                (0..(api.len)(call, v))
                    .map(|i| {
                        let mut len = 0;
                        let k = (api.key)(call, v, i, &mut len);
                        (text(k, len), read(api, call, (api.item)(call, v, i)))
                    })
                    .collect(),
            ),
            _ => Value::Other,
        }
    }
}

/// # Safety
/// `call` comes from Veka for the time of the call.
unsafe fn write(api: &VekaPluginApi, call: *mut VekaPluginCall, v: &Value) -> *mut VekaPluginValue {
    // SAFETY: valid during the call.
    unsafe {
        match v {
            Value::Nothing | Value::Other => (api.new_nothing)(call),
            Value::Bool(b) => (api.new_bool)(call, *b),
            Value::Int(i) => (api.new_int)(call, *i),
            Value::Number(n) => (api.new_number)(call, *n),
            Value::Text(s) => (api.new_string)(call, s.as_ptr().cast(), s.len()),
            Value::List(items) => {
                let list = (api.new_list)(call);
                for it in items {
                    let item = write(api, call, it);
                    (api.list_push)(call, list, item);
                }
                list
            }
            Value::Record(fields) => {
                let rec = (api.new_record)(call);
                for (k, it) in fields {
                    let item = write(api, call, it);
                    let key = CString::new(k.replace('\0', " ")).unwrap_or_default();
                    (api.record_set)(call, rec, key.as_ptr(), item);
                }
                rec
            }
        }
    }
}

/// The text of a C string from Veka (for plugins that use [`abi`] directly).
///
/// # Safety
/// `p` is null or a valid string ending with a 0.
pub unsafe fn c_str<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    // SAFETY: see above.
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}
