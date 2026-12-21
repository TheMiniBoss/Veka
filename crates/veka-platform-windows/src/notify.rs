//! Notifications as Windows toasts (`ToastNotificationManager`).
//!
//! A toast needs an id of the app (AppUserModelID) that Windows knows: the app writes it under
//! `HKCU\Software\Classes\AppUserModelId\<id>`, with its name, the first time. A click on a toast comes on
//! a thread of the system: it goes back to the main thread with a message.

use std::cell::RefCell;
use std::sync::Mutex;

use veka_platform::{Notification, NotificationResponse, PlatformEvent};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};
use windows::core::{HSTRING, IInspectable, Interface, PCWSTR};

/// Thread message: clicks on toasts are waiting in `CLICKS`.
pub(crate) const WM_VEKA_NOTIFY: u32 = WM_APP + 3;

static CLICKS: Mutex<Vec<NotificationResponse>> = Mutex::new(Vec::new());

thread_local! {
    /// The toasts shown lately: their click handler lives as long as they do.
    static SHOWN: RefCell<Vec<ToastNotification>> = const { RefCell::new(Vec::new()) };
    /// The ids already written to the registry.
    static REGISTERED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The clicks waiting for the main thread.
pub(crate) fn take_clicks() -> Vec<PlatformEvent> {
    let clicks = std::mem::take(&mut *CLICKS.lock().unwrap_or_else(|e| e.into_inner()));
    clicks
        .into_iter()
        .map(|response| PlatformEvent::NotificationResponse { response })
        .collect()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Makes `app_id` known to Windows, named after the program.
fn register(app_id: &str) {
    if REGISTERED.with(|r| r.borrow().iter().any(|id| id == app_id)) {
        return;
    }
    let name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| app_id.to_owned());
    let key = wide(&format!("Software\\Classes\\AppUserModelId\\{app_id}"));
    let value = wide(&name);
    // SAFETY: NUL-terminated strings, live during the call; the size counts the bytes of `value`.
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            windows::core::w!("DisplayName"),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            (value.len() * 2) as u32,
        );
    }
    REGISTERED.with(|r| r.borrow_mut().push(app_id.to_owned()));
}

/// Whether the user lets the app show toasts; the answer is queued as an event.
pub(crate) fn request_authorization(app_id: &str) -> bool {
    register(app_id);
    let granted = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))
        .and_then(|n| n.Setting())
        .map(|s| s == NotificationSetting::Enabled);
    match granted {
        Ok(granted) => {
            crate::win::push(PlatformEvent::NotificationAuthorization { granted });
            true
        }
        Err(_) => false,
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The XML of a toast: title, subtitle and body, one button per action (its id as arguments).
pub(crate) fn toast_xml(n: &Notification) -> String {
    let mut xml = String::from("<toast><visual><binding template=\"ToastGeneric\">");
    for line in [&n.title, &n.subtitle, &n.body] {
        if !line.is_empty() {
            xml.push_str(&format!("<text>{}</text>", escape(line)));
        }
    }
    xml.push_str("</binding></visual>");
    if !n.actions.is_empty() {
        xml.push_str("<actions>");
        for a in &n.actions {
            xml.push_str(&format!(
                "<action content=\"{}\" arguments=\"{}\"/>",
                escape(&a.title),
                escape(&a.id)
            ));
        }
        xml.push_str("</actions>");
    }
    if !n.sound {
        xml.push_str("<audio silent=\"true\"/>");
    }
    xml.push_str("</toast>");
    xml
}

fn show(app_id: &str, n: &Notification, thread: u32) -> windows::core::Result<()> {
    register(app_id);
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(toast_xml(n)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    // A new toast with the same tag replaces the former one (a tag has at most 64 characters).
    let tag: String = n.id.chars().take(64).collect();
    toast.SetTag(&HSTRING::from(tag))?;
    let id = n.id.clone();
    toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
        move |_, args| {
            let action = args
                .as_ref()
                .and_then(|a| a.cast::<ToastActivatedEventArgs>().ok())
                .and_then(|a| a.Arguments().ok())
                .map(|a| a.to_string())
                .filter(|a| !a.is_empty());
            CLICKS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(NotificationResponse {
                    notification: id.clone(),
                    action,
                });
            // SAFETY: a message without pointers; a finished thread only makes the call fail.
            unsafe {
                let _ = PostThreadMessageW(thread, WM_VEKA_NOTIFY, WPARAM(0), LPARAM(0));
            }
            Ok(())
        },
    ))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?.Show(&toast)?;
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        s.push(toast);
        let extra = s.len().saturating_sub(32);
        s.drain(..extra);
    });
    Ok(())
}

/// Shows `n` as a toast of `app_id`; a click goes to `thread`.
pub(crate) fn post(app_id: &str, n: &Notification, thread: u32) -> bool {
    match show(app_id, n, thread) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("Veka: notification: {e}");
            false
        }
    }
}
