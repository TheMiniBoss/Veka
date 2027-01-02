//! The services of the system: the status item (`MenuBarExtra`), notifications, global shortcuts, opening at
//! login, the icon of the app and secrets.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};

use veka_foundation::{Key, Modifiers};
use veka_ui::{
    AppIcon, AppProgress, GlobalShortcut, LaunchAtLogin, LoginItemStatus, Notification, Notifications,
    SecureStorage,
};

use crate::app::{VekaApp, VekaBodyFn, VekaSetupFn, window_view};
use crate::keyboard::{
    VEKA_MODIFIER_COMMAND, VEKA_MODIFIER_CONTROL, VEKA_MODIFIER_OPTION, VEKA_MODIFIER_SHIFT,
};
use crate::value::{VekaActionFn, action};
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

/// No progress on the icon of the app.
pub const VEKA_APP_PROGRESS_NONE: u32 = 0;
/// A value from 0 to 1.
pub const VEKA_APP_PROGRESS_VALUE: u32 = 1;
/// Work of an unknown length.
pub const VEKA_APP_PROGRESS_INDETERMINATE: u32 = 2;
/// Paused at a value.
pub const VEKA_APP_PROGRESS_PAUSED: u32 = 3;
/// Stopped by an error at a value.
pub const VEKA_APP_PROGRESS_ERROR: u32 = 4;

/// The app does not open at login.
pub const VEKA_LOGIN_DISABLED: i32 = 0;
/// The app opens at login.
pub const VEKA_LOGIN_ENABLED: i32 = 1;
/// The app asked for it, and the user turned it off in the settings of the system.
pub const VEKA_LOGIN_NEEDS_APPROVAL: i32 = 2;

thread_local! {
    /// The shortcuts of `veka_global_shortcut_register`: the number given to the C is the place, from 1.
    static SHORTCUTS: RefCell<Vec<Option<GlobalShortcut>>> = const { RefCell::new(Vec::new()) };
    /// The text returned by `veka_secret_get`, kept until the next call.
    static LAST_SECRET: RefCell<CString> = RefCell::new(CString::default());
}

/// Takes `key` with `modifiers` (`VEKA_MODIFIER_*`) in every app: `callback` is called even while another app
/// has the keyboard. Returns its number for `veka_global_shortcut_unregister`, or 0 on error (another app has
/// this shortcut: see `veka_last_error`). For a shortcut that lives with a view: `veka_on_global_shortcut`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_global_shortcut_register(
    key: *const c_char,
    modifiers: u32,
    callback: VekaActionFn,
    user: *mut c_void,
) -> u32 {
    guard(0, || {
        // SAFETY: the contract of the API.
        let name = unsafe { string(key, "key")? };
        let key = Key::from_name(name).ok_or_else(|| format!("unknown key: {name}"))?;
        let held = [
            (VEKA_MODIFIER_COMMAND, Modifiers::COMMAND),
            (VEKA_MODIFIER_SHIFT, Modifiers::SHIFT),
            (VEKA_MODIFIER_OPTION, Modifiers::ALT),
            (VEKA_MODIFIER_CONTROL, Modifiers::CONTROL),
        ]
        .into_iter()
        .filter(|(bit, _)| modifiers & bit != 0)
        .fold(Modifiers::NONE, |all, (_, m)| all | m);
        let action = action(callback, user)?;
        let taken = GlobalShortcut::new(key, held, move || action.call()).map_err(|e| e.to_string())?;
        Ok(SHORTCUTS.with(|s| {
            let mut s = s.borrow_mut();
            let at = s.iter().position(Option::is_none).unwrap_or_else(|| {
                s.push(None);
                s.len() - 1
            });
            s[at] = Some(taken);
            at as u32 + 1
        }))
    })
}

/// Gives back a shortcut of `veka_global_shortcut_register` (0: nothing to do).
#[unsafe(no_mangle)]
pub extern "C" fn veka_global_shortcut_unregister(shortcut: u32) {
    let taken = SHORTCUTS.with(|s| {
        let at = (shortcut as usize).checked_sub(1)?;
        s.borrow_mut().get_mut(at)?.take()
    });
    drop(taken);
}

/// Whether the app opens when the user logs in: `VEKA_LOGIN_*`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_launch_at_login() -> i32 {
    match LaunchAtLogin::status() {
        LoginItemStatus::Disabled => VEKA_LOGIN_DISABLED,
        LoginItemStatus::Enabled => VEKA_LOGIN_ENABLED,
        LoginItemStatus::NeedsApproval => VEKA_LOGIN_NEEDS_APPROVAL,
    }
}

/// Opens the app when the user logs in, or no longer. Only do it when the user asks. Returns 0, or -1 on error
/// (an app not packaged on macOS, or turned off by the user in the settings of the system).
#[unsafe(no_mangle)]
pub extern "C" fn veka_set_launch_at_login(on: bool) -> i32 {
    guard(-1, || {
        LaunchAtLogin::set_enabled(on).map_err(|e| e.to_string())?;
        Ok(0)
    })
}

/// A number or a short text on the icon of the app, in the Dock or the taskbar. `"0"`, `""` or NULL removes it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_icon_set_badge(label: *const c_char) {
    guard((), || {
        // SAFETY: the contract of the API.
        AppIcon::set_badge(unsafe { opt(label, "label")? }.unwrap_or_default());
        Ok(())
    })
}

/// The progress on the icon of the app, in the Dock or the taskbar: `state` is a `VEKA_APP_PROGRESS_*`, and
/// `value` goes from 0 to 1.
#[unsafe(no_mangle)]
pub extern "C" fn veka_app_icon_set_progress(state: u32, value: f32) {
    guard((), || {
        AppIcon::set_progress(match state {
            VEKA_APP_PROGRESS_NONE => None,
            VEKA_APP_PROGRESS_VALUE => Some(AppProgress::Value(value)),
            VEKA_APP_PROGRESS_INDETERMINATE => Some(AppProgress::Indeterminate),
            VEKA_APP_PROGRESS_PAUSED => Some(AppProgress::Paused(value)),
            VEKA_APP_PROGRESS_ERROR => Some(AppProgress::Error(value)),
            _ => return Err(format!("unknown progress state: {state}")),
        });
        Ok(())
    })
}

/// Reads the secret `key` of the app (a password, a token), decrypted by the system: `value` receives it, or
/// NULL when there is none. It is valid until the next call of `veka_secret_get`. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_secret_get(key: *const c_char, value: *mut *const c_char) -> i32 {
    guard(-1, || {
        if value.is_null() {
            return Err("veka_secret_get: NULL value".into());
        }
        // SAFETY: the contract of the API.
        let key = unsafe {
            *value = std::ptr::null();
            string(key, "key")?
        };
        if let Some(secret) = SecureStorage::get(key).map_err(|e| e.to_string())? {
            let secret = CString::new(secret).map_err(|_| "this secret holds a zero byte".to_string())?;
            let kept = LAST_SECRET.with(|l| {
                *l.borrow_mut() = secret;
                l.borrow().as_ptr()
            });
            // SAFETY: the contract of the API.
            unsafe { *value = kept };
        }
        Ok(0)
    })
}

/// Keeps `value` under `key`, encrypted by the system for this user: the Keychain on macOS, DPAPI on Windows.
/// NULL removes it. Returns 0, or -1 on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_secret_set(key: *const c_char, value: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: the contract of the API.
        let (key, value) = unsafe { (string(key, "key")?, opt(value, "value")?) };
        match value {
            Some(v) => SecureStorage::set(key, &v),
            None => SecureStorage::remove(key),
        }
        .map_err(|e| e.to_string())?;
        Ok(0)
    })
}
