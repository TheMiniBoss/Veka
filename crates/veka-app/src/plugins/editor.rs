//! Interface 1.5: what the panels of a plugin reach in Veka Editor. The document is the one the editor
//! publishes (`.editorDocument(text: $code, …)`, `veka_ui::document`): its text and selection are read
//! and written through it, so an edit changes the code and the preview at once, and the editor's
//! `TextEditor` makes it one undo step (one per group of `edit_begin` / `edit_end`).

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

use veka_plugin::abi::{VekaDeclaration, VekaPluginCall, VekaPluginHost};
use veka_ui::document;

use super::{call_ref, text};

/// Veka Editor runs (`set_editor`): plugins register their panels.
static EDITOR: AtomicBool = AtomicBool::new(false);

/// Tells the plugins loaded from now on that they run in Veka Editor (`is_editor`). Called by the editor
/// before it loads them.
pub fn set_editor(editor: bool) {
    EDITOR.store(editor, Ordering::Relaxed);
}

/// The plugins run in Veka Editor.
pub fn is_editor() -> bool {
    EDITOR.load(Ordering::Relaxed)
}

thread_local! {
    /// The texts given to the plugin, valid until the next call of a document function.
    static TEXTS: RefCell<Vec<CString>> = const { RefCell::new(Vec::new()) };
}

/// Forgets the texts given before (a new call of a document function begins).
fn fresh() {
    TEXTS.with(|t| t.borrow_mut().clear());
}

/// A C copy of `s`, kept until the next call of a document function.
fn give(s: &str, len: *mut usize) -> *const c_char {
    let s = s.split('\0').next().unwrap_or("");
    let c = CString::new(s).unwrap_or_default();
    let p = c.as_ptr();
    if !len.is_null() {
        // SAFETY: the plugin gives a place for the length.
        unsafe { *len = s.len() };
    }
    TEXTS.with(|t| t.borrow_mut().push(c));
    p
}

fn none(len: *mut usize) -> *const c_char {
    if !len.is_null() {
        // SAFETY: the plugin gives a place for the length.
        unsafe { *len = 0 };
    }
    std::ptr::null()
}

/// The text of the open document.
fn source() -> Option<String> {
    document::editor_document().map(|d| (d.text.get)())
}

/// Writes the new text of the document (an edit).
fn write(new: Option<String>) -> bool {
    match (new, document::editor_document()) {
        (Some(t), Some(d)) => {
            if (d.text.get)() != t {
                (d.text.set)(t);
            }
            true
        }
        _ => false,
    }
}

pub(super) unsafe extern "C" fn api_is_editor(_host: *mut VekaPluginHost) -> bool {
    is_editor()
}

pub(super) unsafe extern "C" fn api_document_text(
    _host: *mut VekaPluginHost,
    len: *mut usize,
) -> *const c_char {
    fresh();
    match source() {
        Some(s) => give(&s, len),
        None => none(len),
    }
}

pub(super) unsafe extern "C" fn api_document_path(
    _host: *mut VekaPluginHost,
    len: *mut usize,
) -> *const c_char {
    fresh();
    match document::editor_document() {
        Some(d) => give(&d.path, len),
        None => none(len),
    }
}

pub(super) unsafe extern "C" fn api_document_count(_host: *mut VekaPluginHost) -> usize {
    fresh();
    source().map_or(0, |s| veka_lang::declarations(&s).len())
}

pub(super) unsafe extern "C" fn api_document_declaration(
    _host: *mut VekaPluginHost,
    index: usize,
    out: *mut VekaDeclaration,
) -> bool {
    fresh();
    let Some(d) = source().and_then(|s| veka_lang::declarations(&s).into_iter().nth(index)) else {
        return false;
    };
    if out.is_null() {
        return true;
    }
    let decl = VekaDeclaration {
        id: give(&d.id, std::ptr::null_mut()),
        name: give(&d.name, std::ptr::null_mut()),
        start: d.range.start,
        end: d.range.end,
        line: d.line,
        column: d.column,
        parent: d.parent.map_or(-1, |p| p as isize),
    };
    // SAFETY: per veka_plugin.h, `out` is a place for one declaration.
    unsafe { out.write(decl) };
    true
}

pub(super) unsafe extern "C" fn api_document_argument(
    _host: *mut VekaPluginHost,
    id: *const c_char,
    label: *const c_char,
    len: *mut usize,
) -> *const c_char {
    // SAFETY: per veka_plugin.h, null or C strings.
    let (id, label) = unsafe { (text(id), text(label)) };
    fresh();
    let found = match (source(), id, label) {
        (Some(s), Some(id), Some(label)) => veka_lang::argument_text(&s, &id, &label),
        _ => None,
    };
    match found {
        Some(a) => give(&a, len),
        None => none(len),
    }
}

/// The id of the declaration where the cursor of the code is.
fn selected() -> Option<String> {
    let d = document::editor_document()?;
    let at = (d.selection.get)()?.start;
    Some(veka_lang::declaration_at(&(d.text.get)(), at)?.id)
}

pub(super) unsafe extern "C" fn api_selection_get(
    _host: *mut VekaPluginHost,
    len: *mut usize,
) -> *const c_char {
    fresh();
    match selected() {
        Some(id) => give(&id, len),
        None => none(len),
    }
}

pub(super) unsafe extern "C" fn api_selection_set(_host: *mut VekaPluginHost, id: *const c_char) -> bool {
    // SAFETY: per veka_plugin.h.
    let Some(id) = (unsafe { text(id) }) else {
        return false;
    };
    fresh();
    let Some(d) = document::editor_document() else {
        return false;
    };
    let Some(found) = veka_lang::declarations(&(d.text.get)())
        .into_iter()
        .find(|x| x.id == id)
    else {
        return false;
    };
    // The name of the view is selected, as a click in the preview does.
    let start = found.range.start;
    (d.selection.set)(Some(start..start + found.name.len()));
    true
}

pub(super) unsafe extern "C" fn api_edit_begin(_host: *mut VekaPluginHost, _label: *const c_char) {
    document::begin_edit_group();
}

pub(super) unsafe extern "C" fn api_edit_end(_host: *mut VekaPluginHost) {
    document::end_edit_group();
}

pub(super) unsafe extern "C" fn api_edit_set_argument(
    _host: *mut VekaPluginHost,
    id: *const c_char,
    label: *const c_char,
    value: *const c_char,
) -> bool {
    // SAFETY: per veka_plugin.h.
    let (id, label, value) = unsafe { (text(id), text(label), text(value)) };
    fresh();
    let (Some(s), Some(id), Some(label), Some(value)) = (source(), id, label, value) else {
        return false;
    };
    write(veka_lang::set_argument(&s, &id, &label, &value))
}

pub(super) unsafe extern "C" fn api_edit_insert_child(
    _host: *mut VekaPluginHost,
    id: *const c_char,
    index: usize,
    code: *const c_char,
) -> bool {
    // SAFETY: per veka_plugin.h.
    let (id, code) = unsafe { (text(id), text(code)) };
    fresh();
    let (Some(s), Some(id), Some(code)) = (source(), id, code) else {
        return false;
    };
    write(veka_lang::insert_child(&s, &id, index, &code))
}

pub(super) unsafe extern "C" fn api_edit_remove(_host: *mut VekaPluginHost, id: *const c_char) -> bool {
    // SAFETY: per veka_plugin.h.
    let id = unsafe { text(id) };
    fresh();
    let (Some(s), Some(id)) = (source(), id) else {
        return false;
    };
    write(veka_lang::remove_declaration(&s, &id))
}

/// `path` made absolute against the project of `dir` (its root), else against `dir`.
pub(super) fn resolve(dir: Option<&std::path::Path>, path: &str) -> Option<std::path::PathBuf> {
    let p = std::path::Path::new(path);
    if p.is_absolute() {
        return Some(p.to_path_buf());
    }
    let dir = dir?;
    let base = veka_project::Project::find_for(dir)
        .map(|project| project.root().to_path_buf())
        .unwrap_or_else(|| dir.to_path_buf());
    Some(base.join(p))
}

pub(super) unsafe extern "C" fn api_resolve_asset(
    call: *mut VekaPluginCall,
    path: *const c_char,
    len: *mut usize,
) -> *const c_char {
    // SAFETY: per veka_plugin.h.
    let (Some(c), Some(path)) = (unsafe { call_ref(call) }, unsafe { text(path) }) else {
        return none(len);
    };
    match resolve(c.source_dir.as_deref(), &path) {
        Some(p) => c.c_string(&p.to_string_lossy(), len),
        None => none(len),
    }
}

/// A plugin's pointer, kept for a later call on the UI thread.
struct User(*mut c_void);

pub(super) unsafe extern "C" fn api_on_project_close(
    _host: *mut VekaPluginHost,
    f: Option<unsafe extern "C" fn(user: *mut c_void)>,
    user: *mut c_void,
) {
    let Some(f) = f else { return };
    if !is_editor() {
        return;
    }
    let user = User(user);
    document::on_project_close(move || {
        // SAFETY: per veka_plugin.h, `f(user)` is called once, on the UI thread.
        unsafe { f(user.0) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use veka_ui::views::Bind;

    fn c(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    unsafe fn read(p: *const c_char) -> Option<String> {
        // SAFETY: a text given by the functions above, still valid.
        unsafe { text(p) }
    }

    #[test]
    fn panels_read_and_edit_the_document_of_the_editor() {
        let code = Rc::new(RefCell::new(
            "view App {\n    lyoka.Scene {\n        lyoka.Model(position: [0, 0, 0])\n    }\n}\n".to_string(),
        ));
        let sel = Rc::new(RefCell::new(None::<std::ops::Range<usize>>));
        let (c1, c2, s1, s2) = (code.clone(), code.clone(), sel.clone(), sel.clone());
        document::set_editor_document(Some(document::EditorDocument {
            text: Bind::new(move || c1.borrow().clone(), move |t| *c2.borrow_mut() = t),
            selection: Bind::new(move || s1.borrow().clone(), move |r| *s2.borrow_mut() = r),
            path: "/p/App.vk".into(),
            project: "/p".into(),
        }));
        let host = std::ptr::null_mut();
        // SAFETY: the functions of the table, called as a plugin does.
        unsafe {
            assert_eq!(api_document_count(host), 2);
            let mut d = std::mem::zeroed::<VekaDeclaration>();
            assert!(api_document_declaration(host, 1, &mut d));
            assert_eq!(read(d.id).as_deref(), Some("0.0"));
            assert_eq!(read(d.name).as_deref(), Some("lyoka.Model"));
            assert_eq!(d.parent, 0);
            assert!(!api_document_declaration(host, 2, &mut d));
            let arg = api_document_argument(
                host,
                c("0.0").as_ptr(),
                c("position").as_ptr(),
                std::ptr::null_mut(),
            );
            assert_eq!(read(arg).as_deref(), Some("[0, 0, 0]"));

            // Selecting the model puts the cursor on its name; the selection reads it back.
            assert!(api_selection_set(host, c("0.0").as_ptr()));
            let start = code.borrow().find("lyoka.Model").unwrap();
            assert_eq!(*sel.borrow(), Some(start..start + "lyoka.Model".len()));
            assert_eq!(
                read(api_selection_get(host, std::ptr::null_mut())).as_deref(),
                Some("0.0")
            );

            // An edit writes the code.
            api_edit_begin(host, c("Move Model").as_ptr());
            assert!(api_edit_set_argument(
                host,
                c("0.0").as_ptr(),
                c("position").as_ptr(),
                c("[1, 2, 3]").as_ptr()
            ));
            api_edit_end(host);
            assert!(code.borrow().contains("lyoka.Model(position: [1, 2, 3])"));
            assert!(api_edit_insert_child(
                host,
                c("0").as_ptr(),
                9,
                c("lyoka.Light()").as_ptr()
            ));
            assert!(code.borrow().contains("        lyoka.Light()\n"));
            assert!(api_edit_remove(host, c("0.1").as_ptr()));
            assert!(!code.borrow().contains("Light"));
            assert!(!api_edit_set_argument(
                host,
                c("7").as_ptr(),
                c("a").as_ptr(),
                c("1").as_ptr()
            ));
        }
        document::set_editor_document(None);
        // SAFETY: as above.
        unsafe { assert_eq!(api_document_count(host), 0) };
    }

    #[test]
    fn assets_resolve_against_the_project_then_the_folder() {
        let dir = std::env::temp_dir().join(format!("veka-asset-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Screens")).unwrap();
        assert_eq!(resolve(Some(&dir), "a.glb"), Some(dir.join("a.glb")));
        assert_eq!(resolve(None, "a.glb"), None);
        let abs = dir.join("x.glb");
        assert_eq!(resolve(None, &abs.to_string_lossy()), Some(abs));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
