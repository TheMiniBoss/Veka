//! Loading the plugins of a project, and calling their `.vk` functions.
//!
//! A plugin is a dynamic library with the C interface of `veka_plugin.h` ([`veka_plugin::abi`]). The
//! plugins a project activates (`plugins` in its `.veka`) are loaded once, when the first `.vk` of the
//! project is opened, and stay loaded until the process ends: changing them needs a restart.
//!
//! - `abi` of `plugin.vk` is checked **before** the library is loaded: a plugin built for another
//!   interface is refused with a sentence, and Veka starts without it.
//! - Safe mode: a file in the user's library names the plugin being loaded. If Veka stopped during that
//!   load, the next launch finds the file and starts without that plugin, once. `VEKA_SAFE_MODE=1` starts
//!   without any plugin.
//! - Only `runtime` plugins are loaded here: `editor` ones belong to the editor, and `host` ones are linked
//!   by the host program itself.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use veka_lang::Val;
use veka_plugin::abi::{
    self, VEKA_PLUGIN_ABI, VekaPlugin, VekaPluginApi, VekaPluginBinding, VekaPluginCall, VekaPluginEntry,
    VekaPluginHost, VekaPluginKind, VekaPluginValue,
};
use veka_project::{InstalledPlugin, PluginKind, Project};
use veka_ui::Element;

use crate::Refresher;

mod editor;
pub use editor::{is_editor, set_editor};

/// The file of the safe mode, in the user's library: the plugin being loaded.
const LOADING_FILE: &str = "plugin-loading.txt";

/// A loaded plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedPlugin {
    pub id: String,
    pub version: String,
    pub prefix: String,
    pub dir: PathBuf,
    /// Its panels in Veka Editor (`editor: { panels }` of its `plugin.vk`).
    pub panels: Vec<veka_project::EditorPanel>,
}

/// What loading the plugins of a project gave.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The plugins loaded by this call.
    pub loaded: Vec<LoadedPlugin>,
    /// Why a plugin was not loaded, as sentences (shown in the window's banner).
    pub errors: Vec<String>,
}

#[derive(Clone, Copy)]
struct Function {
    call: unsafe extern "C" fn(*mut c_void, *mut VekaPluginCall),
    user: *mut c_void,
}

#[derive(Default)]
struct State {
    /// The safe mode was looked at (once per process).
    checked: bool,
    /// The plugin that was being loaded when Veka last stopped: skipped this time.
    crashed: Option<String>,
    loaded: Vec<LoadedPlugin>,
    /// `prefix.name` → the function.
    functions: HashMap<String, Function>,
    /// `prefix.Name` → the function that builds the view.
    views: HashMap<String, Function>,
    shutdowns: Vec<(unsafe extern "C" fn(*mut c_void), *mut c_void)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

thread_local! {
    /// Where an exported app looks for its plugins (only there), set by [`only_from`].
    static ONLY_LIBRARY: RefCell<Option<veka_project::PluginLibrary>> = const { RefCell::new(None) };
}

/// Looks for plugins only in the folder `dir` (an exported app's `plugins/`), not in the project, the
/// user's library or Veka's own: an exported app loads only the plugins it was exported with.
pub fn only_from(dir: PathBuf) {
    let lib = veka_project::PluginLibrary::with_places(vec![(veka_project::library::Source::Bundled, dir)]);
    ONLY_LIBRARY.with(|o| *o.borrow_mut() = Some(lib));
}

/// What asks the views to be evaluated again (`request_refresh`), set by [`App::run`](crate::App::run).
static REFRESHER: Mutex<Option<Refresher>> = Mutex::new(None);

pub(crate) fn set_refresher(r: Refresher) {
    if let Ok(mut g) = REFRESHER.lock() {
        *g = Some(r);
    }
}

/// Veka's side of one plugin (`VekaPluginHost*`): leaked, it lives as long as the process.
struct HostCtx {
    id: String,
    title: String,
    /// Registration is open (during `veka_plugin_entry`).
    loading: Mutex<bool>,
    pending: Mutex<Vec<(String, Function)>>,
    pending_views: Mutex<Vec<(String, Function)>>,
    errors: Mutex<Vec<String>>,
}

// SAFETY: the user pointers are only handed back to the plugin, on the UI thread.
unsafe impl Send for Function {}

/// Loads the plugins `project` activates that are not loaded yet. Call it on the UI thread, before the
/// `.vk` files that use them are read.
pub fn load_for_project(project: &Project) -> Report {
    let mut report = Report::default();
    if project.manifest.plugins.is_empty() {
        return report;
    }
    if std::env::var_os("VEKA_SAFE_MODE").is_some_and(|v| !v.is_empty() && v != "0") {
        report
            .errors
            .push("safe mode (VEKA_SAFE_MODE): the plugins of the project are not loaded".into());
        return report;
    }
    let only = ONLY_LIBRARY.with(|o| o.borrow().clone());
    let resolved = match &only {
        Some(lib) => project.resolve_plugins_in(lib),
        None => project.resolve_plugins(),
    };
    let plugins = match resolved {
        Ok(p) => p,
        Err(e) => {
            report.errors = e;
            return report;
        }
    };
    load_plugins(&plugins, &mut report);
    report
}

/// Loads these plugins (resolved), those not loaded yet.
pub fn load_plugins(plugins: &[InstalledPlugin], report: &mut Report) {
    let marker = veka_project::library::user_dir().map(|d| d.join(LOADING_FILE));
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if !s.checked {
            s.checked = true;
            if let Some(m) = &marker {
                s.crashed = std::fs::read_to_string(m)
                    .ok()
                    .and_then(|t| t.lines().next().map(str::to_string));
                let _ = std::fs::remove_file(m);
            }
        }
    });
    for p in plugins {
        match p.manifest.kind {
            PluginKind::Runtime => {}
            PluginKind::Editor | PluginKind::Host => continue,
        }
        let id = &p.manifest.id;
        let already = STATE.with(|s| s.borrow().loaded.iter().find(|l| &l.id == id).cloned());
        if let Some(l) = already {
            if l.dir != p.dir {
                report.errors.push(format!(
                    "{}: another copy is already loaded ({}); restart Veka to use this one",
                    p.title(),
                    l.version
                ));
            }
            continue;
        }
        if STATE.with(|s| s.borrow().crashed.as_deref() == Some(id.as_str())) {
            report.errors.push(format!(
                "Veka stopped while loading {} last time: it is not loaded this time. It will be tried \
                 again at the next launch; update or remove it if this happens again.",
                p.title()
            ));
            continue;
        }
        match load_one(p, marker.as_deref()) {
            Ok(l) => {
                // `use prefix`: the views of its manifest, and those it registered.
                let dot = format!("{}.", l.prefix);
                let registered: Vec<String> = STATE.with(|s| {
                    s.borrow()
                        .views
                        .keys()
                        .filter_map(|k| k.strip_prefix(&dot).map(str::to_string))
                        .collect()
                });
                veka_lang::add_plugin_views(&l.prefix, p.manifest.views.iter().chain(&registered));
                // GPU views get native D3D12 objects on Windows when the windows use D3D12.
                if p.manifest.provides.iter().any(|x| x == "gpu-views") {
                    veka_render_wgpu::gpu_views::prefer_native_backend();
                }
                STATE.with(|s| s.borrow_mut().loaded.push(l.clone()));
                report.loaded.push(l);
            }
            Err(e) => report.errors.push(e),
        }
    }
}

/// The plugins loaded in this process.
pub fn loaded() -> Vec<LoadedPlugin> {
    STATE.with(|s| s.borrow().loaded.clone())
}

/// The names of the functions the loaded plugin of `prefix` registered, sorted.
pub fn function_names(prefix: &str) -> Vec<String> {
    let dot = format!("{prefix}.");
    let mut names: Vec<String> = STATE.with(|s| {
        let s = s.borrow();
        let own = s.functions.keys().filter_map(|k| k.strip_prefix(&dot));
        own.map(str::to_string).collect()
    });
    names.sort();
    names
}

/// Whether a `.vk` text uses the plugin of `prefix`: `use prefix`, or one of its views (`prefix.Name`).
pub fn code_uses(code: &str, prefix: &str) -> bool {
    let used = code
        .lines()
        .any(|l| l.trim().strip_prefix("use ").is_some_and(|p| p.trim() == prefix));
    used || code.match_indices(prefix).any(|(i, _)| {
        let before = code[..i].chars().next_back();
        let after = &code[i + prefix.len()..];
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
            && after
                .strip_prefix('.')
                .and_then(|a| a.chars().next())
                .is_some_and(char::is_uppercase)
    })
}

#[cfg(test)]
#[test]
fn code_uses_a_plugin_by_use_or_by_its_views() {
    assert!(code_uses("use lyoka\nview A {\n    Scene {}\n}\n", "lyoka"));
    assert!(code_uses("view A {\n    lyoka.Scene {}\n}\n", "lyoka"));
    assert!(!code_uses(
        "view A {\n    mylyoka.Scene {}\n    Text(lyoka)\n}\n",
        "lyoka"
    ));
    assert!(!code_uses("view A {\n    lyoka.scene()\n}\n", "lyoka"));
}

/// Like Lyoka 0.2.2: a view that makes its state only once its children are valid.
#[cfg(test)]
#[test]
fn a_view_that_fails_before_its_states_shows_its_error() {
    use std::cell::Cell;
    thread_local! {
        static VALID: Cell<bool> = const { Cell::new(true) };
        static KEPT: Cell<Option<veka_ui::State<i64>>> = const { Cell::new(None) };
    }
    unsafe extern "C" fn build(_: *mut c_void, call: *mut VekaPluginCall) {
        if !VALID.get() {
            // SAFETY: the call of this view; a C string.
            unsafe { api_set_error(call, c"incomplete".as_ptr()) };
            return;
        }
        let kept = veka_ui::State::new(1_i64);
        KEPT.set(Some(kept));
        let shown = veka_ui::views::Text(format!("kept {kept}"));
        // SAFETY: see above.
        let call = unsafe { call_ref(call) }.unwrap();
        *call.view.borrow_mut() = Some(veka_ui::View::into_element(shown));
    }
    fn to_c(_: Element) -> *mut c_void {
        std::ptr::null_mut()
    }
    unsafe fn from_c(_: *mut c_void) -> Option<Element> {
        None
    }
    let f = Function {
        call: build,
        user: std::ptr::null_mut(),
    };
    let bridge = ViewBridge {
        table: std::ptr::null(),
        to_c,
        from_c,
    };
    let mut s = veka_ui::Surface::new(veka_ui::component_tagged(1, "plugin view", move || {
        build_view(f, bridge, "test.Scene", &[], &[], None).unwrap_or_else(|m| error_view(&m))
    }));
    s.resize(veka_ui::Size::new(300.0, 100.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["kept 1"]);
    let kept = KEPT.get().unwrap();
    VALID.set(false);
    kept.set(2);
    s.frame();
    assert!(s.texts()[0].contains("incomplete"), "{:?}", s.texts());
    VALID.set(true);
    kept.set(3);
    s.frame();
    assert_eq!(s.texts(), vec!["kept 3"]);
}

/// The panels of the loaded plugins that `code` uses, for Veka Editor.
pub fn panels_for(code: &str) -> Vec<(LoadedPlugin, veka_project::EditorPanel)> {
    loaded()
        .into_iter()
        .filter(|p| !p.panels.is_empty() && code_uses(code, &p.prefix))
        .flat_map(|p| p.panels.clone().into_iter().map(move |panel| (p.clone(), panel)))
        .collect()
}

/// Calls `shutdown` of every loaded plugin, once (when Veka closes). Their functions are no longer called.
pub fn shutdown() {
    let calls = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.functions.clear();
        s.views.clear();
        std::mem::take(&mut s.shutdowns)
    });
    for (f, user) in calls.into_iter().rev() {
        // SAFETY: given by the plugin for this.
        unsafe { f(user) };
    }
}

fn load_one(p: &InstalledPlugin, marker: Option<&Path>) -> Result<LoadedPlugin, String> {
    let m = &p.manifest;
    let title = p.title();
    if !abi::abi_accepts(VEKA_PLUGIN_ABI, m.abi) {
        let (theirs, ours) = (abi::abi_name(m.abi), abi::abi_name(VEKA_PLUGIN_ABI));
        let older = m.abi >> 16 < VEKA_PLUGIN_ABI >> 16;
        return Err(if older {
            format!(
                "{title} was built for an older Veka (plugin interface {theirs}, this Veka has {ours}). \
                 Update the plugin."
            )
        } else {
            format!(
                "{title} was built for a newer Veka (plugin interface {theirs}, this Veka has {ours}). \
                 Update Veka."
            )
        });
    }
    let platform = veka_project::plugin::current_platform().unwrap_or("this system");
    let Some(path) = p.binary_path() else {
        return Err(format!(
            "{title} has no library for {platform} (`binaries` of plugin.vk)"
        ));
    };
    if !path.is_file() {
        return Err(format!("{title}: its library {} was not found", path.display()));
    }
    let ctx: &'static HostCtx = Box::leak(Box::new(HostCtx {
        id: m.id.clone(),
        title: title.clone(),
        loading: Mutex::new(true),
        pending: Mutex::new(Vec::new()),
        pending_views: Mutex::new(Vec::new()),
        errors: Mutex::new(Vec::new()),
    }));
    if let Some(mk) = marker {
        if let Some(d) = mk.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(mk, format!("{}\n{}\n", m.id, path.display()));
    }
    let result = call_entry(ctx, &path);
    if let Some(mk) = marker {
        let _ = std::fs::remove_file(mk);
    }
    *ctx.loading.lock().unwrap_or_else(|e| e.into_inner()) = false;
    let pending = std::mem::take(&mut *ctx.pending.lock().unwrap_or_else(|e| e.into_inner()));
    let pending_views = std::mem::take(&mut *ctx.pending_views.lock().unwrap_or_else(|e| e.into_inner()));
    let logged = ctx.errors.lock().map(|e| e.join(" ")).unwrap_or_default();
    let (code, out) = result.map_err(|e| format!("{title}: {e}"))?;
    if code != 0 {
        return Err(if logged.is_empty() {
            format!("{title} refused to load (code {code})")
        } else {
            format!("{title} refused to load: {logged}")
        });
    }
    if !abi::abi_accepts(VEKA_PLUGIN_ABI, out.abi) {
        return Err(format!(
            "{title}: its library was built for the plugin interface {}, not {} as plugin.vk says",
            abi::abi_name(out.abi),
            abi::abi_name(m.abi)
        ));
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        for (name, f) in pending {
            s.functions.insert(format!("{}.{name}", m.prefix), f);
        }
        for (name, f) in pending_views {
            s.views.insert(format!("{}.{name}", m.prefix), f);
        }
        if let Some(f) = out.shutdown {
            s.shutdowns.push((f, out.user));
        }
    });
    Ok(LoadedPlugin {
        id: m.id.clone(),
        version: m.version.to_string(),
        prefix: m.prefix.clone(),
        dir: p.dir.clone(),
        panels: m.panels.clone(),
    })
}

/// Loads the library and calls `veka_plugin_entry`. The library is never unloaded.
fn call_entry(ctx: &'static HostCtx, path: &Path) -> Result<(i32, VekaPlugin), String> {
    // SAFETY: loading a library runs its initializers: the user activated this plugin, which runs code
    // with all their rights (the editor says so when it is installed).
    let lib = unsafe { libloading::Library::new(path) }
        .map_err(|e| format!("its library cannot be loaded ({e})"))?;
    // SAFETY: the symbol has the type of `veka_plugin.h`.
    let entry: VekaPluginEntry = unsafe {
        *lib.get::<VekaPluginEntry>(abi::ENTRY_SYMBOL.as_bytes())
            .map_err(|_| format!("its library has no `{}`", abi::ENTRY_SYMBOL))?
    };
    // Plugins are never unloaded: their functions and threads may run until the process ends.
    std::mem::forget(lib);
    let mut out = VekaPlugin {
        host: std::ptr::from_ref(ctx).cast_mut().cast(),
        abi: 0,
        user: std::ptr::null_mut(),
        shutdown: None,
    };
    // SAFETY: the entry of the plugin, with Veka's table.
    let code = unsafe { entry(&API, VEKA_PLUGIN_ABI, &mut out) };
    Ok((code, out))
}

/// The `.vk` functions of the loaded plugins, as system functions (`"prefix.name"`).
#[derive(Clone, Copy, Debug, Default)]
pub struct PluginSystem;

impl veka_lang::System for PluginSystem {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        let f = STATE.with(|s| s.borrow().functions.get(name).copied())?;
        Some(call(f, args))
    }

    fn view(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<Element>,
    ) -> Option<Result<Element, String>> {
        self.view_in(name, args, children, None)
    }

    fn view_in(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<Element>,
        source_dir: Option<&std::path::Path>,
    ) -> Option<Result<Element, String>> {
        let f = STATE.with(|s| s.borrow().views.get(name).copied())?;
        let Some(bridge) = BRIDGE.get().copied() else {
            return Some(Err(
                "this host cannot build the views of plugins (no VekaApi)".into()
            ));
        };
        let args: Rc<[(Option<String>, Val)]> = args.into();
        let children: Rc<[Element]> = children.into();
        let name: Rc<str> = name.into();
        let tag = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            ("veka-plugin-view", &*name).hash(&mut h);
            h.finish()
        };
        let source_dir: Option<Rc<std::path::Path>> = source_dir.map(Into::into);
        let declared: Rc<dyn std::any::Any> = Rc::new(Declared {
            name: name.clone(),
            args: args.clone(),
            children: children.iter().map(declared_of).collect(),
            source_dir: source_dir.clone(),
        });
        // Its own component: the states the plugin makes while building belong to this view. Its name
        // and arguments stay readable on the element, for a view of a plugin that contains it.
        Some(Ok(veka_ui::component_with_data(
            tag,
            "plugin view",
            Some(declared),
            move || {
                build_view(f, bridge, &name, &args, &children, source_dir.as_deref())
                    .unwrap_or_else(|m| error_view(&format!("`{name}` : {m}")))
            },
        )))
    }
}

/// What a view of a plugin shows when it fails: its error, in red.
fn error_view(message: &str) -> Element {
    use veka_ui::prelude::*;
    Text(message.to_string())
        .foreground(veka_foundation::Color::White)
        .padding(8)
        .background(veka_foundation::Color::Red)
}

impl Call {
    fn with_args(args: impl IntoIterator<Item = (Option<String>, Val)>) -> Self {
        let (labels, args): (Vec<_>, Vec<_>) = args
            .into_iter()
            .map(|(l, v)| {
                (
                    l.and_then(|l| CString::new(l).ok()),
                    Box::new(Value(RefCell::new(v))),
                )
            })
            .unzip();
        Call {
            args,
            labels,
            arena: RefCell::new(Vec::new()),
            strings: RefCell::new(Vec::new()),
            result: RefCell::new(None),
            children: RefCell::new(Vec::new()),
            view: RefCell::new(None),
            bridge: None,
            name: None,
            child_calls: Vec::new(),
            source_dir: None,
            dirs: RefCell::new([None, None]),
            gpu: None,
        }
    }

    /// The call of a declared view: its name, its arguments and, at every depth, the calls of its children
    /// that are views of plugins (interface 1.3). Nothing is built.
    fn declared(d: &Declared) -> Self {
        let mut c = Self::with_args(d.args.iter().cloned());
        c.name = CString::new(&*d.name).ok();
        c.child_calls = d
            .children
            .iter()
            .map(|c| c.as_deref().map(|d| Box::new(Call::declared(d))))
            .collect();
        c.source_dir = d.source_dir.clone();
        c
    }
}

/// Calls a function of a plugin: the plugin is called without any borrow of [`STATE`] held.
fn call(f: Function, args: &[Val]) -> Result<Val, String> {
    let call = Call::with_args(args.iter().map(|a| (None, a.clone())));
    // SAFETY: a function the plugin registered, with its own pointer.
    unsafe { (f.call)(f.user, std::ptr::from_ref(&call).cast_mut().cast()) };
    call.result.into_inner().unwrap_or(Ok(Val::Unit))
}

/// Builds a view of a plugin: its function gets the arguments and the children, and gives an element.
fn build_view(
    f: Function,
    bridge: ViewBridge,
    name: &str,
    args: &[(Option<String>, Val)],
    children: &[Element],
    source_dir: Option<&std::path::Path>,
) -> Result<Element, String> {
    let mut call = Call::with_args(args.iter().cloned());
    call.source_dir = source_dir.map(Into::into);
    // A plugin that fails early makes fewer states than the last time: that is its error, not Veka's.
    veka_ui::match_states_by_type();
    // The GPU views of this view (interface 1.4), kept by its component from one evaluation to the next.
    // Always the first state of the component, before the plugin makes its own.
    let gpu = veka_ui::State::new_with(|| Rc::new(GpuViews::default())).with(Rc::clone);
    gpu.seen.borrow_mut().clear();
    call.gpu = Some(gpu.clone());
    call.children = RefCell::new(children.iter().cloned().map(Some).collect());
    call.bridge = Some(bridge);
    call.name = CString::new(name).ok();
    call.child_calls = children
        .iter()
        .map(|c| declared_of(c).map(|d| Box::new(Call::declared(&d))))
        .collect();
    // SAFETY: a view the plugin registered, with its own pointer.
    unsafe { (f.call)(f.user, std::ptr::from_ref(&call).cast_mut().cast()) };
    // A drawing the plugin no longer gives goes (after the GPU is done with it).
    let gone: Vec<veka_render_wgpu::gpu_views::GpuView> = {
        let seen = gpu.seen.borrow();
        let mut views = gpu.views.borrow_mut();
        let keys: Vec<String> = views.keys().filter(|k| !seen.contains(*k)).cloned().collect();
        keys.iter().filter_map(|k| views.remove(k)).collect()
    };
    drop(gone);
    if let Some(Err(m)) = call.result.into_inner() {
        return Err(m);
    }
    call.view
        .into_inner()
        .ok_or_else(|| "the plugin gave no view (`set_view`)".to_string())
}

// --- Views: what veka-ffi gives ------------------------------------------------------------------------

/// What builds the views of plugins, given by the C interface of Veka (`veka-ffi`) when it starts: the
/// `VekaApi` table of `veka_api.h`, and how an [`Element`] crosses it (a `VekaElement *`).
#[derive(Clone, Copy, Debug)]
pub struct ViewBridge {
    /// `const VekaApi *`, alive until the process ends.
    pub table: *const c_void,
    /// An element as a `VekaElement *` (owned by whoever receives it).
    pub to_c: fn(Element) -> *mut c_void,
    /// Takes back a `VekaElement *` (null: `None`).
    ///
    /// # Safety
    /// `element` is null or a `VekaElement *` not yet consumed.
    pub from_c: unsafe fn(*mut c_void) -> Option<Element>,
}

// SAFETY: the table is immutable and lives until the process ends; the functions are plain functions.
unsafe impl Send for ViewBridge {}
// SAFETY: see above.
unsafe impl Sync for ViewBridge {}

static BRIDGE: OnceLock<ViewBridge> = OnceLock::new();

/// Lets plugins build views (`register_view`, `VekaPluginApi.veka`). Called once by `veka-ffi`
/// (`veka::install_plugin_views` in Rust); later calls are ignored.
pub fn set_view_bridge(bridge: ViewBridge) {
    let _ = BRIDGE.set(bridge);
}

/// Whether plugins can build views in this process.
pub fn has_view_bridge() -> bool {
    BRIDGE.get().is_some()
}

/// One call (`VekaPluginCall*`): every value read or made through it lives until it ends.
// Boxed: the plugin holds pointers to the values while the arena grows.
#[allow(clippy::vec_box)]
struct Call {
    args: Vec<Box<Value>>,
    /// The labels of `args` (views only).
    labels: Vec<Option<CString>>,
    arena: RefCell<Vec<Box<Value>>>,
    strings: RefCell<Vec<CString>>,
    result: RefCell<Option<Result<Val, String>>>,
    /// The child views not taken yet (views only).
    children: RefCell<Vec<Option<Element>>>,
    /// The element given by `set_view`.
    view: RefCell<Option<Element>>,
    bridge: Option<ViewBridge>,
    /// The full name of the view (`dock.Panel`), for `view_name`.
    name: Option<CString>,
    /// For each child that is a view of a plugin, a call with its arguments (`child_call`).
    child_calls: Vec<Option<Box<Call>>>,
    /// The folder of the `.vk` file that wrote the view (`source_dir`).
    source_dir: Option<Rc<std::path::Path>>,
    /// `source_dir` and `project_dir` as C texts, made when first asked.
    dirs: RefCell<[Option<CString>; 2]>,
    /// The GPU views of the view being built (interface 1.4).
    gpu: Option<Rc<GpuViews>>,
}

/// The GPU views of a view of a plugin, by key.
#[derive(Default)]
struct GpuViews {
    views: RefCell<HashMap<String, veka_render_wgpu::gpu_views::GpuView>>,
    /// The keys given during the current evaluation.
    seen: RefCell<std::collections::HashSet<String>>,
}

/// A drawing of a plugin (`VekaGpuViewDesc`).
struct PluginDrawing {
    desc: abi::VekaGpuViewDesc,
    view: u64,
}

impl veka_render_wgpu::gpu_views::GpuDrawing for PluginDrawing {
    fn render(&mut self, f: &veka_render_wgpu::gpu_views::GpuFrame) -> u32 {
        let Some(render) = self.desc.render else {
            return 0;
        };
        let frame = abi::VekaGpuFrame {
            size: size_of::<abi::VekaGpuFrame>() as u32,
            backend: f.native.backend as u32,
            device: f.native.device,
            queue: f.native.queue,
            texture: f.native_texture,
            format: abi::VEKA_GPU_BGRA8_UNORM,
            width: f.width,
            height: f.height,
            scale: f.scale,
            frame: f.frame,
            time: f.time,
            view: self.view,
            adapter_id: f.native.adapter_id,
        };
        // SAFETY: the plugin's function, with its own pointer, per veka_plugin.h.
        unsafe { render(self.desc.user, &frame) }
    }

    fn release(&mut self) {
        if let Some(release) = self.desc.release.take() {
            // SAFETY: once, per veka_plugin.h.
            unsafe { release(self.desc.user) };
        }
    }
}

impl Drop for PluginDrawing {
    fn drop(&mut self) {
        // Never registered (or replaced without release): the plugin still frees its `user`.
        veka_render_wgpu::gpu_views::GpuDrawing::release(self);
    }
}

/// What a view of a plugin keeps on its element, for the view that contains it (`child_call`).
struct Declared {
    name: Rc<str>,
    args: Rc<[(Option<String>, Val)]>,
    /// Its children, in order: what each one declared when it is a view of a plugin (interface 1.3).
    children: Vec<Option<Rc<Declared>>>,
    source_dir: Option<Rc<std::path::Path>>,
}

/// What a child declared, when it is a view of a plugin.
fn declared_of(e: &Element) -> Option<Rc<Declared>> {
    e.component_data()?.clone().downcast::<Declared>().ok()
}

/// A value (`VekaPluginValue*`).
struct Value(RefCell<Val>);

impl Call {
    fn new_value(&self, v: Val) -> *mut VekaPluginValue {
        let b = Box::new(Value(RefCell::new(v)));
        let p = std::ptr::from_ref::<Value>(&b).cast_mut().cast();
        self.arena.borrow_mut().push(b);
        p
    }

    /// A C copy of `s` that lives as long as the call (cut at a 0 byte).
    fn c_string(&self, s: &str, len: *mut usize) -> *const c_char {
        let s = s.split('\0').next().unwrap_or("");
        let c = CString::new(s).unwrap_or_default();
        let p = c.as_ptr();
        if !len.is_null() {
            // SAFETY: the plugin gives a place for the length.
            unsafe { *len = s.len() };
        }
        self.strings.borrow_mut().push(c);
        p
    }
}

/// # Safety
/// `call` is null or a call given by Veka, alive.
unsafe fn call_ref<'a>(call: *mut VekaPluginCall) -> Option<&'a Call> {
    // SAFETY: see above.
    unsafe { call.cast::<Call>().as_ref() }
}

/// # Safety
/// `v` is null or a value of an alive call.
unsafe fn value<'a>(v: *const VekaPluginValue) -> Option<&'a Value> {
    // SAFETY: see above.
    unsafe { v.cast::<Value>().as_ref() }
}

/// # Safety
/// `s` is null or a C string.
unsafe fn text(s: *const c_char) -> Option<String> {
    if s.is_null() {
        return None;
    }
    // SAFETY: see above.
    Some(unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned())
}

// --- The table -------------------------------------------------------------------------------------

static API: VekaPluginApi = VekaPluginApi {
    abi: VEKA_PLUGIN_ABI,
    size: size_of::<VekaPluginApi>() as u32,
    log: api_log,
    register_function: api_register_function,
    request_refresh: api_request_refresh,
    arg_count: api_arg_count,
    arg: api_arg,
    kind: api_kind,
    get_bool: api_get_bool,
    get_int: api_get_int,
    get_number: api_get_number,
    get_string: api_get_string,
    len: api_len,
    item: api_item,
    key: api_key,
    new_nothing: api_new_nothing,
    new_bool: api_new_bool,
    new_int: api_new_int,
    new_number: api_new_number,
    new_string: api_new_string,
    new_list: api_new_list,
    new_record: api_new_record,
    list_push: api_list_push,
    record_set: api_record_set,
    set_result: api_set_result,
    set_error: api_set_error,
    veka: api_veka,
    register_view: api_register_view,
    arg_label: api_arg_label,
    child_count: api_child_count,
    take_child: api_take_child,
    set_view: api_set_view,
    binding_get: api_binding_get,
    binding_retain: api_binding_retain,
    binding_release: api_binding_release,
    binding_update: api_binding_update,
    child_call: api_child_call,
    view_name: api_view_name,
    source_dir: api_source_dir,
    project_dir: api_project_dir,
    gpu_view: api_gpu_view,
    gpu_redraw: api_gpu_redraw,
    is_editor: editor::api_is_editor,
    document_text: editor::api_document_text,
    document_path: editor::api_document_path,
    document_count: editor::api_document_count,
    document_declaration: editor::api_document_declaration,
    document_argument: editor::api_document_argument,
    selection_get: editor::api_selection_get,
    selection_set: editor::api_selection_set,
    edit_begin: editor::api_edit_begin,
    edit_set_argument: editor::api_edit_set_argument,
    edit_insert_child: editor::api_edit_insert_child,
    edit_remove: editor::api_edit_remove,
    edit_end: editor::api_edit_end,
    resolve_asset: editor::api_resolve_asset,
    on_project_close: editor::api_on_project_close,
};

/// # Safety
/// `host` is null or a `HostCtx` (they are never freed).
unsafe fn host<'a>(host: *mut VekaPluginHost) -> Option<&'a HostCtx> {
    // SAFETY: see above.
    unsafe { host.cast::<HostCtx>().as_ref() }
}

unsafe extern "C" fn api_log(h: *mut VekaPluginHost, level: u32, message: *const c_char) {
    // SAFETY: from the plugin, per veka_plugin.h.
    let (Some(h), Some(m)) = (unsafe { host(h) }, unsafe { text(message) }) else {
        return;
    };
    let what = match level {
        abi::VEKA_PLUGIN_LOG_INFO => "",
        abi::VEKA_PLUGIN_LOG_WARNING => "warning: ",
        _ => "error: ",
    };
    eprintln!("[{} {}] {what}{m}", h.id, h.title);
    if level >= abi::VEKA_PLUGIN_LOG_ERROR
        && *h.loading.lock().unwrap_or_else(|e| e.into_inner())
        && let Ok(mut e) = h.errors.lock()
    {
        e.push(m);
    }
}

unsafe extern "C" fn api_register_function(
    h: *mut VekaPluginHost,
    name: *const c_char,
    function: abi::VekaPluginFn,
    user: *mut c_void,
) -> bool {
    // SAFETY: from the plugin, per veka_plugin.h.
    unsafe { register(h, name, function, user, false) }
}

unsafe extern "C" fn api_register_view(
    h: *mut VekaPluginHost,
    name: *const c_char,
    build: abi::VekaPluginFn,
    user: *mut c_void,
) -> bool {
    // SAFETY: from the plugin, per veka_plugin.h.
    unsafe { register(h, name, build, user, true) }
}

/// # Safety
/// From the plugin, per veka_plugin.h.
unsafe fn register(
    h: *mut VekaPluginHost,
    name: *const c_char,
    function: abi::VekaPluginFn,
    user: *mut c_void,
    view: bool,
) -> bool {
    // SAFETY: see above.
    let (Some(h), Some(name), Some(call)) = (unsafe { host(h) }, unsafe { text(name) }, function) else {
        return false;
    };
    let valid = {
        let mut b = name.bytes();
        b.next().is_some_and(|c| {
            if view {
                c.is_ascii_uppercase()
            } else {
                c.is_ascii_alphabetic() || c == b'_'
            }
        }) && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    if !valid || !*h.loading.lock().unwrap_or_else(|e| e.into_inner()) {
        return false;
    }
    let mut pending = if view { &h.pending_views } else { &h.pending }
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if pending.iter().any(|(n, _)| *n == name) {
        return false;
    }
    pending.push((name, Function { call, user }));
    true
}

unsafe extern "C" fn api_request_refresh(_: *mut VekaPluginHost) {
    if let Ok(r) = REFRESHER.lock()
        && let Some(r) = r.as_ref()
    {
        r.refresh();
    }
}

unsafe extern "C" fn api_arg_count(call: *mut VekaPluginCall) -> usize {
    // SAFETY: per veka_plugin.h.
    unsafe { call_ref(call) }.map_or(0, |c| c.args.len())
}

unsafe extern "C" fn api_arg(call: *mut VekaPluginCall, index: usize) -> *const VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { call_ref(call) }
        .and_then(|c| c.args.get(index))
        .map_or(std::ptr::null(), |b| std::ptr::from_ref::<Value>(b).cast())
}

/// A value; a `$state` gives its current value.
fn read(v: &Value) -> Val {
    match &*v.0.borrow() {
        Val::Binding(b) => Val::from_binding(&(b.get)()),
        other => other.clone(),
    }
}

fn kind_of(v: &Val) -> VekaPluginKind {
    match v {
        Val::Unit => abi::VEKA_PLUGIN_KIND_NOTHING,
        Val::Bool(_) => abi::VEKA_PLUGIN_KIND_BOOL,
        Val::Int(_) => abi::VEKA_PLUGIN_KIND_INT,
        Val::Float(_) => abi::VEKA_PLUGIN_KIND_NUMBER,
        Val::Str(_) => abi::VEKA_PLUGIN_KIND_STRING,
        Val::Array(_) | Val::Range(..) => abi::VEKA_PLUGIN_KIND_LIST,
        Val::Record(_) => abi::VEKA_PLUGIN_KIND_RECORD,
        Val::Binding(_) => abi::VEKA_PLUGIN_KIND_BINDING,
        _ => abi::VEKA_PLUGIN_KIND_OTHER,
    }
}

unsafe extern "C" fn api_kind(_: *mut VekaPluginCall, v: *const VekaPluginValue) -> VekaPluginKind {
    // SAFETY: per veka_plugin.h.
    unsafe { value(v) }.map_or(abi::VEKA_PLUGIN_KIND_NOTHING, |v| kind_of(&v.0.borrow()))
}

unsafe extern "C" fn api_get_bool(_: *mut VekaPluginCall, v: *const VekaPluginValue) -> bool {
    // SAFETY: per veka_plugin.h.
    unsafe { value(v) }.is_some_and(|v| matches!(read(v), Val::Bool(true)))
}

unsafe extern "C" fn api_get_int(_: *mut VekaPluginCall, v: *const VekaPluginValue) -> i64 {
    // SAFETY: per veka_plugin.h.
    unsafe { value(v) }.map_or(0, |v| match read(v) {
        Val::Int(i) => i,
        Val::Float(f) => f as i64,
        _ => 0,
    })
}

unsafe extern "C" fn api_get_number(_: *mut VekaPluginCall, v: *const VekaPluginValue) -> f64 {
    // SAFETY: per veka_plugin.h.
    unsafe { value(v) }.map_or(0.0, |v| match read(v) {
        Val::Int(i) => i as f64,
        Val::Float(f) => f,
        _ => 0.0,
    })
}

unsafe extern "C" fn api_get_string(
    call: *mut VekaPluginCall,
    v: *const VekaPluginValue,
    len: *mut usize,
) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    let (Some(c), Some(v)) = (unsafe { call_ref(call) }, unsafe { value(v) }) else {
        return std::ptr::null();
    };
    match &read(v) {
        Val::Str(s) => c.c_string(s, len),
        _ => std::ptr::null(),
    }
}

unsafe extern "C" fn api_len(_: *mut VekaPluginCall, v: *const VekaPluginValue) -> usize {
    // SAFETY: per veka_plugin.h.
    unsafe { value(v) }.map_or(0, |v| match &read(v) {
        Val::Array(a) => a.len(),
        Val::Range(lo, hi) => usize::try_from(hi - lo).unwrap_or(0),
        Val::Record(f) => f.len(),
        _ => 0,
    })
}

unsafe extern "C" fn api_item(
    call: *mut VekaPluginCall,
    v: *const VekaPluginValue,
    index: usize,
) -> *const VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    let (Some(c), Some(v)) = (unsafe { call_ref(call) }, unsafe { value(v) }) else {
        return std::ptr::null();
    };
    let item = match &read(v) {
        Val::Array(a) => a.get(index).cloned(),
        Val::Range(lo, hi) => i64::try_from(index)
            .ok()
            .map(|i| lo + i)
            .filter(|i| i < hi)
            .map(Val::Int),
        Val::Record(f) => f.get(index).map(|(_, v)| v.clone()),
        _ => None,
    };
    item.map_or(std::ptr::null(), |i| c.new_value(i).cast_const())
}

unsafe extern "C" fn api_key(
    call: *mut VekaPluginCall,
    v: *const VekaPluginValue,
    index: usize,
    len: *mut usize,
) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    let (Some(c), Some(v)) = (unsafe { call_ref(call) }, unsafe { value(v) }) else {
        return std::ptr::null();
    };
    match &read(v) {
        Val::Record(f) => f.get(index).map_or(std::ptr::null(), |(k, _)| c.c_string(k, len)),
        _ => std::ptr::null(),
    }
}

/// # Safety
/// `call` is null or an alive call.
unsafe fn make(call: *mut VekaPluginCall, v: Val) -> *mut VekaPluginValue {
    // SAFETY: see above.
    unsafe { call_ref(call) }.map_or(std::ptr::null_mut(), |c| c.new_value(v))
}

unsafe extern "C" fn api_new_nothing(call: *mut VekaPluginCall) -> *mut VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Unit) }
}

unsafe extern "C" fn api_new_bool(call: *mut VekaPluginCall, b: bool) -> *mut VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Bool(b)) }
}

unsafe extern "C" fn api_new_int(call: *mut VekaPluginCall, i: i64) -> *mut VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Int(i)) }
}

unsafe extern "C" fn api_new_number(call: *mut VekaPluginCall, n: f64) -> *mut VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Float(n)) }
}

unsafe extern "C" fn api_new_string(
    call: *mut VekaPluginCall,
    s: *const c_char,
    len: usize,
) -> *mut VekaPluginValue {
    let t = if s.is_null() || len == 0 {
        String::new()
    } else {
        // SAFETY: the plugin gives `len` bytes.
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(s.cast::<u8>(), len) }).into_owned()
    };
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Str(Rc::from(t))) }
}

unsafe extern "C" fn api_new_list(call: *mut VekaPluginCall) -> *mut VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Array(Rc::new(Vec::new()))) }
}

unsafe extern "C" fn api_new_record(call: *mut VekaPluginCall) -> *mut VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    unsafe { make(call, Val::Record(Rc::new(Vec::new()))) }
}

unsafe extern "C" fn api_list_push(
    _: *mut VekaPluginCall,
    list: *mut VekaPluginValue,
    item: *const VekaPluginValue,
) -> bool {
    // SAFETY: per veka_plugin.h.
    let (Some(l), Some(i)) = (unsafe { value(list) }, unsafe { value(item) }) else {
        return false;
    };
    let item = i.0.borrow().clone();
    match &mut *l.0.borrow_mut() {
        Val::Array(a) => {
            Rc::make_mut(a).push(item);
            true
        }
        _ => false,
    }
}

unsafe extern "C" fn api_record_set(
    _: *mut VekaPluginCall,
    record: *mut VekaPluginValue,
    key: *const c_char,
    item: *const VekaPluginValue,
) -> bool {
    // SAFETY: per veka_plugin.h.
    let (Some(r), Some(k), Some(i)) = (unsafe { value(record) }, unsafe { text(key) }, unsafe {
        value(item)
    }) else {
        return false;
    };
    let item = i.0.borrow().clone();
    match &mut *r.0.borrow_mut() {
        Val::Record(f) => {
            let f = Rc::make_mut(f);
            match f.iter_mut().find(|(n, _)| **n == *k) {
                Some(slot) => slot.1 = item,
                None => f.push((Rc::from(k), item)),
            }
            true
        }
        _ => false,
    }
}

unsafe extern "C" fn api_set_result(call: *mut VekaPluginCall, v: *const VekaPluginValue) {
    // SAFETY: per veka_plugin.h.
    if let Some(c) = unsafe { call_ref(call) } {
        // SAFETY: per veka_plugin.h.
        let v = unsafe { value(v) }.map_or(Val::Unit, |v| v.0.borrow().clone());
        *c.result.borrow_mut() = Some(Ok(v));
    }
}

unsafe extern "C" fn api_set_error(call: *mut VekaPluginCall, message: *const c_char) {
    // SAFETY: per veka_plugin.h.
    if let Some(c) = unsafe { call_ref(call) } {
        // SAFETY: per veka_plugin.h.
        let m = unsafe { text(message) }.unwrap_or_else(|| "error".into());
        *c.result.borrow_mut() = Some(Err(m));
    }
}

// --- Interface 1.1: views ------------------------------------------------------------------------------

unsafe extern "C" fn api_veka(_: *mut VekaPluginHost) -> *const c_void {
    BRIDGE.get().map_or(std::ptr::null(), |b| b.table)
}

unsafe extern "C" fn api_arg_label(
    call: *mut VekaPluginCall,
    index: usize,
    len: *mut usize,
) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    let Some(c) = (unsafe { call_ref(call) }) else {
        return std::ptr::null();
    };
    match c.labels.get(index) {
        Some(Some(l)) => {
            if !len.is_null() {
                // SAFETY: the plugin gives a place for the length.
                unsafe { *len = l.as_bytes().len() };
            }
            l.as_ptr()
        }
        _ => std::ptr::null(),
    }
}

unsafe extern "C" fn api_child_count(call: *mut VekaPluginCall) -> usize {
    // SAFETY: per veka_plugin.h. A declared view (`child_call`) has its children's calls but no elements.
    unsafe { call_ref(call) }.map_or(0, |c| c.children.borrow().len().max(c.child_calls.len()))
}

unsafe extern "C" fn api_take_child(call: *mut VekaPluginCall, index: usize) -> *mut c_void {
    // SAFETY: per veka_plugin.h.
    let Some(c) = (unsafe { call_ref(call) }) else {
        return std::ptr::null_mut();
    };
    let (Some(bridge), Some(child)) = (
        c.bridge,
        c.children.borrow_mut().get_mut(index).and_then(Option::take),
    ) else {
        return std::ptr::null_mut();
    };
    (bridge.to_c)(child)
}

unsafe extern "C" fn api_child_call(call: *mut VekaPluginCall, index: usize) -> *mut VekaPluginCall {
    // SAFETY: per veka_plugin.h.
    unsafe { call_ref(call) }
        .and_then(|c| c.child_calls.get(index)?.as_deref())
        .map_or(std::ptr::null_mut(), |c| std::ptr::from_ref(c).cast_mut().cast())
}

unsafe extern "C" fn api_view_name(call: *mut VekaPluginCall, len: *mut usize) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    let Some(name) = (unsafe { call_ref(call) }).and_then(|c| c.name.as_ref()) else {
        return std::ptr::null();
    };
    if !len.is_null() {
        // SAFETY: the plugin gives a place for the length.
        unsafe { *len = name.as_bytes().len() };
    }
    name.as_ptr()
}

/// `source_dir` (`which` 0) or `project_dir` (1) of a call, like `view_name`.
unsafe fn call_dir(call: *mut VekaPluginCall, which: usize, len: *mut usize) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    let Some(c) = (unsafe { call_ref(call) }) else {
        return std::ptr::null();
    };
    let mut dirs = c.dirs.borrow_mut();
    if dirs[which].is_none() {
        let dir = c.source_dir.as_deref().and_then(|d| match which {
            0 => Some(d.to_path_buf()),
            _ => veka_project::Project::find_for(d).map(|p| p.root().to_path_buf()),
        });
        dirs[which] = dir.and_then(|d| CString::new(d.to_string_lossy().into_owned()).ok());
    }
    let Some(s) = dirs[which].as_ref() else {
        return std::ptr::null();
    };
    if !len.is_null() {
        // SAFETY: the plugin gives a place for the length.
        unsafe { *len = s.as_bytes().len() };
    }
    // The text lives in the call, which outlives this function.
    s.as_ptr()
}

unsafe extern "C" fn api_source_dir(call: *mut VekaPluginCall, len: *mut usize) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    unsafe { call_dir(call, 0, len) }
}

unsafe extern "C" fn api_project_dir(call: *mut VekaPluginCall, len: *mut usize) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    unsafe { call_dir(call, 1, len) }
}

unsafe extern "C" fn api_gpu_view(
    call: *mut VekaPluginCall,
    key: *const c_char,
    desc: *const abi::VekaGpuViewDesc,
) -> *mut c_void {
    // SAFETY: per veka_plugin.h: `desc` is null or valid for the call.
    let Some(desc) = (unsafe { desc.as_ref() }).copied() else {
        return std::ptr::null_mut();
    };
    // From here, `desc.user` is released whatever happens (by `PluginDrawing`'s drop if not kept).
    let mut drawing = PluginDrawing { desc, view: 0 };
    if (desc.size as usize) < size_of::<abi::VekaGpuViewDesc>() {
        return std::ptr::null_mut();
    }
    // SAFETY: per veka_plugin.h.
    let (Some(c), Some(key)) = (unsafe { call_ref(call) }, unsafe { text(key) }) else {
        return std::ptr::null_mut();
    };
    let (Some(gpu), Some(bridge)) = (c.gpu.as_ref(), c.bridge) else {
        return std::ptr::null_mut();
    };
    gpu.seen.borrow_mut().insert(key.clone());
    let view = {
        let mut views = gpu.views.borrow_mut();
        match views.get(&key) {
            // Kept: this `desc` is released at once (`drawing` drops at the end).
            Some(v) => v.clone(),
            None => {
                use veka_render_wgpu::gpu_views::GpuView;
                // Its id is known once registered: registered empty, then given the plugin's drawing,
                // which now owns `desc.user` (the local one no longer releases it).
                let v = GpuView::new(Box::new(NoDrawing));
                let kept = PluginDrawing {
                    desc,
                    view: v.redraw_handle().id(),
                };
                drawing.desc.release = None;
                v.replace(Box::new(kept));
                views.insert(key, v.clone());
                v
            }
        }
    };
    let element = veka_ui::views::Image(view.image()).resizable().frame_flex(
        veka_ui::Flex::new().max(f32::INFINITY),
        veka_ui::Flex::new().max(f32::INFINITY),
    );
    (bridge.to_c)(element)
}

/// The drawing of a GPU view before the plugin's is given.
struct NoDrawing;

impl veka_render_wgpu::gpu_views::GpuDrawing for NoDrawing {
    fn render(&mut self, _: &veka_render_wgpu::gpu_views::GpuFrame) -> u32 {
        0
    }
}

unsafe extern "C" fn api_gpu_redraw(view: u64) {
    veka_render_wgpu::gpu_views::GpuRedraw::from_id(view).request();
}

unsafe extern "C" fn api_set_view(call: *mut VekaPluginCall, element: *mut c_void) {
    // SAFETY: per veka_plugin.h.
    let Some(c) = (unsafe { call_ref(call) }) else {
        return;
    };
    let Some(bridge) = c.bridge.or_else(|| BRIDGE.get().copied()) else {
        return;
    };
    // SAFETY: a `VekaElement *` the plugin owns (per veka_plugin.h).
    if let Some(e) = unsafe { (bridge.from_c)(element) } {
        *c.view.borrow_mut() = Some(e);
    }
}

unsafe extern "C" fn api_binding_get(
    call: *mut VekaPluginCall,
    v: *const VekaPluginValue,
) -> *const VekaPluginValue {
    // SAFETY: per veka_plugin.h.
    let (Some(c), Some(v)) = (unsafe { call_ref(call) }, unsafe { value(v) }) else {
        return std::ptr::null();
    };
    if !matches!(*v.0.borrow(), Val::Binding(_)) {
        return std::ptr::null();
    }
    c.new_value(read(v)).cast_const()
}

unsafe extern "C" fn api_binding_retain(
    _: *mut VekaPluginCall,
    v: *const VekaPluginValue,
) -> *mut VekaPluginBinding {
    // SAFETY: per veka_plugin.h.
    match unsafe { value(v) }.map(|v| v.0.borrow().clone()) {
        Some(Val::Binding(b)) => Box::into_raw(Box::new(b)).cast(),
        _ => std::ptr::null_mut(),
    }
}

unsafe extern "C" fn api_binding_release(b: *mut VekaPluginBinding) {
    if !b.is_null() {
        // SAFETY: from `binding_retain`, released once (per veka_plugin.h).
        drop(unsafe { Box::from_raw(b.cast::<veka_ui::schema::Binding>()) });
    }
}

unsafe extern "C" fn api_binding_update(b: *mut VekaPluginBinding, f: abi::VekaPluginFn, user: *mut c_void) {
    // SAFETY: from `binding_retain`, not released (per veka_plugin.h).
    let (Some(b), Some(f)) = (unsafe { b.cast::<veka_ui::schema::Binding>().as_ref() }, f) else {
        return;
    };
    let b = b.clone();
    let call = Call::with_args([(None, Val::from_binding(&(b.get)()))]);
    // SAFETY: the plugin's function, with its own pointer.
    unsafe { f(user, std::ptr::from_ref(&call).cast_mut().cast()) };
    if let Some(Ok(v)) = call.result.into_inner() {
        (b.set)(v.to_binding());
    }
}
