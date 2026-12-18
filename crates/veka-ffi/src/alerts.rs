//! Alerts and confirmation dialogs: `veka_alert`, `veka_confirmation_dialog` and the role of a button,
//! `veka_button_role`.

use std::ffi::c_char;

use veka_ui::views::{AlertAction, Bind, ButtonRole};

use crate::state::state;
use crate::{VekaElement, VekaState, boxed, guard, string, take, take_all};

/// What a button does in an alert or a dialog.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaButtonRole {
    /// An ordinary button (the first one is the default, Enter runs it).
    None,
    /// Closes without doing anything; Escape runs it, and a confirmation dialog shows it last.
    Cancel,
    /// Deletes or loses something: drawn in red.
    Destructive,
    /// The main action: prominent, the default button, last in a row of actions.
    Primary,
}

/// Gives a role to `element` (consumed), usually a `veka_button` for `veka_alert`: a destructive button
/// is drawn in red.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_button_role(
    element: *mut VekaElement,
    role: VekaButtonRole,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.role(match role {
            VekaButtonRole::None => ButtonRole::None,
            VekaButtonRole::Cancel => ButtonRole::Cancel,
            VekaButtonRole::Destructive => ButtonRole::Destructive,
            VekaButtonRole::Primary => ButtonRole::Primary,
        })))
    })
}

/// Reads the buttons of an alert (all consumed). Each one must be a `veka_button`, with or without
/// `veka_button_role`.
unsafe fn actions(
    items: *const *mut VekaElement,
    count: usize,
    what: &str,
) -> Result<Vec<AlertAction>, String> {
    // SAFETY: API contract.
    let items = unsafe { take_all(items, count) }?;
    items
        .iter()
        .map(|e| AlertAction::from_element(e).ok_or_else(|| format!("{what}: an action is not a button")))
        .collect()
}

/// An optional C string: NULL gives `None`.
unsafe fn optional(s: *const c_char, what: &str) -> Result<Option<String>, String> {
    if s.is_null() {
        return Ok(None);
    }
    // SAFETY: API contract.
    Ok(Some(unsafe { string(s, what) }?.to_owned()))
}

/// An alert over the window while `is_presented` (a boolean state) is true: `title`, an optional
/// `message` (NULL for none) and the `count` `buttons` (consumed; an « OK » when there are none).
/// A click on a button closes the alert, then runs the button; Enter runs the default button and Escape
/// the `Cancel` one. `element` is consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_alert(
    element: *mut VekaElement,
    title: *const c_char,
    is_presented: *mut VekaState,
    buttons: *const *mut VekaElement,
    count: usize,
    message: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let actions = unsafe { actions(buttons, count, "veka_alert") };
        let element = unsafe { take(element) }?;
        let actions = actions?;
        let title = unsafe { string(title, "veka_alert") }?.to_owned();
        let message = unsafe { optional(message, "veka_alert") }?;
        let s = state::<bool>(is_presented)?;
        Ok(boxed(element.alert(
            title,
            Bind::from(s),
            actions,
            message.as_deref(),
        )))
    })
}

/// A dialog that asks to confirm an action, as `veka_alert` but with the buttons one under the other
/// and the `Cancel` one last. `title_visible` false hides the title.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_confirmation_dialog(
    element: *mut VekaElement,
    title: *const c_char,
    title_visible: bool,
    is_presented: *mut VekaState,
    buttons: *const *mut VekaElement,
    count: usize,
    message: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let actions = unsafe { actions(buttons, count, "veka_confirmation_dialog") };
        let element = unsafe { take(element) }?;
        let actions = actions?;
        let title = unsafe { string(title, "veka_confirmation_dialog") }?.to_owned();
        let message = unsafe { optional(message, "veka_confirmation_dialog") }?;
        let s = state::<bool>(is_presented)?;
        Ok(boxed(element.confirmation_dialog(
            title,
            title_visible,
            Bind::from(s),
            actions,
            message.as_deref(),
        )))
    })
}
