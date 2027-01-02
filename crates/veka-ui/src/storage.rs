//! Settings that outlive the app, as SwiftUI's `@AppStorage` and `@SceneStorage`.
//!
//! [`AppStorage::new`] gives a [`State`] whose value is read from a store, a [`UserDefaults`], and
//! written back to it on each change: every view that uses the same key sees the same value, and it is
//! there again at the next launch. [`SceneStorage::new`] does the same for one window: each window keeps
//! its own value, found again when it opens again.
//!
//! The app's store is a JSON file, `settings.json`, in the folder of its data (`%APPDATA%\<id>\` on
//! Windows, `~/Library/Application Support/<id>/` on macOS), named by [`set_app_id`]. It is written on a
//! thread of its own, without holding up the interface, through a temporary file renamed over the old
//! one. Until an id is given (tests, a view on its own), the store keeps its values in memory only.
//!
//! ```
//! # use veka_ui::prelude::*;
//! fn reglages() -> impl View {
//!     component(|| {
//!         let taille = AppStorage::new("fontSize", 14.0);
//!         let compact = AppStorage::new("compact", false);
//!         VStack![
//!             Slider(taille, 10.0..=24.0),
//!             Toggle("Compact", compact),
//!         ]
//!     })
//! }
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

use serde_json::{Map, Value};
use veka_foundation::Color;

use crate::date::{Date, DateTime, Time};
use crate::element::Element;
use crate::env::Environment;
use crate::shared::ObservationRegistrar;
use crate::state::{self, State};
use crate::views::EnvironmentKey;

/// A stored value, as JSON.
pub type StorageValue = Value;

/// A type `AppStorage` can keep: booleans, numbers, texts, dates, colors, their `Option` and `Vec`.
/// An enumeration is kept by its raw value:
///
/// ```
/// # use veka_ui::{Storable, StorageValue};
/// #[derive(Clone, Copy, PartialEq)]
/// enum Theme { Light, Dark }
///
/// impl Storable for Theme {
///     fn to_storage(&self) -> StorageValue {
///         match self { Theme::Light => "light", Theme::Dark => "dark" }.into()
///     }
///     fn from_storage(value: &StorageValue) -> Option<Self> {
///         match value.as_str()? { "light" => Some(Theme::Light), "dark" => Some(Theme::Dark), _ => None }
///     }
/// }
/// ```
pub trait Storable: Clone + PartialEq + 'static {
    fn to_storage(&self) -> StorageValue;
    /// `None` when the stored value is not of this type: the default is used instead.
    fn from_storage(value: &StorageValue) -> Option<Self>;
}

impl Storable for bool {
    fn to_storage(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_storage(value: &Value) -> Option<Self> {
        value.as_bool()
    }
}

macro_rules! storable_int {
    ($($t:ty),*) => {$(
        impl Storable for $t {
            fn to_storage(&self) -> Value {
                Value::from(*self)
            }
            fn from_storage(value: &Value) -> Option<Self> {
                if let Some(i) = value.as_i64() {
                    return <$t>::try_from(i).ok();
                }
                if let Some(u) = value.as_u64() {
                    return <$t>::try_from(u).ok();
                }
                // A number written with a decimal point by hand.
                value.as_f64().filter(|f| f.fract() == 0.0).and_then(|f| <$t>::try_from(f as i64).ok())
            }
        }
    )*};
}
storable_int!(i8, i16, i32, i64, u8, u16, u32, u64, isize, usize);

impl Storable for f64 {
    fn to_storage(&self) -> Value {
        Value::from(*self)
    }
    fn from_storage(value: &Value) -> Option<Self> {
        value.as_f64()
    }
}

impl Storable for f32 {
    fn to_storage(&self) -> Value {
        Value::from(*self as f64)
    }
    fn from_storage(value: &Value) -> Option<Self> {
        value.as_f64().map(|f| f as f32)
    }
}

impl Storable for String {
    fn to_storage(&self) -> Value {
        Value::String(self.clone())
    }
    fn from_storage(value: &Value) -> Option<Self> {
        value.as_str().map(str::to_owned)
    }
}

impl Storable for Color {
    /// `[r, g, b, a]`, from 0 to 1.
    fn to_storage(&self) -> Value {
        Value::from(vec![self.r as f64, self.g as f64, self.b as f64, self.a as f64])
    }
    fn from_storage(value: &Value) -> Option<Self> {
        let a = value.as_array()?;
        let c = |i: usize| a.get(i).and_then(Value::as_f64).map(|f| f as f32);
        Some(Color::rgba(c(0)?, c(1)?, c(2)?, c(3).unwrap_or(1.0)))
    }
}

impl Storable for Date {
    /// `"2026-12-12"`.
    fn to_storage(&self) -> Value {
        Value::String(self.to_string())
    }
    fn from_storage(value: &Value) -> Option<Self> {
        Date::parse(value.as_str()?)
    }
}

impl Storable for Time {
    /// `"14:30:00"`.
    fn to_storage(&self) -> Value {
        Value::String(self.to_string())
    }
    fn from_storage(value: &Value) -> Option<Self> {
        Time::parse(value.as_str()?)
    }
}

impl Storable for DateTime {
    /// Seconds since January 1, 1970.
    fn to_storage(&self) -> Value {
        Value::from(self.seconds_since_epoch())
    }
    fn from_storage(value: &Value) -> Option<Self> {
        value.as_i64().map(DateTime::from_seconds_since_epoch)
    }
}

impl<T: Storable> Storable for Option<T> {
    /// `null` for `None`.
    fn to_storage(&self) -> Value {
        self.as_ref().map_or(Value::Null, T::to_storage)
    }
    fn from_storage(value: &Value) -> Option<Self> {
        if value.is_null() {
            Some(None)
        } else {
            T::from_storage(value).map(Some)
        }
    }
}

impl<T: Storable> Storable for Vec<T> {
    fn to_storage(&self) -> Value {
        Value::Array(self.iter().map(T::to_storage).collect())
    }
    fn from_storage(value: &Value) -> Option<Self> {
        value.as_array()?.iter().map(T::from_storage).collect()
    }
}

/// Where a store reads and writes its contents (a JSON text): a file, or the host app's own storage.
pub trait StorageBackend {
    /// The contents written last time, `None` the first time.
    fn load(&self) -> Option<String>;
    /// Keeps `contents`, the whole store, after each change.
    fn save(&self, contents: &str);
    /// Returns once what `save` was given is kept.
    fn flush(&self) {}
}

/// The part of a store a value belongs to: the app's, or one window's.
type Scope = Option<Rc<str>>;

struct Inner {
    app: RefCell<Map<String, Value>>,
    /// Window id → its values.
    scenes: RefCell<Map<String, Value>>,
    /// (scope, key) → the key of the registrar.
    ids: RefCell<HashMap<(Scope, String), u32>>,
    registrar: ObservationRegistrar,
    backend: Option<Box<dyn StorageBackend>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(b) = &self.backend {
            b.flush();
        }
    }
}

/// A store of settings, as Foundation's `UserDefaults`: named values kept as JSON. Cloning it gives
/// another handle to the same store.
///
/// [`UserDefaults::standard()`] is the app's; another one (`in_memory`, `file`, `with_backend`) serves
/// tests or a group of settings, put above views by `.default_app_storage(store)`.
#[derive(Clone)]
pub struct UserDefaults(Rc<Inner>);

impl PartialEq for UserDefaults {
    /// The same store.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for UserDefaults {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "UserDefaults({})", self.to_json())
    }
}

impl Default for UserDefaults {
    fn default() -> Self {
        Self::in_memory()
    }
}

impl UserDefaults {
    /// A store kept in memory only: its values are lost when the app quits.
    pub fn in_memory() -> Self {
        Self::make(None)
    }

    /// A store kept by `backend`, read from it now.
    pub fn with_backend(backend: impl StorageBackend + 'static) -> Self {
        Self::make(Some(Box::new(backend)))
    }

    /// A store kept in the JSON file `path` (created with its folders on the first change).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::with_backend(FileBackend::new(path.into()))
    }

    fn make(backend: Option<Box<dyn StorageBackend>>) -> Self {
        let (mut app, mut scenes) = (Map::new(), Map::new());
        if let Some(Ok(Value::Object(mut all))) = backend
            .as_ref()
            .and_then(|b| b.load())
            .map(|t| serde_json::from_str::<Value>(&t))
        {
            if let Some(Value::Object(a)) = all.remove("app") {
                app = a;
            }
            if let Some(Value::Object(s)) = all.remove("scenes") {
                scenes = s;
            }
        }
        UserDefaults(Rc::new(Inner {
            app: RefCell::new(app),
            scenes: RefCell::new(scenes),
            ids: RefCell::default(),
            registrar: ObservationRegistrar::new(),
            backend,
        }))
    }

    /// The app's store: the file named by [`set_app_id`], or memory until then.
    pub fn standard() -> Self {
        STANDARD.with(|s| s.borrow_mut().get_or_insert_with(UserDefaults::in_memory).clone())
    }

    /// The value of `key`, `None` if it has none. The view being evaluated reads it again when it changes.
    pub fn value(&self, key: &str) -> Option<StorageValue> {
        self.read(&None, key)
    }

    /// Gives `key` the value `value`, kept at once.
    pub fn set_value(&self, key: &str, value: StorageValue) {
        self.write(&None, key, Some(value));
    }

    /// The value of `key`, if it has one of type `T`.
    pub fn get<T: Storable>(&self, key: &str) -> Option<T> {
        self.value(key).as_ref().and_then(T::from_storage)
    }

    pub fn set<T: Storable>(&self, key: &str, value: &T) {
        self.set_value(key, value.to_storage());
    }

    /// Forgets `key`: the views that keep it go back to their default.
    pub fn remove(&self, key: &str) {
        self.write(&None, key, None);
    }

    /// The keys of the app's values, in order.
    pub fn keys(&self) -> Vec<String> {
        self.0.registrar.access(None);
        self.0.app.borrow().keys().cloned().collect()
    }

    /// Forgets every value, the windows' too.
    pub fn remove_all(&self) {
        self.0.app.borrow_mut().clear();
        self.0.scenes.borrow_mut().clear();
        self.0.registrar.changed(None);
        self.save();
    }

    /// Returns once every change is written (before the app quits).
    pub fn flush(&self) {
        if let Some(b) = &self.0.backend {
            b.flush();
        }
    }

    /// The whole store as JSON: `{"app": {…}, "scenes": {"window id": {…}}}`.
    pub fn to_json(&self) -> String {
        let mut all = Map::new();
        all.insert("app".into(), Value::Object(self.0.app.borrow().clone()));
        all.insert("scenes".into(), Value::Object(self.0.scenes.borrow().clone()));
        serde_json::to_string_pretty(&Value::Object(all)).unwrap_or_default()
    }

    fn id(&self, scope: &Scope, key: &str) -> u32 {
        let mut ids = self.0.ids.borrow_mut();
        let next = ids.len() as u32;
        *ids.entry((scope.clone(), key.to_owned())).or_insert(next)
    }

    fn read(&self, scope: &Scope, key: &str) -> Option<Value> {
        self.0.registrar.access(Some(self.id(scope, key)));
        match scope {
            None => self.0.app.borrow().get(key).cloned(),
            Some(s) => self.0.scenes.borrow().get(&**s).and_then(|m| m.get(key)).cloned(),
        }
    }

    fn write(&self, scope: &Scope, key: &str, value: Option<Value>) {
        let changed = match scope {
            None => {
                let mut app = self.0.app.borrow_mut();
                put(&mut app, key, value)
            }
            Some(s) => {
                let mut scenes = self.0.scenes.borrow_mut();
                let entry = scenes
                    .entry(s.to_string())
                    .or_insert_with(|| Value::Object(Map::new()));
                if !entry.is_object() {
                    *entry = Value::Object(Map::new());
                }
                let Value::Object(m) = entry else { unreachable!() };
                let changed = put(m, key, value);
                if m.is_empty() {
                    scenes.remove(&**s);
                }
                changed
            }
        };
        if changed {
            let id = self.id(scope, key);
            self.0.registrar.changed(Some(id));
            self.save();
        }
    }

    fn save(&self) {
        if let Some(b) = &self.0.backend {
            b.save(&self.to_json());
        }
    }
}

/// Puts (or removes) `key` in `map`; true if it changed.
fn put(map: &mut Map<String, Value>, key: &str, value: Option<Value>) -> bool {
    match value {
        Some(v) => {
            if map.get(key) == Some(&v) {
                return false;
            }
            map.insert(key.to_owned(), v);
            true
        }
        None => map.remove(key).is_some(),
    }
}

thread_local! {
    static STANDARD: RefCell<Option<UserDefaults>> = const { RefCell::new(None) };
    static APP_ID: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Surface → the id of its window, for `SceneStorage`.
    static SCENES: RefCell<HashMap<u32, Rc<str>>> = RefCell::new(HashMap::new());
}

/// Names the app (`"com.example.notes"`), which names the folder of its data: `AppStorage` is then
/// kept in its `settings.json`. The app runner calls it with the id given to the app (or the name of the
/// program).
pub fn set_app_id(id: &str) {
    APP_ID.with(|a| *a.borrow_mut() = Some(id.to_owned()));
    #[cfg(not(target_arch = "wasm32"))]
    let store = match app_data_dir() {
        Some(dir) => UserDefaults::file(dir.join("settings.json")),
        None => UserDefaults::in_memory(),
    };
    #[cfg(target_arch = "wasm32")]
    let store = UserDefaults::in_memory();
    set_standard_defaults(store);
}

/// The id given by [`set_app_id`].
pub fn app_id() -> Option<String> {
    APP_ID.with(|a| a.borrow().clone())
}

/// Replaces the app's store (the host app's own storage, a store for tests). The old one is written out.
pub fn set_standard_defaults(store: UserDefaults) {
    let old = STANDARD.with(|s| s.borrow_mut().replace(store));
    if let Some(old) = old {
        old.flush();
        // The views that read the old store read the new one.
        old.0.registrar.changed(None);
    }
}

/// The folder of the app's data: `%APPDATA%\<id>` on Windows, `~/Library/Application Support/<id>` on
/// macOS, `$XDG_CONFIG_HOME/<id>` (or `~/.config/<id>`) elsewhere. `None` without an id.
pub fn app_data_dir() -> Option<PathBuf> {
    let id = app_id()?;
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))?
    };
    Some(base.join(id))
}

/// Names the window of `surface` for `SceneStorage` (`None`: forgets it).
pub(crate) fn set_scene(surface: u32, id: Option<&str>) {
    SCENES.with(|s| match id {
        Some(id) => {
            s.borrow_mut().insert(surface, Rc::from(id));
        }
        None => {
            s.borrow_mut().remove(&surface);
        }
    });
}

/// The window of the view being evaluated.
fn current_scene() -> Rc<str> {
    let surface = state::current_owner().map(|o| o.surface);
    surface
        .and_then(|s| SCENES.with(|m| m.borrow().get(&s).cloned()))
        .unwrap_or_else(|| Rc::from("main"))
}

/// The store of the view being evaluated: the one put above by `.default_app_storage`, or the app's.
fn current_store() -> UserDefaults {
    Environment::get::<DefaultAppStorageKey>().unwrap_or_else(UserDefaults::standard)
}

/// A state read from `store` and written back to it, in `scope`.
fn stored<T: Storable>(store: UserDefaults, scope: Scope, key: &str, default: T) -> State<T> {
    let wanted = store
        .read(&scope, key)
        .as_ref()
        .and_then(T::from_storage)
        .unwrap_or(default);
    let state = State::new_with(|| wanted.clone());
    // Changed elsewhere (another view, `remove`): take the store's value, quietly, as the view is being
    // evaluated anyway.
    if state.with(|v| *v != wanted) {
        state.update_quietly(|v| *v = wanted);
    }
    let key = key.to_owned();
    state.on_write(move |v: &T| store.write(&scope, &key, Some(v.to_storage())));
    state
}

/// A setting kept by the app, as SwiftUI's `@AppStorage`: [`AppStorage::new`] gives a [`State`] (used
/// as any other, in a `Toggle`, with `+=`…) read from the app's store and written to it on each change.
/// Every view with the same key shares the value, kept at the next launch. Call it while a view is
/// evaluated, always in the same order, as `State::new`.
pub struct AppStorage;

impl AppStorage {
    /// The value of `key`, `default` until it has one.
    #[allow(clippy::new_ret_no_self)]
    pub fn new<T: Storable>(key: &str, default: T) -> State<T> {
        stored(current_store(), None, key, default)
    }

    /// The same, kept by `store`.
    pub fn new_in<T: Storable>(key: &str, default: T, store: &UserDefaults) -> State<T> {
        stored(store.clone(), None, key, default)
    }
}

/// A value kept for one window, as SwiftUI's `@SceneStorage`: [`SceneStorage::new`] gives a [`State`]
/// that each window keeps for itself (the tab it shows, a split's width), found again when the window
/// opens again.
pub struct SceneStorage;

impl SceneStorage {
    /// The value of `key` for this window, `default` until it has one.
    #[allow(clippy::new_ret_no_self)]
    pub fn new<T: Storable>(key: &str, default: T) -> State<T> {
        stored(current_store(), Some(current_scene()), key, default)
    }
}

/// For the bindings (`.vk`, C): the value of `key` in the store of the view being evaluated, for its
/// window if `scene`.
#[doc(hidden)]
pub fn read_current(scene: bool, key: &str) -> Option<StorageValue> {
    let scope = scene.then(current_scene);
    current_store().read(&scope, key)
}

/// For the bindings: a writer of `key` in the store of the view being evaluated (for its window if
/// `scene`), to call later, from an action.
#[doc(hidden)]
pub fn writer_current(scene: bool, key: &str) -> impl Fn(StorageValue) + 'static {
    let scope = scene.then(current_scene);
    let store = current_store();
    let key = key.to_owned();
    move |v| store.write(&scope, &key, Some(v))
}

/// The key of `.default_app_storage(…)`.
pub struct DefaultAppStorageKey;

impl EnvironmentKey for DefaultAppStorageKey {
    type Value = Option<UserDefaults>;
    fn default_value() -> Self::Value {
        None
    }
    fn same(a: &Self::Value, b: &Self::Value) -> bool {
        a == b
    }
}

impl Element {
    /// The views inside this one keep their `AppStorage` and `SceneStorage` in `store` instead of the
    /// app's, as SwiftUI's `.defaultAppStorage(_:)`.
    pub fn default_app_storage(self, store: UserDefaults) -> Element {
        self.environment::<DefaultAppStorageKey>(Some(store))
    }
}

/// A store's file, written on a thread of its own.
#[cfg(not(target_arch = "wasm32"))]
struct FileBackend {
    path: PathBuf,
    tx: Option<std::sync::mpsc::Sender<Write>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(target_arch = "wasm32"))]
enum Write {
    Save(String),
    Flush(std::sync::mpsc::Sender<()>),
}

#[cfg(not(target_arch = "wasm32"))]
impl FileBackend {
    fn new(path: PathBuf) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<Write>();
        let target = path.clone();
        let thread = std::thread::Builder::new()
            .name("veka-settings".into())
            .spawn(move || {
                let mut next = rx.recv().ok();
                while let Some(msg) = next.take() {
                    match msg {
                        Write::Save(mut contents) => {
                            // Only the last of the waiting saves matters.
                            loop {
                                match rx.try_recv() {
                                    Ok(Write::Save(c)) => contents = c,
                                    Ok(other) => {
                                        next = Some(other);
                                        break;
                                    }
                                    Err(_) => break,
                                }
                            }
                            if let Err(e) = write_atomically(&target, &contents) {
                                eprintln!("Veka: settings not written to {}: {e}", target.display());
                            }
                        }
                        Write::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                    if next.is_none() {
                        next = rx.recv().ok();
                    }
                }
            })
            .ok();
        FileBackend {
            path,
            tx: thread.as_ref().map(|_| tx),
            thread,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_atomically(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}

#[cfg(not(target_arch = "wasm32"))]
impl StorageBackend for FileBackend {
    fn load(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok()
    }

    fn save(&self, contents: &str) {
        match &self.tx {
            Some(tx) => {
                let _ = tx.send(Write::Save(contents.to_owned()));
            }
            None => {
                let _ = write_atomically(&self.path, contents);
            }
        }
    }

    fn flush(&self) {
        if let Some(tx) = &self.tx {
            let (done, wait) = std::sync::mpsc::channel();
            if tx.send(Write::Flush(done)).is_ok() {
                // Not forever: when the process ends, Windows stops the writing thread before the
                // thread-local stores are dropped, and nothing would ever answer.
                let _ = wait.recv_timeout(FLUSH_TIMEOUT);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for FileBackend {
    fn drop(&mut self) {
        // The thread ends once it has written what it was given; waiting for it is not needed, and it
        // may already be stopped by the end of the process.
        drop(self.tx.take());
        drop(self.thread.take());
    }
}

/// How long [`FileBackend::flush`] waits for the writing thread.
#[cfg(not(target_arch = "wasm32"))]
const FLUSH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// At the end of a process on Windows, the writing thread is stopped before the store is dropped: its
    /// channel stays open but nothing answers. Dropping the store must still return.
    #[test]
    fn a_store_whose_writing_thread_was_stopped_is_dropped_without_waiting_forever() {
        let (tx, rx) = std::sync::mpsc::channel::<Write>();
        std::mem::forget(rx);
        let backend = FileBackend {
            path: std::env::temp_dir().join("veka-never-written.json"),
            tx: Some(tx),
            thread: None,
        };
        let store = UserDefaults::with_backend(backend);
        let start = std::time::Instant::now();
        drop(store);
        assert!(start.elapsed() < FLUSH_TIMEOUT * 2);
    }
}
