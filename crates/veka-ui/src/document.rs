//! The document an editor shows (Veka Editor's open `.vk` file), for the panels of plugins: its text and
//! its selection (both ways), its file and its project, the edits grouped into one undo step, and what to
//! do when the project closes.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use crate::views::Bind;

/// The open document of an editor (`.editor_document`).
#[derive(Clone)]
pub struct EditorDocument {
    /// The text of the file, read and written.
    pub text: Bind<String>,
    /// The selection of the text, in bytes (`None`: unknown).
    pub selection: Bind<Option<Range<usize>>>,
    /// The file (empty: no file is open).
    pub path: String,
    /// The root of its project (empty: none).
    pub project: String,
}

thread_local! {
    static DOCUMENT: RefCell<Option<EditorDocument>> = const { RefCell::new(None) };
    /// The last project seen, to tell when it closes.
    static PROJECT: RefCell<String> = const { RefCell::new(String::new()) };
    static CLOSE_HOOKS: RefCell<Vec<Rc<dyn Fn()>>> = const { RefCell::new(Vec::new()) };
    /// The edit group open (`begin_edit_group`), and the number of the next one.
    static GROUP: Cell<(Option<u64>, u64, u32)> = const { Cell::new((None, 1, 0)) };
}

/// Makes `doc` the open document (`None`: no editor). When its project is not the last one, the project
/// closed: the hooks of `on_project_close` run, once each, and are forgotten.
pub fn set_editor_document(doc: Option<EditorDocument>) {
    let project = doc.as_ref().map(|d| d.project.clone()).unwrap_or_default();
    DOCUMENT.with(|d| *d.borrow_mut() = doc.filter(|d| !d.path.is_empty()));
    let closed = PROJECT.with(|p| {
        let mut p = p.borrow_mut();
        let closed = !p.is_empty() && *p != project;
        *p = project;
        closed
    });
    if closed {
        close_project();
    }
}

/// The open document of the editor, if there is one.
pub fn editor_document() -> Option<EditorDocument> {
    DOCUMENT.with(|d| d.borrow().clone())
}

/// Calls `f` once, when the editor's project closes (another opens, or none).
pub fn on_project_close(f: impl Fn() + 'static) {
    CLOSE_HOOKS.with(|h| h.borrow_mut().push(Rc::new(f)));
}

/// Runs the hooks of `on_project_close` and forgets them.
pub fn close_project() {
    let hooks = CLOSE_HOOKS.with(|h| std::mem::take(&mut *h.borrow_mut()));
    for f in hooks {
        f();
    }
}

/// Opens a group of edits: the changes of the document's text until `end_edit_group` are one undo step of
/// its `TextEditor` (a drag that moves a model). Groups nest: the outer one counts.
pub fn begin_edit_group() {
    GROUP.with(|g| {
        let (open, next, depth) = g.get();
        g.set(match open {
            Some(_) => (open, next, depth + 1),
            None => (Some(next), next + 1, 1),
        });
    });
}

/// Closes the group of `begin_edit_group`.
pub fn end_edit_group() {
    GROUP.with(|g| {
        let (open, next, depth) = g.get();
        g.set(if depth <= 1 {
            (None, next, 0)
        } else {
            (open, next, depth - 1)
        });
    });
}

/// The edit group open, if any.
pub fn edit_group() -> Option<u64> {
    GROUP.with(|g| g.get().0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_nest_and_a_new_one_has_a_new_number() {
        assert_eq!(edit_group(), None);
        begin_edit_group();
        let a = edit_group();
        begin_edit_group();
        assert_eq!(edit_group(), a);
        end_edit_group();
        assert_eq!(edit_group(), a);
        end_edit_group();
        assert_eq!(edit_group(), None);
        begin_edit_group();
        assert_ne!(edit_group(), a);
        end_edit_group();
    }

    #[test]
    fn the_hooks_run_once_when_the_project_changes() {
        let runs = Rc::new(Cell::new(0));
        let doc = |project: &str| EditorDocument {
            text: Bind::new(String::new, |_| {}),
            selection: Bind::new(|| None, |_| {}),
            path: "a.vk".into(),
            project: project.into(),
        };
        set_editor_document(Some(doc("/p")));
        let r = runs.clone();
        on_project_close(move || r.set(r.get() + 1));
        set_editor_document(Some(doc("/p")));
        assert_eq!(runs.get(), 0);
        set_editor_document(Some(doc("/q")));
        assert_eq!(runs.get(), 1);
        set_editor_document(None);
        assert_eq!(runs.get(), 1);
        assert!(editor_document().is_none());
    }
}
