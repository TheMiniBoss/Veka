//! Documents saved in files, as SwiftUI's `FileDocument`: what a `DocumentGroup` app opens, edits and
//! saves, one window per document.
//!
//! A type says which files it reads ([`FileDocument::readable_types`]), how it is made from their bytes
//! ([`FileDocument::read`]) and how it becomes bytes again ([`FileDocument::write`]). A [`Document`] holds
//! one, with its file, its own history of Undo and Redo, and whether it was changed since it was saved.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # use veka_ui::{ContentType, FileDocument};
//! #[derive(Clone, Default)]
//! struct TextFile {
//!     text: String,
//! }
//!
//! impl FileDocument for TextFile {
//!     fn readable_types() -> Vec<ContentType> {
//!         vec![ContentType::plain_text()]
//!     }
//!     fn read(bytes: &[u8]) -> Result<Self, String> {
//!         Ok(TextFile { text: String::from_utf8_lossy(bytes).into_owned() })
//!     }
//!     fn write(&self) -> Result<Vec<u8>, String> {
//!         Ok(self.text.clone().into_bytes())
//!     }
//! }
//!
//! fn editor(doc: Document<TextFile>) -> impl View {
//!     TextEditor(doc.bind(|d| d.text.clone(), |d, t| d.text = t))
//! }
//! ```

use std::cell::{Cell, RefCell};
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::shared::ObservationRegistrar;
use crate::undo::{Restorable, UndoManager, register_restore};
use crate::views::Bind;

/// A kind of file a document reads or writes: its name, shown in the Open and Save dialogs, and its
/// extensions (without the dot), the first being the one a new file gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentType {
    pub name: String,
    pub extensions: Vec<String>,
}

impl ContentType {
    pub fn new(name: impl Into<String>, extensions: &[&str]) -> Self {
        ContentType {
            name: name.into(),
            extensions: extensions
                .iter()
                .map(|e| e.trim_start_matches('.').to_lowercase())
                .collect(),
        }
    }

    /// Plain text: `.txt`.
    pub fn plain_text() -> Self {
        Self::new("Plain Text", &["txt", "text"])
    }

    /// JSON: `.json`.
    pub fn json() -> Self {
        Self::new("JSON", &["json"])
    }

    /// Markdown: `.md`.
    pub fn markdown() -> Self {
        Self::new("Markdown", &["md", "markdown"])
    }

    /// The file `path` is of this type (by its extension).
    pub fn matches(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| self.extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
    }
}

/// A document saved in files, as SwiftUI's `FileDocument`.
pub trait FileDocument: Sized + 'static {
    /// The kinds of files it opens.
    fn readable_types() -> Vec<ContentType>;
    /// The kinds of files it saves (by default, those it opens); the first is the one a new file gets.
    fn writable_types() -> Vec<ContentType> {
        Self::readable_types()
    }
    /// The document of a file's bytes; an error is shown to the user (« The file is damaged »).
    fn read(bytes: &[u8]) -> Result<Self, String>;
    /// The bytes to save.
    fn write(&self) -> Result<Vec<u8>, String>;
}

struct Inner<D> {
    value: RefCell<D>,
    registrar: ObservationRegistrar,
    path: RefCell<Option<PathBuf>>,
    undo: UndoManager,
    /// The history's mark at the last save (or opening).
    saved: Cell<u64>,
    /// A change not registered in the history (`update`, `bind`), made when the history's mark was this.
    pending: Cell<Option<u64>>,
}

/// A document of a `DocumentGroup`: its value, its file, its history of Undo and Redo, and whether it
/// was changed since it was saved. Cloning it gives another handle to the same document.
///
/// The views that read it (`with`, `get`, `is_edited`, `path`…) are evaluated again when it changes.
pub struct Document<D>(Rc<Inner<D>>);

impl<D> Clone for Document<D> {
    fn clone(&self) -> Self {
        Document(self.0.clone())
    }
}

impl<D> PartialEq for Document<D> {
    /// The same document.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<D> fmt::Debug for Document<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Document({:?})", self.0.path.borrow())
    }
}

impl<D: FileDocument> Document<D> {
    /// A new document, without a file (« Untitled »).
    pub fn new(value: D) -> Self {
        Document(Rc::new(Inner {
            value: RefCell::new(value),
            registrar: ObservationRegistrar::new(),
            path: RefCell::new(None),
            undo: UndoManager::new(),
            saved: Cell::new(0),
            pending: Cell::new(None),
        }))
    }

    /// The document of the file `path`.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, String> {
        let path = path.into();
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc = Self::new(D::read(&bytes)?);
        *doc.0.path.borrow_mut() = Some(path);
        Ok(doc)
    }

    /// Reads the value without copying it.
    pub fn with<R>(&self, f: impl FnOnce(&D) -> R) -> R {
        self.0.registrar.access(None);
        f(&self.0.value.borrow())
    }

    /// Changes the value. It is edited until it is saved (a change that Undo can take back is better
    /// made with [`update_undoable`](Self::update_undoable)).
    pub fn update<R>(&self, f: impl FnOnce(&mut D) -> R) -> R {
        let r = f(&mut self.0.value.borrow_mut());
        // Undo and Redo put back a value whose step tells the history's mark.
        if !self.0.undo.is_undoing() && !self.0.undo.is_redoing() {
            self.0.pending.set(Some(self.0.undo.change_mark()));
        }
        self.0.registrar.changed(None);
        r
    }

    pub fn set(&self, value: D) {
        self.update(|v| *v = value);
    }

    /// The file, `None` until the document is saved.
    pub fn path(&self) -> Option<PathBuf> {
        self.0.registrar.access(None);
        self.0.path.borrow().clone()
    }

    /// The name shown in the title bar: the file's name, or « Untitled ».
    pub fn display_name(&self) -> String {
        self.path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Untitled".into())
    }

    /// Changed since it was opened or saved: Undo back to the saved state makes it unedited again.
    pub fn is_edited(&self) -> bool {
        self.0.registrar.access(None);
        let mark = self.0.undo.change_mark();
        self.0.pending.get() == Some(mark) || mark != self.0.saved.get()
    }

    /// Its own history of Undo and Redo (the window's, in a `DocumentGroup`).
    pub fn undo_manager(&self) -> UndoManager {
        self.0.undo.clone()
    }

    /// The bytes it would save.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        self.0.value.borrow().write()
    }

    /// Saves it to its file (an error without one: use [`save_as`](Self::save_as)).
    pub fn save(&self) -> Result<(), String> {
        let path = self
            .0
            .path
            .borrow()
            .clone()
            .ok_or("the document has no file yet")?;
        self.save_as(path)
    }

    /// Saves it to `path`, which becomes its file. Written to a temporary file first, then renamed over
    /// the old one.
    pub fn save_as(&self, path: impl Into<PathBuf>) -> Result<(), String> {
        let path = path.into();
        let bytes = self.bytes()?;
        write_atomically(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        *self.0.path.borrow_mut() = Some(path);
        self.mark_saved();
        Ok(())
    }

    /// Reads its file again, forgetting the changes and the history (« Revert to Saved »).
    pub fn revert(&self) -> Result<(), String> {
        let path = self
            .0
            .path
            .borrow()
            .clone()
            .ok_or("the document has no file yet")?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value = D::read(&bytes)?;
        *self.0.value.borrow_mut() = value;
        self.0.undo.remove_all();
        self.mark_saved();
        Ok(())
    }

    /// Takes the document as saved, as it is now.
    pub fn mark_saved(&self) {
        self.0.saved.set(self.0.undo.change_mark());
        self.0.pending.set(None);
        self.0.registrar.changed(None);
    }

    /// Takes the document as edited (a copy brought back after a crash).
    pub fn mark_edited(&self) {
        self.0.pending.set(Some(self.0.undo.change_mark()));
        self.0.registrar.changed(None);
    }

    /// Gives it the file `path` without saving (a copy brought back after a crash keeps its file).
    pub fn set_path(&self, path: Option<PathBuf>) {
        *self.0.path.borrow_mut() = path;
        self.0.registrar.changed(None);
    }

    /// A binding to a part of it, for a control: `TextEditor(doc.bind(|d| d.text.clone(), |d, t| d.text
    /// = t))`. Its changes edit the document; a text field makes its typing one step of Undo.
    pub fn bind<T: PartialEq + 'static>(
        &self,
        get: impl Fn(&D) -> T + 'static,
        set: impl Fn(&mut D, T) + 'static,
    ) -> Bind<T> {
        let (a, b) = (self.clone(), self.clone());
        let get = Rc::new(get);
        let get2 = get.clone();
        Bind::new(
            move || a.with(|d| get(d)),
            move |v| {
                if b.0.value.try_borrow().is_ok_and(|d| get2(&d) != v) {
                    b.update(|d| set(d, v));
                }
            },
        )
    }
}

impl<D: FileDocument + Clone> Document<D> {
    pub fn get(&self) -> D {
        self.with(D::clone)
    }

    /// Changes the value as one step of its history, named `name` (« Undo Rename » in the Edit menu).
    pub fn update_undoable(&self, name: &str, f: impl FnOnce(&mut D)) {
        let before = self.0.value.borrow().clone();
        f(&mut self.0.value.borrow_mut());
        self.0.registrar.changed(None);
        register_restore(&self.0.undo, name.into(), self.clone(), before);
    }
}

impl<D: FileDocument + Clone> Restorable for Document<D> {
    type Value = D;
    fn current(&self) -> Option<D> {
        Some(self.0.value.borrow().clone())
    }
    fn put(&self, v: D) {
        *self.0.value.borrow_mut() = v;
        self.0.registrar.changed(None);
    }
}

/// Writes `bytes` to a temporary file next to `path`, then renames it over `path`.
fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".veka-saving");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}
