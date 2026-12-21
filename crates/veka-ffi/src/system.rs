//! The services of the system: the status item (`MenuBarExtra`) and notifications.

use std::ffi::{CString, c_char, c_void};

use veka_ui::{Notification, Notifications};

use crate::app::{VekaApp, VekaBodyFn, VekaSetupFn, window_view};
use crate::{guard, string};

/// Adds an icon of the app in the menu bar of macOS or the notification area of Windows, as SwiftUI's
/// `MenuBarExtra`. `system_image` names a symbol (`"bolt"`). `body` gives the menu: a `veka_vstack` of
/// `veka_button`, `veka_toggle`, `veka_divider` and `veka_menu` (its lines), rebuilt when a state changes.
/// An app with only this icon runs without a window until a `veka_quit_app()`. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_menu_bar_extra(
    app: *mut VekaApp,
    title: *const c_char,
    system_image: *const c_char,
    setup: VekaSetupFn,
    body: VekaBodyFn,
    user: *mut c_void,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("veka_app_menu_bar_extra: NULL app".into());
        }
        if body.is_none() {
            return Err("veka_app_menu_bar_extra: NULL body".into());
        }
        // SAFETY: the contract of the API.
        let (title, image) = unsafe { (string(title, "title")?, string(system_image, "system_image")?) };
        let view = window_view(setup, body, user);
        // SAFETY: the contract of the API.
        let app = unsafe { &mut *app };
        app.app = std::mem::take(&mut app.app).menu_bar_extra(title, image, move || {
            let e = view();
            // The lines of a stack are the lines of the menu.
            if e.primitive_names().first().is_some_and(|n| *n == "VStack") {
                e.children().to_vec()
            } else {
                vec![e]
            }
        });
        Ok(0)
    })
}

/// Quits the app, as the « Quit » command (each window is asked to close first). Call it in an action.
#[unsafe(no_mangle)]
pub extern "C" fn veka_quit_app() {
    veka_ui::views::quit_app();
}

/// A button of a notification.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaNotificationAction {
    /// Given back to `veka_notifications_on_response`.
    pub id: *const c_char,
    pub title: *const c_char,
}

/// A notification (`veka_notification_post_ex`). NULL strings are empty; `id` NULL makes one.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaNotification {
    pub id: *const c_char,
    pub title: *const c_char,
    pub subtitle: *const c_char,
    pub body: *const c_char,
    pub actions: *const VekaNotificationAction,
    pub action_count: usize,
    /// Without the sound of the system.
    pub silent: bool,
}

/// A string that may be NULL.
///
/// # Safety
/// `s` is NULL or a C string.
unsafe fn opt(s: *const c_char, what: &str) -> Result<Option<String>, String> {
    if s.is_null() {
        return Ok(None);
    }
    // SAFETY: the contract of the API.
    unsafe { string(s, what) }.map(|s| Some(s.to_owned()))
}

/// Shows a notification of the system with `title` and `body` (macOS Notification Center, Windows toast;
/// run by `cargo run`, it is written to the log). Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_notification_post(title: *const c_char, body: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: the contract of the API.
        let (title, body) = unsafe { (string(title, "title")?, opt(body, "body")?) };
        Notifications::post(Notification::new(title, body.unwrap_or_default()));
        Ok(0)
    })
}

/// Shows `notification`, with its subtitle and buttons. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_notification_post_ex(notification: *const VekaNotification) -> i32 {
    guard(-1, || {
        if notification.is_null() {
            return Err("veka_notification_post_ex: NULL notification".into());
        }
        // SAFETY: the contract of the API: a valid structure, `action_count` buttons.
        let n = unsafe { &*notification };
        // SAFETY: idem.
        let mut out = unsafe {
            Notification::new(
                opt(n.title, "title")?.unwrap_or_default(),
                opt(n.body, "body")?.unwrap_or_default(),
            )
            .subtitle(opt(n.subtitle, "subtitle")?.unwrap_or_default())
        };
        // SAFETY: idem.
        if let Some(id) = unsafe { opt(n.id, "id")? } {
            out = out.id(id);
        }
        if n.action_count > 0 {
            if n.actions.is_null() {
                return Err("veka_notification_post_ex: NULL actions".into());
            }
            // SAFETY: idem.
            let actions = unsafe { std::slice::from_raw_parts(n.actions, n.action_count) };
            for a in actions {
                // SAFETY: idem.
                out = unsafe { out.action(string(a.id, "action id")?, string(a.title, "action title")?) };
            }
        }
        if n.silent {
            out = out.silent();
        }
        Notifications::post(out);
        Ok(0)
    })
}

/// Called with the answer of the user to `veka_notifications_request_authorization`.
pub type VekaAuthorizationFn = Option<unsafe extern "C" fn(granted: bool, user: *mut c_void)>;

/// Called when the user clicks a notification (`action` NULL) or one of its buttons. The strings live
/// during the call.
pub type VekaNotificationResponseFn =
    Option<unsafe extern "C" fn(notification: *const c_char, action: *const c_char, user: *mut c_void)>;

/// Asks the user whether the app may post notifications; `then(granted, user)` gets the answer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_notifications_request_authorization(
    then: VekaAuthorizationFn,
    user: *mut c_void,
) {
    Notifications::request_authorization(move |granted| {
        if let Some(f) = then {
            // SAFETY: a function and `user` given by the C, valid while the app runs.
            unsafe { f(granted, user) };
        }
    });
}

/// `f` is called when the user clicks a notification of the app or one of its buttons (NULL: no more).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_notifications_on_response(f: VekaNotificationResponseFn, user: *mut c_void) {
    Notifications::on_response(move |r| {
        let Some(f) = f else { return };
        let id = CString::new(r.notification.clone()).unwrap_or_default();
        let action = r.action.clone().map(|a| CString::new(a).unwrap_or_default());
        // SAFETY: a function and `user` given by the C; the strings live during the call.
        unsafe {
            f(
                id.as_ptr(),
                action.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()),
                user,
            )
        };
    });
}
