//! Undo and Redo for the whole app: the history of the window (`UndoManager`). The Edit menu and
//! ⌘Z / ⌘⇧Z (Ctrl+Z / Ctrl+Y) use it without code.

use std::ffi::{CString, c_char, c_void};

use veka_ui::UndoManager;

use crate::value::{VekaActionFn, VekaFreeFn};
use crate::{context, guard, string};

thread_local! {
    static NAME: std::cell::RefCell<CString> = std::cell::RefCell::default();
}

/// The `user` of a registered step, freed with the step.
struct Owned {
    callback: unsafe extern "C" fn(cx: *mut crate::VekaContext, user: *mut c_void),
    user: *mut c_void,
    free: VekaFreeFn,
}

impl Drop for Owned {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: given by the C for this, called once.
            unsafe { free(self.user) };
        }
    }
}

/// Registers `callback`, the action that undoes a change, under `name` ("Rename", shown in the Edit menu
/// as "Undo Rename"). What `callback` registers when it runs is the step that redoes the change. Veka calls
/// `free(user)` (may be NULL) when it forgets the step. The changes registered during one click or key
/// are one step.
// `user` is only given back to the C's own functions.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_undo_register(
    name: *const c_char,
    callback: VekaActionFn,
    user: *mut c_void,
    free: VekaFreeFn,
) {
    guard((), || {
        let owned = Owned {
            callback: callback.ok_or("veka_undo_register : fonction NULL")?,
            user,
            free,
        };
        // SAFETY: API contract.
        let name = unsafe { string(name, "veka_undo_register") }?;
        UndoManager::current().register(name, move || {
            // The whole `Owned` lives in the closure (its fields alone would free `user` now).
            let o = &owned;
            // SAFETY: function and `user` valid until `free` (API contract).
            unsafe { (o.callback)(context(), o.user) };
        });
        Ok(())
    })
}

/// Opens a group: what is registered until `veka_undo_end_group` is one step named `name` (may be NULL:
/// the name of its first change).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_undo_begin_group(name: *const c_char) {
    guard((), || {
        let name = if name.is_null() {
            ""
        } else {
            // SAFETY: API contract.
            unsafe { string(name, "veka_undo_begin_group") }?
        };
        UndoManager::current().begin_group(name);
        Ok(())
    })
}

/// Closes the group opened by `veka_undo_begin_group`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_end_group() {
    UndoManager::current().end_group();
}

/// Undoes the last step. `false` when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_undo() -> bool {
    guard(false, || Ok(UndoManager::current().undo()))
}

/// Redoes the last step undone. `false` when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_redo() -> bool {
    guard(false, || Ok(UndoManager::current().redo()))
}

/// There is a step to undo (`redo`: to redo).
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_can_undo(redo: bool) -> bool {
    let m = UndoManager::current();
    if redo { m.can_redo() } else { m.can_undo() }
}

/// The name of the step Undo (`redo`: Redo) would run, `""` when there is none. Valid until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_action_name(redo: bool) -> *const c_char {
    let m = UndoManager::current();
    let name = if redo {
        m.redo_action_name()
    } else {
        m.undo_action_name()
    };
    let name = CString::new(name.unwrap_or_default().replace('\0', " ")).unwrap_or_default();
    NAME.with(|n| {
        *n.borrow_mut() = name;
        n.borrow().as_ptr()
    })
}

/// Keeps at most `levels` steps to undo (0: no limit, the default).
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_set_levels(levels: usize) {
    UndoManager::current().set_levels_of_undo(levels);
}

/// Forgets every step.
#[unsafe(no_mangle)]
pub extern "C" fn veka_undo_remove_all() {
    UndoManager::current().remove_all();
}
