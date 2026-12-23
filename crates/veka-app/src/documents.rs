//! Document apps, as SwiftUI's `DocumentGroup`: one window per document, the File menu (New, Open,
//! Open Recent, Save, Save As, Revert to Saved, Close), the file's name and the edited mark in the title,
//! the alert when an edited document closes, the recent files, and a copy of each edited document every
//! 30 seconds, brought back at the next launch if the app crashed.

use std::any::Any;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use veka_foundation::{Key, Modifiers};
use veka_platform::WindowDesc;
use veka_ui::views::{
    AlertAction, Bind, Button, CommandGroup, CommandGroupPlacement, CommandGroupPosition, Divider, Menu,
};
use veka_ui::{
    ContentType, Document, Element, FileDocument, Shared, UndoManager, UserDefaults, View, component,
};

/// The key of the recent files in the app's settings.
const RECENT_KEY: &str = "veka.recentDocuments";
/// The most recent files kept.
const RECENT_MAX: usize = 10;

/// A document of any type, for the app.
pub(crate) trait AnyDoc {
    fn as_any(&self) -> &dyn Any;
    fn is_edited(&self) -> bool;
    fn display_name(&self) -> String;
    fn path(&self) -> Option<PathBuf>;
    fn save_as(&self, path: &Path) -> Result<(), String>;
    fn revert(&self) -> Result<(), String>;
    fn bytes(&self) -> Result<Vec<u8>, String>;
    fn undo_manager(&self) -> UndoManager;
    fn mark_edited(&self);
    fn set_path(&self, path: Option<PathBuf>);
}

impl<D: FileDocument> AnyDoc for Document<D> {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn is_edited(&self) -> bool {
        Document::is_edited(self)
    }
    fn display_name(&self) -> String {
        Document::display_name(self)
    }
    fn path(&self) -> Option<PathBuf> {
        Document::path(self)
    }
    fn save_as(&self, path: &Path) -> Result<(), String> {
        Document::save_as(self, path)
    }
    fn revert(&self) -> Result<(), String> {
        Document::revert(self)
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Document::bytes(self)
    }
    fn undo_manager(&self) -> UndoManager {
        Document::undo_manager(self)
    }
    fn mark_edited(&self) {
        Document::mark_edited(self)
    }
    fn set_path(&self, path: Option<PathBuf>) {
        Document::set_path(self, path)
    }
}

/// A kind of document of the app (`App::document_group`).
pub(crate) trait DocKind {
    fn readable(&self) -> Vec<ContentType>;
    fn writable(&self) -> Vec<ContentType>;
    fn desc(&self) -> WindowDesc;
    fn new_document(&self) -> Rc<dyn AnyDoc>;
    fn read_bytes(&self, bytes: &[u8]) -> Result<Rc<dyn AnyDoc>, String>;
    fn view(&self, doc: &Rc<dyn AnyDoc>) -> Element;
}

pub(crate) struct Typed<D> {
    pub new: Rc<dyn Fn() -> D>,
    pub editor: Rc<dyn Fn(Document<D>) -> Element>,
    pub desc: WindowDesc,
}

impl<D: FileDocument> DocKind for Typed<D> {
    fn readable(&self) -> Vec<ContentType> {
        D::readable_types()
    }
    fn writable(&self) -> Vec<ContentType> {
        D::writable_types()
    }
    fn desc(&self) -> WindowDesc {
        self.desc.clone()
    }
    fn new_document(&self) -> Rc<dyn AnyDoc> {
        Rc::new(Document::new((self.new)()))
    }
    fn read_bytes(&self, bytes: &[u8]) -> Result<Rc<dyn AnyDoc>, String> {
        Ok(Rc::new(Document::new(D::read(bytes)?)))
    }
    fn view(&self, doc: &Rc<dyn AnyDoc>) -> Element {
        let doc = doc
            .as_any()
            .downcast_ref::<Document<D>>()
            .expect("a document of this group")
            .clone();
        let editor = self.editor.clone();
        component(move || editor(doc.clone()))
    }
}

/// A document of a `.vk` `documentGroup`: an object of its `@Observable class`.
pub(crate) struct VkDoc {
    program: veka_lang::Program,
    obj: veka_lang::Obj,
    path: RefCell<Option<PathBuf>>,
    undo: UndoManager,
    /// The bytes at the last save (or opening): edited while they differ.
    saved: RefCell<Vec<u8>>,
    /// A copy brought back after a crash: edited until saved.
    forced: std::cell::Cell<bool>,
}

impl AnyDoc for VkDoc {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn is_edited(&self) -> bool {
        self.forced.get() || self.bytes().is_ok_and(|b| b != *self.saved.borrow())
    }
    fn display_name(&self) -> String {
        self.path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Untitled".into())
    }
    fn path(&self) -> Option<PathBuf> {
        self.path.borrow().clone()
    }
    fn save_as(&self, path: &Path) -> Result<(), String> {
        let bytes = self.bytes()?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".veka-saving");
        std::fs::write(&tmp, &bytes)
            .and_then(|()| std::fs::rename(&tmp, path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        *self.path.borrow_mut() = Some(path.to_path_buf());
        *self.saved.borrow_mut() = bytes;
        self.forced.set(false);
        Ok(())
    }
    fn revert(&self) -> Result<(), String> {
        let path = self.path().ok_or("the document has no file yet")?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let fresh = self.program.object_from_bytes(self.obj.class(), &bytes)?;
        for (k, v) in fresh.fields_untracked() {
            self.obj.set(&k, v)?;
        }
        self.undo.remove_all();
        *self.saved.borrow_mut() = self.bytes()?;
        self.forced.set(false);
        Ok(())
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        self.program.object_to_bytes(&self.obj)
    }
    fn undo_manager(&self) -> UndoManager {
        self.undo.clone()
    }
    fn mark_edited(&self) {
        self.forced.set(true);
    }
    fn set_path(&self, path: Option<PathBuf>) {
        *self.path.borrow_mut() = path;
    }
}

/// A `.vk` `documentGroup Class(types: […], name: "…") { … }`.
pub(crate) struct VkKind {
    pub program: veka_lang::Program,
    pub class: String,
    pub types: Vec<ContentType>,
    pub desc: WindowDesc,
}

impl VkKind {
    fn doc(&self, obj: veka_lang::Obj) -> Rc<dyn AnyDoc> {
        let saved = self.program.object_to_bytes(&obj).unwrap_or_default();
        Rc::new(VkDoc {
            program: self.program.clone(),
            obj,
            path: RefCell::new(None),
            undo: UndoManager::new(),
            saved: RefCell::new(saved),
            forced: std::cell::Cell::new(false),
        })
    }
}

impl DocKind for VkKind {
    fn readable(&self) -> Vec<ContentType> {
        self.types.clone()
    }
    fn writable(&self) -> Vec<ContentType> {
        self.types.clone()
    }
    fn desc(&self) -> WindowDesc {
        self.desc.clone()
    }
    fn new_document(&self) -> Rc<dyn AnyDoc> {
        match self.program.new_object(&self.class) {
            Ok(obj) => self.doc(obj),
            Err(e) => {
                eprintln!("Veka: `documentGroup {}`: {e}", self.class);
                self.doc(veka_lang::Obj::new(&self.class, Vec::new()))
            }
        }
    }
    fn read_bytes(&self, bytes: &[u8]) -> Result<Rc<dyn AnyDoc>, String> {
        Ok(self.doc(self.program.object_from_bytes(&self.class, bytes)?))
    }
    fn view(&self, doc: &Rc<dyn AnyDoc>) -> Element {
        let doc = doc
            .as_any()
            .downcast_ref::<VkDoc>()
            .expect("a document of this group");
        self.program.document_view(&doc.obj)
    }
}

/// The `documentGroup`s of a `.vk` program: their kinds, with `types:` (extensions), `name:` (the kind's
/// name) and the usual window settings.
pub(crate) fn vk_kinds(program: &veka_lang::Program) -> Vec<Rc<dyn DocKind>> {
    let mut out: Vec<Rc<dyn DocKind>> = Vec::new();
    for class in program.document_groups() {
        let args = match program.window_args(&class) {
            Some(Ok(a)) => a,
            Some(Err(e)) => {
                eprintln!("Veka: `documentGroup {class}`: {e}");
                continue;
            }
            None => continue,
        };
        let mut extensions = Vec::new();
        let mut name = class.clone();
        let mut rest = Vec::new();
        for (label, v) in args {
            match (label.as_deref(), &v) {
                (Some("types"), veka_lang::Val::Array(items)) => {
                    extensions.extend(items.iter().filter_map(|i| match i {
                        veka_lang::Val::Str(s) => Some(s.trim_start_matches('.').to_lowercase()),
                        _ => None,
                    }));
                }
                (Some("name"), veka_lang::Val::Str(s)) => name = s.to_string(),
                _ => rest.push((label, v)),
            }
        }
        let desc = match crate::vk_window_desc(&class, &rest) {
            Ok(mut d) => {
                if !rest.iter().any(|(l, _)| l.as_deref() == Some("title")) {
                    d.title = "Untitled".into();
                }
                d
            }
            Err(e) => {
                eprintln!("Veka: `documentGroup {class}`: {e}");
                WindowDesc::new("Untitled")
            }
        };
        let types = vec![ContentType {
            name,
            extensions: if extensions.is_empty() {
                vec!["txt".into()]
            } else {
                extensions
            },
        }];
        out.push(Rc::new(VkKind {
            program: program.clone(),
            class,
            types,
            desc,
        }));
    }
    out
}

/// A document whose kinds are known only at run time (the C API): its bytes, read and written by the
/// editor. Cloning it gives another handle to the same document.
#[derive(Clone)]
pub struct BytesDocument(Rc<BytesInner>);

struct BytesInner {
    bytes: RefCell<Vec<u8>>,
    registrar: veka_ui::ObservationRegistrar,
    path: RefCell<Option<PathBuf>>,
    undo: UndoManager,
    saved: RefCell<Vec<u8>>,
    forced: std::cell::Cell<bool>,
}

impl BytesDocument {
    /// A document of `bytes`, without a file (taken as saved).
    pub fn new(bytes: Vec<u8>) -> Self {
        BytesDocument(Rc::new(BytesInner {
            saved: RefCell::new(bytes.clone()),
            bytes: RefCell::new(bytes),
            registrar: veka_ui::ObservationRegistrar::new(),
            path: RefCell::new(None),
            undo: UndoManager::new(),
            forced: std::cell::Cell::new(false),
        }))
    }

    /// Its bytes; the view being evaluated reads them again when they change.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.registrar.access(None);
        self.0.bytes.borrow().clone()
    }

    pub fn set_bytes(&self, bytes: Vec<u8>) {
        if *self.0.bytes.borrow() == bytes {
            return;
        }
        *self.0.bytes.borrow_mut() = bytes;
        self.0.registrar.changed(None);
    }

    /// The document as a pointer, for the C API (valid while the document is open).
    #[doc(hidden)]
    pub fn as_raw(&self) -> *const std::ffi::c_void {
        Rc::as_ptr(&self.0).cast()
    }

    /// The document of a pointer of [`as_raw`](Self::as_raw).
    ///
    /// # Safety
    /// `p` comes from `as_raw` of a document still open.
    #[doc(hidden)]
    pub unsafe fn from_raw(p: *const std::ffi::c_void) -> Self {
        let p = p.cast::<BytesInner>();
        // SAFETY: contract: a live `Rc`; one more count for the new handle.
        unsafe {
            Rc::increment_strong_count(p);
            BytesDocument(Rc::from_raw(p))
        }
    }

    /// Its bytes as text (invalid UTF-8 replaced).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes()).into_owned()
    }

    pub fn set_text(&self, text: &str) {
        self.set_bytes(text.as_bytes().to_vec());
    }
}

impl AnyDoc for BytesDocument {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn is_edited(&self) -> bool {
        self.0.registrar.access(None);
        self.0.forced.get() || *self.0.bytes.borrow() != *self.0.saved.borrow()
    }
    fn display_name(&self) -> String {
        self.path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Untitled".into())
    }
    fn path(&self) -> Option<PathBuf> {
        self.0.registrar.access(None);
        self.0.path.borrow().clone()
    }
    fn save_as(&self, path: &Path) -> Result<(), String> {
        let bytes = self.0.bytes.borrow().clone();
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".veka-saving");
        std::fs::write(&tmp, &bytes)
            .and_then(|()| std::fs::rename(&tmp, path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        *self.0.path.borrow_mut() = Some(path.to_path_buf());
        *self.0.saved.borrow_mut() = bytes;
        self.0.forced.set(false);
        self.0.registrar.changed(None);
        Ok(())
    }
    fn revert(&self) -> Result<(), String> {
        let path = self.path().ok_or("the document has no file yet")?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        *self.0.saved.borrow_mut() = bytes.clone();
        self.0.forced.set(false);
        self.0.undo.remove_all();
        *self.0.bytes.borrow_mut() = bytes;
        self.0.registrar.changed(None);
        Ok(())
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.0.bytes.borrow().clone())
    }
    fn undo_manager(&self) -> UndoManager {
        self.0.undo.clone()
    }
    fn mark_edited(&self) {
        self.0.forced.set(true);
        self.0.registrar.changed(None);
    }
    fn set_path(&self, path: Option<PathBuf>) {
        *self.0.path.borrow_mut() = path;
        self.0.registrar.changed(None);
    }
}

/// A group of documents known by their bytes (`App::document_group_bytes`).
pub(crate) struct BytesKind {
    pub types: Vec<ContentType>,
    pub new: Rc<dyn Fn() -> Vec<u8>>,
    pub editor: Rc<dyn Fn(BytesDocument) -> Element>,
    pub desc: WindowDesc,
}

impl DocKind for BytesKind {
    fn readable(&self) -> Vec<ContentType> {
        self.types.clone()
    }
    fn writable(&self) -> Vec<ContentType> {
        self.types.clone()
    }
    fn desc(&self) -> WindowDesc {
        self.desc.clone()
    }
    fn new_document(&self) -> Rc<dyn AnyDoc> {
        Rc::new(BytesDocument::new((self.new)()))
    }
    fn read_bytes(&self, bytes: &[u8]) -> Result<Rc<dyn AnyDoc>, String> {
        Ok(Rc::new(BytesDocument::new(bytes.to_vec())))
    }
    fn view(&self, doc: &Rc<dyn AnyDoc>) -> Element {
        let doc = doc
            .as_any()
            .downcast_ref::<BytesDocument>()
            .expect("a document of this group")
            .clone();
        let editor = self.editor.clone();
        component(move || editor(doc.clone()))
    }
}

/// Wraps an editor function for `Typed`.
pub(crate) fn editor<D: 'static, V: View>(
    f: impl Fn(Document<D>) -> V + 'static,
) -> Rc<dyn Fn(Document<D>) -> Element> {
    Rc::new(move |d| f(d).into_element())
}

/// What the File menu asks of the app.
pub(crate) enum DocRequest {
    /// A new document of the first kind.
    New,
    /// The Open dialog.
    Open,
    /// Open this file.
    OpenPath(PathBuf),
}

thread_local! {
    static REQUESTS: RefCell<Vec<DocRequest>> = const { RefCell::new(Vec::new()) };
    /// The extensions of the Open dialog (every kind's), set by the app.
    static OPEN_TYPES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn request(r: DocRequest) {
    REQUESTS.with(|q| q.borrow_mut().push(r));
}

pub(crate) fn take_requests() -> Vec<DocRequest> {
    REQUESTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

pub(crate) fn set_open_types(exts: Vec<String>) {
    OPEN_TYPES.with(|t| *t.borrow_mut() = exts);
}

/// The recent files, newest first (read by the view: the menu follows).
pub(crate) fn recent_files() -> Vec<PathBuf> {
    UserDefaults::standard()
        .get::<Vec<String>>(RECENT_KEY)
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

/// Puts `path` first in the recent files.
pub(crate) fn add_recent(path: &Path) {
    let p = path.to_string_lossy().into_owned();
    let mut list: Vec<String> = UserDefaults::standard().get(RECENT_KEY).unwrap_or_default();
    list.retain(|x| *x != p);
    list.insert(0, p);
    list.truncate(RECENT_MAX);
    UserDefaults::standard().set(RECENT_KEY, &list);
}

fn clear_recent() {
    UserDefaults::standard().remove(RECENT_KEY);
}

/// The title of a document's window: its name, with `*` before it on Windows while it is edited (macOS
/// shows a dot in the close button instead).
pub(crate) fn window_title(name: &str, edited: bool) -> String {
    if edited && !cfg!(target_os = "macos") {
        format!("*{name}")
    } else {
        name.to_owned()
    }
}

/// The copies of edited documents (`Autosave/` in the folder of the app's data).
pub(crate) fn backup_dir() -> PathBuf {
    let base = veka_ui::app_data_dir().unwrap_or_else(|| {
        let name = veka_ui::app_id().unwrap_or_else(|| "veka-app".into());
        std::env::temp_dir().join(name)
    });
    base.join("Autosave")
}

/// Writes the copy `id` of `doc`.
pub(crate) fn write_backup(id: &str, kind: usize, doc: &dyn AnyDoc) -> Result<(), String> {
    let dir = backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let bytes = doc.bytes()?;
    std::fs::write(dir.join(format!("{id}.bak")), bytes).map_err(|e| e.to_string())?;
    let meta = serde_json::json!({
        "kind": kind,
        "path": doc.path().map(|p| p.to_string_lossy().into_owned()),
    });
    std::fs::write(dir.join(format!("{id}.json")), meta.to_string()).map_err(|e| e.to_string())
}

/// Forgets the copy `id` (saved, or closed).
pub(crate) fn remove_backup(id: &str) {
    let dir = backup_dir();
    let _ = std::fs::remove_file(dir.join(format!("{id}.bak")));
    let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
}

/// A copy left by a crash: its kind, its file, its bytes. The files are removed once read.
pub(crate) struct Backup {
    pub kind: usize,
    pub path: Option<PathBuf>,
    pub bytes: Vec<u8>,
}

pub(crate) fn take_backups() -> Vec<Backup> {
    let dir = backup_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let meta = e.path();
        if meta.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let bak = meta.with_extension("bak");
        let parsed = std::fs::read_to_string(&meta)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        if let (Some(m), Ok(bytes)) = (parsed, std::fs::read(&bak)) {
            out.push(Backup {
                kind: m["kind"].as_u64().unwrap_or(0) as usize,
                path: m["path"].as_str().map(PathBuf::from),
                bytes,
            });
        }
        let _ = std::fs::remove_file(&meta);
        let _ = std::fs::remove_file(&bak);
    }
    out
}

/// A new id for a document's copy.
pub(crate) fn new_backup_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!(
        "{}-{t}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// Saves `doc` to its file, or asks where (`as_new`: always asks). `false` if it was not saved.
fn save(doc: &Rc<dyn AnyDoc>, writable: &[ContentType], backup: &str, as_new: bool) -> bool {
    let path = match doc.path().filter(|_| !as_new) {
        Some(p) => p,
        None => {
            let ext = writable.first().and_then(|t| t.extensions.first()).cloned();
            let name = match (&ext, doc.path()) {
                (_, Some(p)) => p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                (Some(e), None) => format!("{}.{e}", doc.display_name()),
                (None, None) => doc.display_name(),
            };
            let exts: Vec<String> = writable.iter().flat_map(|t| t.extensions.clone()).collect();
            match crate::save_file_dialog(&name, &exts, "Save") {
                Some(p) => PathBuf::from(p),
                None => return false,
            }
        }
    };
    match doc.save_as(&path) {
        Ok(()) => {
            add_recent(&path);
            veka_ui::break_typing_coalescing();
            remove_backup(backup);
            true
        }
        Err(e) => {
            eprintln!("Veka: the document was not saved: {e}");
            false
        }
    }
}

/// Close (the menu, the close button): asks first when the document is edited.
fn attempt_close(doc: &Rc<dyn AnyDoc>, asking: &Shared<bool>, backup: &str) {
    if doc.is_edited() {
        asking.set(true);
    } else {
        remove_backup(backup);
        veka_ui::window::dismiss_window();
    }
}

fn shortcut(e: Element, c: char, m: Modifiers) -> Element {
    e.keyboard_shortcut(Key::Character(c), m)
}

/// The File menu of a document's window.
fn file_commands(
    doc: &Rc<dyn AnyDoc>,
    writable: &Rc<Vec<ContentType>>,
    asking: &Shared<bool>,
    backup: &Rc<str>,
) -> Vec<Element> {
    let mut recent: Vec<Element> = recent_files()
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Button(name, move || request(DocRequest::OpenPath(p.clone())))
        })
        .collect();
    if !recent.is_empty() {
        recent.push(Divider());
    }
    recent.push(Button("Clear Menu", clear_recent));
    let edited = doc.is_edited();
    let has_file = doc.path().is_some();
    let (d1, d2, d3, d4) = (doc.clone(), doc.clone(), doc.clone(), doc.clone());
    let (w1, w2) = (writable.clone(), writable.clone());
    let (b1, b2, b3, b4) = (backup.clone(), backup.clone(), backup.clone(), backup.clone());
    let a = asking.clone();
    vec![
        CommandGroup(
            CommandGroupPosition::Replacing,
            CommandGroupPlacement::NewItem,
            vec![
                shortcut(
                    Button("New", || request(DocRequest::New)),
                    'n',
                    Modifiers::COMMAND,
                ),
                shortcut(
                    Button("Open…", || request(DocRequest::Open)),
                    'o',
                    Modifiers::COMMAND,
                ),
                Menu("Open Recent", recent),
            ],
        ),
        CommandGroup(
            CommandGroupPosition::Replacing,
            CommandGroupPlacement::SaveItem,
            vec![
                shortcut(
                    Button("Close", move || attempt_close(&d1, &a, &b1)),
                    'w',
                    Modifiers::COMMAND,
                ),
                shortcut(
                    Button("Save", move || {
                        save(&d2, &w1, &b2, false);
                    }),
                    's',
                    Modifiers::COMMAND,
                ),
                shortcut(
                    Button("Save As…", move || {
                        save(&d3, &w2, &b3, true);
                    }),
                    's',
                    Modifiers::COMMAND | Modifiers::SHIFT,
                ),
                Button("Revert to Saved", move || match d4.revert() {
                    Ok(()) => remove_backup(&b4),
                    Err(e) => eprintln!("Veka: the document was not read again: {e}"),
                })
                .disabled(!(edited && has_file)),
            ],
        ),
    ]
}

/// The root of a document's window: the editor, its history, the File menu and the alert of Close.
pub(crate) fn document_root(kind: &Rc<dyn DocKind>, doc: Rc<dyn AnyDoc>, backup: Rc<str>) -> Element {
    let editor = kind.view(&doc);
    let writable = Rc::new(kind.writable());
    let asking = Shared::new(false);
    component(move || {
        let name = doc.display_name();
        let (d1, d2, a1, a2, a3) = (
            doc.clone(),
            doc.clone(),
            asking.clone(),
            asking.clone(),
            asking.clone(),
        );
        let (w, b1, b2, b3) = (writable.clone(), backup.clone(), backup.clone(), backup.clone());
        editor
            .clone()
            .undo_manager(doc.undo_manager())
            .commands(file_commands(&doc, &writable, &asking, &backup))
            .on_close_request(move || attempt_close(&d1, &a1, &b1))
            .alert(
                format!("Do you want to save the changes made to the document “{name}”?"),
                Bind::new(move || a2.get(), move |v| a3.set(v)),
                vec![
                    AlertAction::primary("Save", move || {
                        if save(&d2, &w, &b2, false) {
                            veka_ui::window::dismiss_window();
                        }
                    }),
                    AlertAction::destructive("Don't Save", move || {
                        remove_backup(&b3);
                        veka_ui::window::dismiss_window();
                    }),
                    AlertAction::cancel("Cancel"),
                ],
                Some("Your changes will be lost if you don't save them."),
            )
    })
}

/// The Open dialog, for every kind's files.
pub(crate) fn open_dialog() -> Option<PathBuf> {
    let exts = OPEN_TYPES.with(|t| t.borrow().clone());
    crate::open_file_dialog(&exts, "Open").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use veka_ui::prelude::*;
    use veka_ui::{InputEvent, PointerButton};

    #[derive(Clone, Default)]
    struct Note {
        text: String,
    }

    impl FileDocument for Note {
        fn readable_types() -> Vec<ContentType> {
            vec![ContentType::new("Note", &["note"])]
        }
        fn read(bytes: &[u8]) -> Result<Self, String> {
            Ok(Note {
                text: String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())?,
            })
        }
        fn write(&self) -> Result<Vec<u8>, String> {
            Ok(self.text.clone().into_bytes())
        }
    }

    fn kind() -> Rc<dyn DocKind> {
        Rc::new(Typed {
            new: Rc::new(Note::default),
            editor: editor(|doc: Document<Note>| {
                let d = doc.clone();
                VStack![
                    Text(doc.with(|n| n.text.clone())),
                    Button("Type", move || d.update_undoable("Typing", |n| n.text.push('a'))),
                ]
            }),
            desc: WindowDesc::new("Untitled"),
        })
    }

    fn click_text(s: &mut Surface, t: &str) {
        let texts = s.texts();
        let i = texts
            .iter()
            .position(|x| x == t)
            .unwrap_or_else(|| panic!("{t} in {texts:?}"));
        let p = s.rects_of("Text")[i].center();
        let button = PointerButton::Primary;
        s.handle(InputEvent::PointerDown { position: p, button });
        s.handle(InputEvent::PointerUp { position: p, button });
        s.frame();
    }

    #[test]
    fn an_edited_document_asks_before_closing() {
        let k = kind();
        let doc = k.new_document();
        let mut s = Surface::new(document_root(&k, doc.clone(), Rc::from("test-close")));
        s.resize(Size::new(600.0, 400.0), 1.0);
        s.frame();
        assert!(!doc.is_edited());
        assert_eq!(window_title(&doc.display_name(), doc.is_edited()), "Untitled");
        click_text(&mut s, "Type");
        assert!(doc.is_edited());
        assert!(s.texts().contains(&"a".to_owned()), "{:?}", s.texts());
        // The close button: the window stays, the alert shows.
        assert!(s.request_close());
        s.frame();
        assert!(s.texts().iter().any(|t| t == "Don't Save"), "{:?}", s.texts());
        // Undo back to the saved state: not edited any more.
        doc.undo_manager().undo();
        assert!(!doc.is_edited());
    }

    #[test]
    fn saving_and_reverting() {
        let dir = std::env::temp_dir().join(format!("veka-docs-{}", std::process::id()));
        let path = dir.join("hello.note");
        let k = kind();
        let doc = k.read_bytes(b"hi").unwrap();
        doc.set_path(Some(path.clone()));
        assert!(save(&doc, &k.writable(), "none", false));
        assert_eq!(std::fs::read(&path).unwrap(), b"hi");
        assert!(!doc.is_edited());
        let typed = doc.as_any().downcast_ref::<Document<Note>>().unwrap().clone();
        typed.update(|n| n.text = "changed".into());
        assert!(doc.is_edited());
        assert_eq!(
            window_title("hello.note", true).contains('*'),
            !cfg!(target_os = "macos")
        );
        doc.revert().unwrap();
        assert_eq!(typed.get().text, "hi");
        assert!(!doc.is_edited());
        assert_eq!(recent_files().first(), Some(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_is_brought_back() {
        veka_ui::set_standard_defaults(UserDefaults::in_memory());
        let k = kind();
        let doc = k.read_bytes(b"draft").unwrap();
        doc.set_path(Some(PathBuf::from("/tmp/some.note")));
        let id = new_backup_id();
        write_backup(&id, 0, &*doc).unwrap();
        let backups = take_backups();
        let b = backups.iter().find(|b| b.bytes == b"draft").expect("the copy");
        assert_eq!(b.path.as_deref(), Some(std::path::Path::new("/tmp/some.note")));
        // Taken once.
        assert!(!take_backups().iter().any(|b| b.bytes == b"draft"));
    }
}
