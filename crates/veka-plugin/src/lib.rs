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
pub mod veka;

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use abi::{VekaPlugin, VekaPluginApi, VekaPluginBinding, VekaPluginCall, VekaPluginHost, VekaPluginValue};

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
    views: Vec<*mut RegisteredView>,
    on_shutdown: Vec<Box<dyn FnOnce()>>,
}

type ViewFn = dyn Fn(&mut ViewCall) -> Result<Element, String>;

struct RegisteredView {
    api: *const VekaPluginApi,
    build: Box<ViewFn>,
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

    /// Whether this Veka lets plugins build views (plugin interface 1.1 and the table of `veka.h`).
    pub fn can_build_views(&self) -> bool {
        !VEKA.load(Ordering::Acquire).is_null()
    }

    /// Registers the view `Name` (a capital letter first), written `prefix.Name(label: value, …) { … }` in
    /// a `.vk`. `build` reads the arguments and the child views of the call, and builds the element with
    /// [`veka()`], the functions of `veka.h`. It runs on the UI thread each time the view is evaluated,
    /// inside its own component: the states it makes (`state_new_…`) belong to that view.
    pub fn view(
        &mut self,
        name: &str,
        build: impl Fn(&mut ViewCall) -> Result<Element, String> + 'static,
    ) -> Result<&mut Self, String> {
        if VEKA.load(Ordering::Acquire).is_null() {
            return Err("this Veka cannot build the views of plugins (plugin interface 1.1 needed)".into());
        }
        let c = CString::new(name).map_err(|_| format!("`{name}`: no 0 byte in a name"))?;
        let reg = Box::into_raw(Box::new(RegisteredView {
            api: self.api,
            build: Box::new(build),
        }));
        // SAFETY: `api` and `host` come from Veka for the time of the entry function; `register_view`
        // is there (checked by `VEKA`).
        let ok =
            unsafe { ((*self.api).register_view)(self.host, c.as_ptr(), Some(view_trampoline), reg.cast()) };
        if !ok {
            // SAFETY: made just above, not given to Veka.
            drop(unsafe { Box::from_raw(reg) });
            return Err(format!(
                "the view `{name}` cannot be registered (a capital letter first, or a taken name)"
            ));
        }
        self.state.views.push(reg);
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
            views: Vec::new(),
            on_shutdown: Vec::new(),
        }),
    };
    // Interface 1.1: the table of `veka.h`, when this Veka gives one.
    // SAFETY: `api` comes from Veka; the field is read only when `size` covers it.
    unsafe {
        let has_views = api_abi & 0xffff >= 1
            && (*api).size as usize
                >= std::mem::offset_of!(VekaPluginApi, binding_update) + size_of::<usize>();
        let table = if has_views {
            ((*api).veka)(out.host)
        } else {
            std::ptr::null()
        };
        VEKA.store(table.cast_mut().cast(), Ordering::Release);
        // Interface 1.2: the children that are views of plugins.
        let child_calls = api_abi & 0xffff >= 2
            && (*api).size as usize >= std::mem::offset_of!(VekaPluginApi, view_name) + size_of::<usize>();
        CHILD_CALLS.store(child_calls, Ordering::Release);
        // Interface 1.3: nested declarations, `source_dir` and `project_dir`.
        let nested = api_abi & 0xffff >= 3
            && (*api).size as usize >= std::mem::offset_of!(VekaPluginApi, project_dir) + size_of::<usize>();
        NESTED.store(nested, Ordering::Release);
        // Interface 1.4: GPU views.
        let gpu = api_abi & 0xffff >= 4
            && (*api).size as usize >= std::mem::offset_of!(VekaPluginApi, gpu_redraw) + size_of::<usize>();
        GPU_REDRAW.store(
            if gpu {
                (*api).gpu_redraw as *mut ()
            } else {
                std::ptr::null_mut()
            },
            Ordering::Release,
        );
        // Interface 1.5: Veka Editor.
        let editor = api_abi & 0xffff >= 5
            && (*api).size as usize
                >= std::mem::offset_of!(VekaPluginApi, on_project_close) + size_of::<usize>();
        if editor {
            editor::EDITOR_HOST.store(out.host.cast(), Ordering::Release);
            editor::EDITOR_API.store(api.cast_mut(), Ordering::Release);
        }
    }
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
    for v in &state.views {
        // SAFETY: made by `Plugin::view` with `Box::into_raw`.
        drop(unsafe { Box::from_raw(*v) });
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
            abi::VEKA_PLUGIN_KIND_BINDING
                if (api.size as usize) > std::mem::offset_of!(VekaPluginApi, binding_get) =>
            {
                read(api, call, (api.binding_get)(call, v))
            }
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

// --- Views (interface 1.1) ---------------------------------------------------------------------------------

/// The table of `veka.h`, set by the entry function.
static VEKA: AtomicPtr<veka::VekaApi> = AtomicPtr::new(std::ptr::null_mut());
/// Whether Veka gives `child_call` and `view_name` (plugin interface 1.2).
static CHILD_CALLS: AtomicBool = AtomicBool::new(false);
/// Whether Veka gives the children of declared views, `source_dir` and `project_dir` (interface 1.3).
static NESTED: AtomicBool = AtomicBool::new(false);
/// `gpu_redraw` of the table (interface 1.4), null before.
static GPU_REDRAW: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

/// The functions of `veka.h` (`veka().vstack(…)` is `veka_vstack(…)`), to build views. Their rules are
/// those of `veka.h`: an element given to a function is consumed, a string is UTF-8 ending with a 0.
///
/// # Panics
/// When this Veka gives no table (before interface 1.1): [`Plugin::view`] refuses to register then.
pub fn veka() -> &'static veka::VekaApi {
    let p = VEKA.load(Ordering::Acquire);
    assert!(!p.is_null(), "this Veka cannot build the views of plugins");
    // SAFETY: given by Veka, alive until the process ends.
    unsafe { &*p }
}

impl veka::VekaApi {
    /// Whether this Veka has the function at `offset` (`std::mem::offset_of!(VekaApi, vstack)`): a newer
    /// `veka.h` may have functions an older Veka lacks.
    pub fn has(&self, offset: usize) -> bool {
        offset < self.size
    }
}

/// An action of `veka.h` (`VekaValue`) that runs `f` on the UI thread: `f` is dropped when Veka no longer
/// needs the action. Give it to one element only.
pub fn action(f: impl Fn() + 'static) -> veka::VekaValue {
    type F = Box<dyn Fn()>;
    unsafe extern "C" fn run(_: *mut veka::VekaContext, user: *mut c_void) {
        // SAFETY: the `F` below, alive until `free`.
        let f = unsafe { &*user.cast::<F>() };
        let _ = catch_unwind(AssertUnwindSafe(f));
    }
    unsafe extern "C" fn free(user: *mut c_void) {
        // SAFETY: made below, freed once by Veka.
        drop(unsafe { Box::from_raw(user.cast::<F>()) });
    }
    let user: *mut F = Box::into_raw(Box::new(Box::new(f)));
    // SAFETY: Veka calls `run` with `user`, then `free` once.
    unsafe { (veka().action_owned)(Some(run), user.cast(), Some(free)) }
}

/// An element of `veka.h` (`VekaElement *`) owned by the plugin: freed when dropped, unless it is given to
/// Veka ([`Element::into_raw`] to a function of [`veka()`], or as the result of a view).
#[derive(Debug)]
pub struct Element(NonNull<veka::VekaElement>);

impl Element {
    /// Takes an element made by a function of [`veka()`] (`None` when null: the function failed, see
    /// `last_error`).
    ///
    /// # Safety
    /// `p` is null or an element not given to Veka yet, and owned by no one else.
    pub unsafe fn from_raw(p: *mut veka::VekaElement) -> Option<Element> {
        NonNull::new(p).map(Element)
    }

    /// The element, for a function of [`veka()`] that consumes it.
    pub fn into_raw(self) -> *mut veka::VekaElement {
        let p = self.0.as_ptr();
        std::mem::forget(self);
        p
    }

    /// The text of the last error of `veka.h` on this thread.
    pub fn last_error() -> String {
        // SAFETY: a function of the table without arguments.
        unsafe { c_str((veka().last_error)()) }
            .unwrap_or("unknown error")
            .to_string()
    }

    /// `veka().text(…)`.
    pub fn text(s: &str) -> Element {
        let c = CString::new(s.replace('\0', " ")).unwrap_or_default();
        // SAFETY: a string ending with a 0; the result is owned.
        unsafe { Element::from_raw((veka().text)(c.as_ptr())) }.expect("veka_text")
    }

    /// `veka().vstack(…)` / `hstack` / `zstack` with these items (consumed).
    pub fn vstack(spacing: f32, items: Vec<Element>) -> Element {
        Self::stack(veka().vstack, spacing, items)
    }

    pub fn hstack(spacing: f32, items: Vec<Element>) -> Element {
        Self::stack(veka().hstack, spacing, items)
    }

    fn stack(
        f: unsafe extern "C" fn(f32, *const *mut veka::VekaElement, usize) -> *mut veka::VekaElement,
        spacing: f32,
        items: Vec<Element>,
    ) -> Element {
        let raw: Vec<*mut veka::VekaElement> = items.into_iter().map(Element::into_raw).collect();
        // SAFETY: `raw.len()` elements, all consumed by the function.
        unsafe { Element::from_raw(f(spacing, raw.as_ptr(), raw.len())) }.expect("veka stack")
    }

    /// A button that runs `action` when clicked (on the UI thread).
    pub fn button(title: &str, action: impl Fn() + 'static) -> Element {
        let title = CString::new(title.replace('\0', " ")).unwrap_or_default();
        let v = veka();
        // SAFETY: the strings outlive the call; the action is consumed by the element.
        unsafe {
            let params = [
                veka::VekaParam {
                    name: c"title".as_ptr(),
                    value: (v.string)(title.as_ptr()),
                },
                veka::VekaParam {
                    name: c"action".as_ptr(),
                    value: self::action(action),
                },
            ];
            Element::from_raw((v.element)(
                c"Button".as_ptr(),
                params.as_ptr(),
                params.len(),
                std::ptr::null(),
                0,
            ))
        }
        .expect("veka_element(Button)")
    }

    /// Apply a named design token through the host schema, e.g. design_token("padding", "all", "medium").
    pub fn design_token(self, modifier: &str, param: &str, token: &str) -> Result<Element, String> {
        let name = |s: &str| CString::new(s).map_err(|_| "Unexpected NUL in design token".to_owned());
        let (modifier, param, token) = (name(modifier)?, name(param)?, name(token)?);
        // SAFETY: all strings and the parameter live through the synchronous host call.
        self.map(|el| unsafe {
            let p = veka::VekaParam {
                name: param.as_ptr(),
                value: (veka().enum_)(token.as_ptr()),
            };
            (veka().modifier)(el, modifier.as_ptr(), &p, 1)
        })
    }
    /// Applies a modifier of `veka.h` that consumes the element and gives a new one:
    /// `el.map(|p| unsafe { (veka().padding)(p, 8.0) })`.
    pub fn map(
        self,
        f: impl FnOnce(*mut veka::VekaElement) -> *mut veka::VekaElement,
    ) -> Result<Element, String> {
        let p = f(self.into_raw());
        // SAFETY: what a function of the table gave.
        unsafe { Element::from_raw(p) }.ok_or_else(Element::last_error)
    }
}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: owned, not given to Veka.
        unsafe { (veka().element_free)(self.0.as_ptr()) }
    }
}

/// One evaluation of a view of the plugin: its arguments and its child views.
pub struct ViewCall {
    api: *const VekaPluginApi,
    call: *mut VekaPluginCall,
    args: Vec<(Option<String>, Value)>,
}

impl ViewCall {
    /// The arguments, in order, with their labels (`layout` in `layout: $x`). A `$state` gives its
    /// current value; [`ViewCall::binding`] keeps it to change it.
    pub fn args(&self) -> &[(Option<String>, Value)] {
        &self.args
    }

    /// The argument labelled `label`.
    pub fn arg(&self, label: &str) -> Option<&Value> {
        self.args
            .iter()
            .find(|(l, _)| l.as_deref() == Some(label))
            .map(|(_, v)| v)
    }

    /// The `$state` given as `label` (`None`: no such argument, or not a `$state`).
    pub fn binding(&self, label: &str) -> Option<Binding> {
        let index = self.args.iter().position(|(l, _)| l.as_deref() == Some(label))?;
        // SAFETY: the table and the call come from Veka for the time of this call.
        unsafe {
            let api = &*self.api;
            let b = (api.binding_retain)(self.call, (api.arg)(self.call, index));
            NonNull::new(b).map(|b| Binding { api: self.api, b })
        }
    }

    /// For each child of the block `{ … }`, in order: its name and arguments when it is a view of a plugin
    /// (`dock.Panel(id: "scene") { … }`), `None` for another view. The children can be taken before or
    /// after. Empty when Veka is older than plugin interface 1.2.
    pub fn child_views(&self) -> Vec<Option<ChildView>> {
        if !CHILD_CALLS.load(Ordering::Acquire) {
            return Vec::new();
        }
        // SAFETY: see `binding`; `child_call` is there (interface 1.2, checked above).
        unsafe { child_views(&*self.api, self.call, NESTED.load(Ordering::Acquire)) }
    }

    /// The folder of the `.vk` file that wrote this view, to resolve its relative resources (`None`: unknown,
    /// like a `.vk` embedded in the executable, or a Veka older than plugin interface 1.3).
    pub fn source_dir(&self) -> Option<std::path::PathBuf> {
        // SAFETY: see `binding`; `source_dir` is there (interface 1.3, checked).
        NESTED
            .load(Ordering::Acquire)
            .then(|| unsafe { c_text((*self.api).source_dir, self.call) })
            .flatten()
            .map(Into::into)
    }

    /// The root of the project of that file (the folder of its `.veka`), like [`ViewCall::source_dir`].
    pub fn project_dir(&self) -> Option<std::path::PathBuf> {
        // SAFETY: see `source_dir`.
        NESTED
            .load(Ordering::Acquire)
            .then(|| unsafe { c_text((*self.api).project_dir, self.call) })
            .flatten()
            .map(Into::into)
    }

    /// A view drawn with the GPU (plugin interface 1.4): it takes the space the layout gives it, and
    /// `drawing` draws it into a texture Veka owns, on the window's own device and queue
    /// ([`gpu::GpuDrawing`]). `key` names the drawing inside this view: the first drawing given for a key is
    /// kept while the view gives that key at each evaluation (a drawing given again is dropped at once), and
    /// is dropped when the view stops giving it, after the GPU is done with it. `None` before interface 1.4.
    pub fn gpu_view(&mut self, key: &str, drawing: impl gpu::GpuDrawing + 'static) -> Option<Element> {
        if GPU_REDRAW.load(Ordering::Acquire).is_null() {
            return None;
        }
        let key = CString::new(key.replace('\0', " ")).unwrap_or_default();
        let desc = gpu::desc(Box::new(drawing));
        // SAFETY: interface 1.4 (checked above); `desc` is valid for the call, its `user` is released by Veka.
        unsafe { Element::from_raw(((*self.api).gpu_view)(self.call, key.as_ptr(), &desc).cast()) }
    }

    /// The absolute path of a resource of this view's project (`"Ressources/Models/x.glb"`): relative to
    /// the root of the project, else to the folder of the `.vk` file. `None` when neither is known, or
    /// before plugin interface 1.5.
    pub fn resolve_asset(&self, path: &str) -> Option<std::path::PathBuf> {
        editor::api()?;
        let c = CString::new(path.replace('\0', " ")).unwrap_or_default();
        let mut len = 0;
        // SAFETY: interface 1.5 (checked); the text lives as long as the call.
        unsafe {
            let p = ((*self.api).resolve_asset)(self.call, c.as_ptr(), &mut len);
            (!p.is_null()).then(|| {
                String::from_utf8_lossy(std::slice::from_raw_parts(p.cast::<u8>(), len))
                    .into_owned()
                    .into()
            })
        }
    }

    /// The child views of the block `{ … }`, now owned by the plugin.
    pub fn take_children(&mut self) -> Vec<Element> {
        // SAFETY: see `binding`.
        unsafe {
            let api = &*self.api;
            (0..(api.child_count)(self.call))
                .filter_map(|i| Element::from_raw((api.take_child)(self.call, i).cast()))
                .collect()
        }
    }
}

/// The children of `call` that are views of plugins; their own children too when `nested` (interface 1.3).
///
/// # Safety
/// `api` and `call` come from Veka for the time of the call, and `child_call` is in the table.
unsafe fn child_views(
    api: &VekaPluginApi,
    call: *mut VekaPluginCall,
    nested: bool,
) -> Vec<Option<ChildView>> {
    // SAFETY: see above.
    unsafe {
        (0..(api.child_count)(call))
            .map(|i| {
                let c = (api.child_call)(call, i);
                if c.is_null() {
                    return None;
                }
                Some(ChildView {
                    name: c_text(api.view_name, c).unwrap_or_default(),
                    args: labelled_args(api, c),
                    children: if nested {
                        child_views(api, c, true)
                    } else {
                        Vec::new()
                    },
                })
            })
            .collect()
    }
}

/// A text a function of the table gives for a call (`view_name`, `source_dir`…), copied.
///
/// # Safety
/// `call` comes from Veka for the time of the call.
unsafe fn c_text(
    f: unsafe extern "C" fn(*mut VekaPluginCall, *mut usize) -> *const c_char,
    call: *mut VekaPluginCall,
) -> Option<String> {
    let mut len = 0;
    // SAFETY: see above; the text has `len` bytes.
    unsafe {
        let p = f(call, &mut len);
        (!p.is_null())
            .then(|| String::from_utf8_lossy(std::slice::from_raw_parts(p.cast::<u8>(), len)).into_owned())
    }
}

/// A child of a view that is itself a view of a plugin ([`ViewCall::child_views`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ChildView {
    /// Its full name: `"dock.Panel"`.
    pub name: String,
    /// Its arguments, with their labels. A `$state` gives its current value.
    pub args: Vec<(Option<String>, Value)>,
    /// Its own children, in order, read the same way (`Scene { Entity { Model { Material } } }`): `None`
    /// for a child that is not a view of a plugin (`Text`, a view of the file), which the plugin can report
    /// as unsupported. A `ForEach` or an `if` of the block gives the children it makes. Empty for a leaf,
    /// and always empty before plugin interface 1.3.
    pub children: Vec<Option<ChildView>>,
}

impl ChildView {
    /// The argument labelled `label`.
    pub fn arg(&self, label: &str) -> Option<&Value> {
        self.args
            .iter()
            .find(|(l, _)| l.as_deref() == Some(label))
            .map(|(_, v)| v)
    }
}

/// A `$state` of the `.vk` kept by the plugin ([`ViewCall::binding`]): read and change it on the UI thread,
/// in an action.
#[derive(Debug)]
pub struct Binding {
    api: *const VekaPluginApi,
    b: NonNull<VekaPluginBinding>,
}

impl Binding {
    /// The current value.
    pub fn get(&self) -> Value {
        let mut out = Value::Nothing;
        self.update_with(|v| {
            out = v;
            None
        });
        out
    }

    /// Changes the value (the state keeps its type: a text stays a text).
    pub fn set(&self, value: impl Into<Value>) {
        let value = value.into();
        self.update_with(|_| Some(value));
    }

    /// Changes the value from the current one.
    pub fn update(&self, f: impl FnOnce(Value) -> Value) {
        self.update_with(|v| Some(f(v)));
    }

    fn update_with(&self, f: impl FnOnce(Value) -> Option<Value>) {
        struct Ctx<'a> {
            api: *const VekaPluginApi,
            f: Option<Box<dyn FnOnce(Value) -> Option<Value> + 'a>>,
        }
        unsafe extern "C" fn tramp(user: *mut c_void, call: *mut VekaPluginCall) {
            // SAFETY: the `Ctx` below, alive during `binding_update`.
            let ctx = unsafe { &mut *user.cast::<Ctx>() };
            // SAFETY: the table and the call come from Veka for the time of this call.
            let api = unsafe { &*ctx.api };
            let current = unsafe { read(api, call, (api.arg)(call, 0)) };
            if let Some(f) = ctx.f.take()
                && let Ok(Some(new)) = catch_unwind(AssertUnwindSafe(|| f(current)))
            {
                // SAFETY: see above.
                unsafe {
                    let made = write(api, call, &new);
                    (api.set_result)(call, made);
                }
            }
        }
        let mut ctx = Ctx {
            api: self.api,
            f: Some(Box::new(f)),
        };
        // SAFETY: kept by `binding_retain`; `ctx` outlives the call.
        unsafe {
            ((*self.api).binding_update)(self.b.as_ptr(), Some(tramp), std::ptr::from_mut(&mut ctx).cast())
        }
    }
}

impl Drop for Binding {
    fn drop(&mut self) {
        // SAFETY: kept by `binding_retain`, released once.
        unsafe { ((*self.api).binding_release)(self.b.as_ptr()) }
    }
}

/// The arguments of a view's call, with their labels.
///
/// # Safety
/// `call` is a call of a view, alive during this function.
unsafe fn labelled_args(api: &VekaPluginApi, call: *mut VekaPluginCall) -> Vec<(Option<String>, Value)> {
    (0..unsafe { (api.arg_count)(call) })
        .map(|i| unsafe {
            let mut len = 0;
            let l = (api.arg_label)(call, i, &mut len);
            let label = (!l.is_null()).then(|| {
                String::from_utf8_lossy(std::slice::from_raw_parts(l.cast::<u8>(), len)).into_owned()
            });
            (label, read(api, call, (api.arg)(call, i)))
        })
        .collect()
}

unsafe extern "C" fn view_trampoline(user: *mut c_void, call: *mut VekaPluginCall) {
    // SAFETY: `user` is the `RegisteredView` given to `register_view`, alive while the plugin is loaded.
    let reg = unsafe { &*user.cast::<RegisteredView>() };
    // SAFETY: the table and the call come from Veka for the time of this call.
    let api = unsafe { &*reg.api };
    // SAFETY: see above.
    let args = unsafe { labelled_args(api, call) };
    let mut view = ViewCall {
        api: reg.api,
        call,
        args,
    };
    let result = catch_unwind(AssertUnwindSafe(|| (reg.build)(&mut view)));
    let result = match result {
        Ok(r) => r,
        Err(p) => Err(format!("the plugin panicked: {}", panic_text(&*p))),
    };
    match result {
        // SAFETY: see above; the element is consumed by Veka.
        Ok(el) => unsafe { (api.set_view)(call, el.into_raw().cast()) },
        Err(e) => {
            let c = CString::new(e.replace('\0', " ")).unwrap_or_default();
            // SAFETY: see above.
            unsafe { (api.set_error)(call, c.as_ptr()) }
        }
    }
}

/// GPU views (plugin interface 1.4): [`ViewCall::gpu_view`].
///
/// The frame gives the window's native device, queue and texture (`ID3D12Device*`, `ID3D12CommandQueue*`,
/// `ID3D12Resource*` on Windows; `id<MTLDevice>`, `id<MTLCommandQueue>`, `id<MTLTexture>` on macOS). A
/// plugin that draws with wgpu wraps them (`create_device_from_hal`, `texture_from_raw` then
/// `create_texture_from_hal` with `TextureUses::UNINITIALIZED`) with its own wgpu version: no Rust type
/// crosses the library boundary. It submits its work on that queue before `render` returns.
pub mod gpu {
    use std::ffi::c_void;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::Ordering;

    use crate::abi::{VekaGpuFrame, VekaGpuViewDesc};

    pub use crate::abi::{VEKA_GPU_AGAIN as AGAIN, VEKA_GPU_DREW as DREW};

    /// The native API of the window's GPU.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Backend {
        /// No native objects (Vulkan, OpenGL…): draw nothing.
        Other,
        D3d12,
        Metal,
    }

    /// One frame to draw, valid for the time of [`GpuDrawing::render`].
    #[derive(Clone, Copy, Debug)]
    pub struct Frame {
        pub backend: Backend,
        /// Borrowed native objects (see the [module](self)).
        pub device: *mut c_void,
        pub queue: *mut c_void,
        pub texture: *mut c_void,
        /// Physical pixels.
        pub width: u32,
        pub height: u32,
        pub scale: f32,
        pub frame: u64,
        pub time: f64,
        /// D3D12: the adapter's LUID; Metal: the device's `registryID`.
        pub adapter_id: u64,
        /// For [`Redraw`].
        pub view: u64,
    }

    /// What draws a GPU view. Called on the UI thread.
    pub trait GpuDrawing {
        /// Draws into `frame.texture` (BGRA 8 bits, sRGB-encoded, premultiplied alpha) and submits the work on
        /// `frame.queue` before returning. Returns [`DREW`] and/or [`AGAIN`].
        fn render(&mut self, frame: &Frame) -> u32;
    }

    /// Asks for a frame of a GPU view from any thread ([`Frame::view`]).
    #[derive(Clone, Copy, Debug)]
    pub struct Redraw(pub u64);

    impl Redraw {
        pub fn request(self) {
            let f = crate::GPU_REDRAW.load(Ordering::Acquire);
            if !f.is_null() {
                // SAFETY: `gpu_redraw` of the table (interface 1.4), callable from any thread.
                let f: unsafe extern "C" fn(u64) = unsafe { std::mem::transmute(f) };
                unsafe { f(self.0) };
            }
        }
    }

    pub(crate) fn desc(drawing: Box<dyn GpuDrawing>) -> VekaGpuViewDesc {
        unsafe extern "C" fn render(user: *mut c_void, frame: *const VekaGpuFrame) -> u32 {
            // SAFETY: the box below, alive until `release`; `frame` valid for the call.
            let (d, f) = unsafe { (&mut *user.cast::<Box<dyn GpuDrawing>>(), &*frame) };
            let frame = Frame {
                backend: match f.backend {
                    crate::abi::VEKA_GPU_D3D12 => Backend::D3d12,
                    crate::abi::VEKA_GPU_METAL => Backend::Metal,
                    _ => Backend::Other,
                },
                device: f.device,
                queue: f.queue,
                texture: f.texture,
                width: f.width,
                height: f.height,
                scale: f.scale,
                frame: f.frame,
                time: f.time,
                adapter_id: f.adapter_id,
                view: f.view,
            };
            catch_unwind(AssertUnwindSafe(|| d.render(&frame))).unwrap_or(0)
        }
        unsafe extern "C" fn release(user: *mut c_void) {
            // SAFETY: the box below, released once.
            drop(unsafe { Box::from_raw(user.cast::<Box<dyn GpuDrawing>>()) });
        }
        VekaGpuViewDesc {
            size: size_of::<VekaGpuViewDesc>() as u32,
            render: Some(render),
            release: Some(release),
            user: Box::into_raw(Box::new(drawing)).cast(),
        }
    }
}

/// Veka Editor (plugin interface 1.5): the panels of a plugin are views it registers only there
/// ([`is_editor`]) and names in the `editor: { panels: [...] }` of its `plugin.vk`. They read the document
/// open in the editor and change it with edits the editor writes into the code: the code and the preview
/// change at once, one undo step per [`edit`]. On the UI thread (while building a view, or in an action).
pub mod editor {
    use super::*;

    pub(crate) static EDITOR_API: AtomicPtr<VekaPluginApi> = AtomicPtr::new(std::ptr::null_mut());
    pub(crate) static EDITOR_HOST: AtomicPtr<VekaPluginHost> = AtomicPtr::new(std::ptr::null_mut());

    /// The table and the host, with interface 1.5.
    pub(crate) fn api() -> Option<(&'static VekaPluginApi, *mut VekaPluginHost)> {
        let api = EDITOR_API.load(Ordering::Acquire);
        // SAFETY: given by Veka, alive until the process ends.
        (!api.is_null()).then(|| (unsafe { &*api }, EDITOR_HOST.load(Ordering::Acquire)))
    }

    fn c(s: &str) -> CString {
        CString::new(s.replace('\0', " ")).unwrap_or_default()
    }

    /// A text of the table (valid until its next call), copied.
    fn copied(p: *const c_char, len: usize) -> Option<String> {
        // SAFETY: Veka gives `len` bytes at `p`, or null.
        (!p.is_null()).then(|| unsafe {
            String::from_utf8_lossy(std::slice::from_raw_parts(p.cast::<u8>(), len)).into_owned()
        })
    }

    /// The plugin runs in Veka Editor: register the views of its panels.
    pub fn is_editor() -> bool {
        // SAFETY: interface 1.5.
        api().is_some_and(|(a, h)| unsafe { (a.is_editor)(h) })
    }

    /// A view declared in the document ([`declarations`]).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Declaration {
        /// Its place in the tree, `"0.2.1"`: what the other functions take.
        pub id: String,
        /// Its name as written: `"lyoka.Model"`, `"Text"`.
        pub name: String,
        /// Its bytes in the text, from its name to the end of its modifiers.
        pub range: std::ops::Range<usize>,
        /// Where it starts, from 1.
        pub line: u32,
        pub column: u32,
        /// The index of its parent in the list.
        pub parent: Option<usize>,
    }

    /// The text of the `.vk` file open in the editor.
    pub fn document() -> Option<String> {
        let (a, h) = api()?;
        let mut len = 0;
        // SAFETY: interface 1.5.
        copied(unsafe { (a.document_text)(h, &mut len) }, len)
    }

    /// The path of that file.
    pub fn document_path() -> Option<std::path::PathBuf> {
        let (a, h) = api()?;
        let mut len = 0;
        // SAFETY: interface 1.5.
        copied(unsafe { (a.document_path)(h, &mut len) }, len).map(Into::into)
    }

    /// The views declared in the document, in the order of the text (a parent before its children).
    pub fn declarations() -> Vec<Declaration> {
        let Some((a, h)) = api() else {
            return Vec::new();
        };
        // SAFETY: interface 1.5; each text is copied before the next call.
        unsafe {
            let n = (a.document_count)(h);
            (0..n)
                .map_while(|i| {
                    let mut d = std::mem::zeroed::<abi::VekaDeclaration>();
                    (a.document_declaration)(h, i, &mut d).then(|| {
                        let text = |p: *const c_char| {
                            if p.is_null() {
                                String::new()
                            } else {
                                CStr::from_ptr(p).to_string_lossy().into_owned()
                            }
                        };
                        Declaration {
                            id: text(d.id),
                            name: text(d.name),
                            range: d.start..d.end,
                            line: d.line,
                            column: d.column,
                            parent: usize::try_from(d.parent).ok(),
                        }
                    })
                })
                .collect()
        }
    }

    /// The argument `label` of the declaration `id`, as written (`"[0, 1, 2]"`).
    pub fn argument(id: &str, label: &str) -> Option<String> {
        let (a, h) = api()?;
        let (id, label) = (c(id), c(label));
        let mut len = 0;
        // SAFETY: interface 1.5.
        copied(
            unsafe { (a.document_argument)(h, id.as_ptr(), label.as_ptr(), &mut len) },
            len,
        )
    }

    /// The id of the selected declaration (where the cursor of the code is).
    pub fn selection() -> Option<String> {
        let (a, h) = api()?;
        let mut len = 0;
        // SAFETY: interface 1.5.
        copied(unsafe { (a.selection_get)(h, &mut len) }, len)
    }

    /// Selects the declaration `id` in the code (outlined in the preview).
    pub fn select(id: &str) -> bool {
        let Some((a, h)) = api() else { return false };
        let id = c(id);
        // SAFETY: interface 1.5.
        unsafe { (a.selection_set)(h, id.as_ptr()) }
    }

    /// Runs `f`, whose edits are one undo step named `label` (`"Move Model"`).
    pub fn edit<R>(label: &str, f: impl FnOnce() -> R) -> R {
        let Some((a, h)) = api() else { return f() };
        let label = c(label);
        // SAFETY: interface 1.5.
        unsafe { (a.edit_begin)(h, label.as_ptr()) };
        let r = f();
        // SAFETY: as above.
        unsafe { (a.edit_end)(h) };
        r
    }

    /// Opens a group of edits that ends with [`end_edit`] (a drag over several frames): one undo step.
    pub fn begin_edit(label: &str) {
        if let Some((a, h)) = api() {
            let label = c(label);
            // SAFETY: interface 1.5.
            unsafe { (a.edit_begin)(h, label.as_ptr()) };
        }
    }

    /// Closes the group of [`begin_edit`].
    pub fn end_edit() {
        if let Some((a, h)) = api() {
            // SAFETY: interface 1.5.
            unsafe { (a.edit_end)(h) };
        }
    }

    /// Sets the argument `label` of the declaration `id` to `value` (`.vk` code), adding it when missing.
    pub fn set_argument(id: &str, label: &str, value: &str) -> bool {
        let Some((a, h)) = api() else { return false };
        let (id, label, value) = (c(id), c(label), c(value));
        // SAFETY: interface 1.5.
        unsafe { (a.edit_set_argument)(h, id.as_ptr(), label.as_ptr(), value.as_ptr()) }
    }

    /// Writes `code` (one view) as the child `index` of the declaration `id` (at the end past its children).
    pub fn insert_child(id: &str, index: usize, code: &str) -> bool {
        let Some((a, h)) = api() else { return false };
        let (id, code) = (c(id), c(code));
        // SAFETY: interface 1.5.
        unsafe { (a.edit_insert_child)(h, id.as_ptr(), index, code.as_ptr()) }
    }

    /// Removes the declaration `id`.
    pub fn remove(id: &str) -> bool {
        let Some((a, h)) = api() else { return false };
        let id = c(id);
        // SAFETY: interface 1.5.
        unsafe { (a.edit_remove)(h, id.as_ptr()) }
    }

    /// Runs `f` once when the editor closes its project (or opens another).
    pub fn on_project_close(f: impl FnOnce() + 'static) {
        type F = Box<dyn FnOnce()>;
        unsafe extern "C" fn run(user: *mut c_void) {
            // SAFETY: the `F` below, called once.
            let f = unsafe { Box::from_raw(user.cast::<F>()) };
            f();
        }
        let Some((a, h)) = api() else { return };
        let user = Box::into_raw(Box::new(Box::new(f) as F));
        // SAFETY: interface 1.5; Veka calls `run(user)` once, or never (the box then leaks, as the
        // process ends).
        unsafe { (a.on_project_close)(h, Some(run), user.cast()) };
    }
}
