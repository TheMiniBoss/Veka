//! `.file_importer` and `.file_exporter`, as SwiftUI's: a view asks for the Open or Save dialog of the
//! system when a state becomes true. The host (`veka-app`) shows the dialog after the event, then gives
//! back the result; without a host, the requests wait for [`take_file_dialog_requests`].

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use crate::element::Element;
use crate::file_document::{ContentType, FileDocument};
use crate::state::State;
use crate::views::Bind;

type OnOpen = Rc<dyn Fn(Result<Vec<PathBuf>, String>)>;
type OnSave = Rc<dyn Fn(Result<PathBuf, String>)>;
type Contents = Rc<dyn Fn() -> Result<Vec<u8>, String>>;

/// The Open dialog a view asks for.
#[derive(Clone)]
pub struct ImportRequest {
    /// The kinds of files it accepts (none: any file).
    pub allowed: Vec<ContentType>,
    pub multiple: bool,
    on_completion: OnOpen,
    presented: Bind<bool>,
}

/// The Save dialog a view asks for, with the bytes to write.
#[derive(Clone)]
pub struct ExportRequest {
    pub content_type: ContentType,
    pub default_name: String,
    contents: Contents,
    on_completion: OnSave,
    presented: Bind<bool>,
}

/// A dialog a view asks for.
#[derive(Clone)]
pub enum FileDialogRequest {
    Import(ImportRequest),
    Export(ExportRequest),
}

impl std::fmt::Debug for FileDialogRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileDialogRequest::Import(r) => write!(f, "Import({:?}, multiple: {})", r.allowed, r.multiple),
            FileDialogRequest::Export(r) => write!(f, "Export({:?}, {:?})", r.content_type, r.default_name),
        }
    }
}

thread_local! {
    static REQUESTS: RefCell<Vec<FileDialogRequest>> = const { RefCell::new(Vec::new()) };
}

/// The dialogs asked since the last call, for the host.
pub fn take_file_dialog_requests() -> Vec<FileDialogRequest> {
    REQUESTS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// Whether a view waits for a dialog.
pub fn has_file_dialog_requests() -> bool {
    REQUESTS.with(|r| !r.borrow().is_empty())
}

impl ImportRequest {
    /// The extensions of the allowed kinds, without dot (none: any file).
    pub fn extensions(&self) -> Vec<String> {
        self.allowed
            .iter()
            .flat_map(|t| t.extensions.iter().cloned())
            .collect()
    }

    /// The user chose `paths` (empty: cancelled, nothing is called). The state goes back to false.
    pub fn complete(self, paths: Vec<PathBuf>) {
        (self.presented.set)(false);
        if !paths.is_empty() {
            (self.on_completion)(Ok(paths));
        }
    }
}

impl ExportRequest {
    /// The user chose `path` (`None`: cancelled, nothing is called): the bytes are written there. The
    /// state goes back to false.
    pub fn complete(self, path: Option<PathBuf>) {
        (self.presented.set)(false);
        let Some(path) = path else { return };
        let result = (self.contents)().and_then(|bytes| {
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(path)
        });
        (self.on_completion)(result);
    }
}

/// Asks for `request` once while `presented` is true.
fn present(
    content: Element,
    presented: Bind<bool>,
    request: impl Fn() -> FileDialogRequest + 'static,
) -> Element {
    let key = content.key.clone();
    let mut e = crate::component(move || {
        // Asked once per presentation, not at each render.
        let asked = State::new(false);
        let shown = (presented.get)();
        if shown && !asked.get() {
            REQUESTS.with(|r| r.borrow_mut().push(request()));
        }
        if asked.get() != shown {
            asked.set(shown);
        }
        content.clone()
    });
    e.key = key;
    e
}

impl Element {
    /// Shows the Open dialog of the system when `is_presented` becomes true, as SwiftUI's
    /// `.fileImporter`: for files of the `allowed` kinds (none: any file), one or more (`multiple`).
    /// `on_completion` gets the chosen paths; it is not called when the user cancels. `is_presented` goes
    /// back to false.
    pub fn file_importer(
        self,
        is_presented: impl Into<Bind<bool>>,
        allowed: Vec<ContentType>,
        multiple: bool,
        on_completion: impl Fn(Result<Vec<PathBuf>, String>) + 'static,
    ) -> Element {
        let presented: Bind<bool> = is_presented.into();
        let p = presented.clone();
        let on_completion: OnOpen = Rc::new(on_completion);
        present(self, presented, move || {
            FileDialogRequest::Import(ImportRequest {
                allowed: allowed.clone(),
                multiple,
                on_completion: on_completion.clone(),
                presented: p.clone(),
            })
        })
    }

    /// Shows the Save dialog of the system when `is_presented` becomes true, as SwiftUI's
    /// `.fileExporter`, then writes `document` there as `content_type`, proposing `default_name`.
    /// `on_completion` gets the path written, or the error; it is not called when the user cancels.
    pub fn file_exporter<D: FileDocument + Clone>(
        self,
        is_presented: impl Into<Bind<bool>>,
        document: D,
        content_type: ContentType,
        default_name: impl Into<String>,
        on_completion: impl Fn(Result<PathBuf, String>) + 'static,
    ) -> Element {
        self.file_exporter_bytes(
            is_presented,
            move || document.write(),
            content_type,
            default_name,
            on_completion,
        )
    }

    /// [`Element::file_exporter`] with the bytes given by `contents` when the user has chosen.
    pub fn file_exporter_bytes(
        self,
        is_presented: impl Into<Bind<bool>>,
        contents: impl Fn() -> Result<Vec<u8>, String> + 'static,
        content_type: ContentType,
        default_name: impl Into<String>,
        on_completion: impl Fn(Result<PathBuf, String>) + 'static,
    ) -> Element {
        let presented: Bind<bool> = is_presented.into();
        let p = presented.clone();
        let default_name = default_name.into();
        let contents: Contents = Rc::new(contents);
        let on_completion: OnSave = Rc::new(on_completion);
        present(self, presented, move || {
            FileDialogRequest::Export(ExportRequest {
                content_type: content_type.clone(),
                default_name: default_name.clone(),
                contents: contents.clone(),
                on_completion: on_completion.clone(),
                presented: p.clone(),
            })
        })
    }
}
