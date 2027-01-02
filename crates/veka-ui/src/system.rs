//! The services of the system an app uses out of its windows: keyboard shortcuts that work in every app
//! ([`GlobalShortcut`]), opening at login ([`LaunchAtLogin`]), the badge and progress of its icon
//! ([`AppIcon`]) and secrets such as passwords ([`SecureStorage`]).
//!
//! The app plugs the system in ([`set_system_services`]). Until then (a test, a preview, Linux), everything
//! is kept in memory: the calls work, and nothing leaves the app.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use veka_foundation::{Key, Modifiers};

pub use veka_foundation::{AppProgress, LoginItemStatus, SystemError};

use crate::element::Action;
use crate::element::Element;
use crate::primitive::Primitive;

/// What the system does for the app. `veka-app` gives it on Windows and macOS.
pub trait SystemServices {
    /// Takes the shortcut in every app; each press comes back with [`deliver_global_shortcut`].
    fn register_shortcut(&self, id: u32, key: Key, modifiers: Modifiers) -> Result<(), SystemError>;
    fn unregister_shortcut(&self, id: u32);
    fn login_item(&self) -> LoginItemStatus;
    fn set_login_item(&self, on: bool) -> Result<(), SystemError>;
    /// `""`: no badge.
    fn set_badge(&self, label: &str);
    fn set_progress(&self, progress: Option<AppProgress>);
    fn secret(&self, app_id: &str, key: &str) -> Result<Option<String>, SystemError>;
    /// `None` removes it; removing one that is not there is not an error.
    fn set_secret(&self, app_id: &str, key: &str, value: Option<&str>) -> Result<(), SystemError>;
}

/// Keeps everything in memory, without the system.
#[derive(Default)]
struct InMemory {
    login: Cell<bool>,
    secrets: RefCell<HashMap<(String, String), String>>,
}

impl SystemServices for InMemory {
    fn register_shortcut(&self, _: u32, _: Key, _: Modifiers) -> Result<(), SystemError> {
        Ok(())
    }
    fn unregister_shortcut(&self, _: u32) {}
    fn login_item(&self) -> LoginItemStatus {
        if self.login.get() {
            LoginItemStatus::Enabled
        } else {
            LoginItemStatus::Disabled
        }
    }
    fn set_login_item(&self, on: bool) -> Result<(), SystemError> {
        self.login.set(on);
        Ok(())
    }
    fn set_badge(&self, _: &str) {}
    fn set_progress(&self, _: Option<AppProgress>) {}
    fn secret(&self, app_id: &str, key: &str) -> Result<Option<String>, SystemError> {
        Ok(self
            .secrets
            .borrow()
            .get(&(app_id.to_owned(), key.to_owned()))
            .cloned())
    }
    fn set_secret(&self, app_id: &str, key: &str, value: Option<&str>) -> Result<(), SystemError> {
        let at = (app_id.to_owned(), key.to_owned());
        let mut secrets = self.secrets.borrow_mut();
        match value {
            Some(v) => secrets.insert(at, v.to_owned()),
            None => secrets.remove(&at),
        };
        Ok(())
    }
}

/// A shortcut someone asked for. The last one asked with the same keys gets the presses.
struct Asked {
    token: u32,
    key: Key,
    modifiers: Modifiers,
    action: Rc<dyn Fn()>,
}

thread_local! {
    static SERVICES: RefCell<Rc<dyn SystemServices>> = RefCell::new(Rc::new(InMemory::default()));
    static ASKED: RefCell<Vec<Asked>> = const { RefCell::new(Vec::new()) };
    /// The shortcuts taken from the system, by the id given to it.
    static TAKEN: RefCell<Vec<(u32, Key, Modifiers)>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u32> = const { Cell::new(1) };
    static BADGE: RefCell<String> = const { RefCell::new(String::new()) };
    static PROGRESS: Cell<Option<AppProgress>> = const { Cell::new(None) };
}

fn services() -> Rc<dyn SystemServices> {
    SERVICES.with(|s| s.borrow().clone())
}

/// Plugs the system in on this thread (`None`: in memory). The shortcuts, the badge and the progress asked
/// before are given to it.
pub fn set_system_services(new: Option<Rc<dyn SystemServices>>) {
    let new = new.unwrap_or_else(|| Rc::new(InMemory::default()));
    let old = SERVICES.with(|s| s.replace(new.clone()));
    for (id, key, modifiers) in TAKEN.with(|t| t.borrow().clone()) {
        old.unregister_shortcut(id);
        if let Err(e) = new.register_shortcut(id, key, modifiers) {
            report(key, modifiers, &e);
        }
    }
    let badge = BADGE.with(|b| b.borrow().clone());
    if !badge.is_empty() {
        new.set_badge(&badge);
    }
    if let Some(p) = PROGRESS.get() {
        new.set_progress(Some(p));
    }
}

fn report(key: Key, modifiers: Modifiers, e: &SystemError) {
    eprintln!("Veka: the global shortcut {key:?} ({modifiers:?}) does not work: {e}");
}

fn next_id() -> u32 {
    NEXT.replace(NEXT.get() + 1)
}

fn ask(key: Key, modifiers: Modifiers, action: Rc<dyn Fn()>) -> Result<u32, SystemError> {
    let writes = matches!(key, Key::Character(_)) && modifiers.without_shift().is_empty();
    if writes || key == Key::F(0) {
        // It would take a letter away from every app.
        return Err(SystemError::InvalidShortcut);
    }
    if !TAKEN.with(|t| t.borrow().iter().any(|t| (t.1, t.2) == (key, modifiers))) {
        let id = next_id();
        services().register_shortcut(id, key, modifiers)?;
        TAKEN.with(|t| t.borrow_mut().push((id, key, modifiers)));
    }
    let token = next_id();
    ASKED.with(|a| {
        a.borrow_mut().push(Asked {
            token,
            key,
            modifiers,
            action,
        });
    });
    Ok(token)
}

fn give_back(token: u32) {
    let Some((key, modifiers)) = ASKED.with(|a| {
        let mut a = a.borrow_mut();
        let i = a.iter().position(|s| s.token == token)?;
        let s = a.remove(i);
        a.iter()
            .all(|o| (o.key, o.modifiers) != (s.key, s.modifiers))
            .then_some((s.key, s.modifiers))
    }) else {
        return;
    };
    let id = TAKEN.with(|t| {
        let mut t = t.borrow_mut();
        let i = t.iter().position(|t| (t.1, t.2) == (key, modifiers))?;
        Some(t.remove(i).0)
    });
    if let Some(id) = id {
        services().unregister_shortcut(id);
    }
}

/// A keyboard shortcut that works while another app has the keyboard, until this value is dropped.
///
/// ```
/// use veka_ui::{GlobalShortcut, prelude::*};
/// let show = GlobalShortcut::new(Key::SPACE, Modifiers::COMMAND | Modifiers::SHIFT, || println!("show"));
/// match &show {
///     Ok(_) => {}
///     Err(e) => println!("choose another shortcut: {e}"),
/// }
/// ```
///
/// For a shortcut that lives with a view, see [`Element::on_global_shortcut`].
#[must_use = "the shortcut stops when this value is dropped; `keep` it for the whole life of the app"]
pub struct GlobalShortcut(u32);

impl fmt::Debug for GlobalShortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("GlobalShortcut").field(&self.0).finish()
    }
}

impl GlobalShortcut {
    /// Takes `key` with `modifiers` in every app. A letter needs a modifier other than Shift. Fails with
    /// [`SystemError::Taken`] when another app has this shortcut already.
    pub fn new(key: Key, modifiers: Modifiers, action: impl Fn() + 'static) -> Result<Self, SystemError> {
        ask(key, modifiers, Rc::new(action)).map(Self)
    }

    /// Keeps the shortcut until the app quits.
    pub fn keep(self) {
        std::mem::forget(self);
    }
}

impl Drop for GlobalShortcut {
    fn drop(&mut self) {
        give_back(self.0);
    }
}

/// The host gives a press of the shortcut `id`.
pub fn deliver_global_shortcut(id: u32) {
    let taken = TAKEN.with(|t| t.borrow().iter().find(|t| t.0 == id).map(|t| (t.1, t.2)));
    if let Some((key, modifiers)) = taken {
        press_global_shortcut(key, modifiers);
    }
}

/// Runs the action of a global shortcut as if it was pressed (tests). False when nobody asked for it.
pub fn press_global_shortcut(key: Key, modifiers: Modifiers) -> bool {
    let action = ASKED.with(|a| {
        a.borrow()
            .iter()
            .rev()
            .find(|s| (s.key, s.modifiers) == (key, modifiers))
            .map(|s| s.action.clone())
    });
    if let Some(action) = &action {
        action();
    }
    action.is_some()
}

/// The primitive of `.on_global_shortcut`.
#[derive(Debug)]
pub struct GlobalShortcutPrim {
    /// `None`: no shortcut (`.onGlobalShortcut("")` in `.vk`).
    pub shortcut: Option<(Key, Modifiers)>,
    pub action: Action,
}

/// What the node keeps: the shortcut taken, and the action of the last update.
#[derive(Default)]
struct Held {
    shortcut: Option<(Key, Modifiers)>,
    action: Rc<RefCell<Option<Action>>>,
    taken: Option<GlobalShortcut>,
}

impl Primitive for GlobalShortcutPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "onGlobalShortcut"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        let mut held = Held::default();
        self.updated(&mut held);
        Box::new(held)
    }

    fn updated(&self, state: &mut dyn std::any::Any) {
        let Some(held) = state.downcast_mut::<Held>() else {
            return;
        };
        *held.action.borrow_mut() = Some(self.action.clone());
        if held.shortcut == self.shortcut {
            return;
        }
        held.shortcut = self.shortcut;
        // The former one first: the new one may have the same keys.
        held.taken = None;
        let Some((key, modifiers)) = self.shortcut else {
            return;
        };
        let action = held.action.clone();
        let run = move || {
            let action = action.borrow().clone();
            if let Some(action) = action {
                action.call();
            }
        };
        held.taken = GlobalShortcut::new(key, modifiers, run)
            .inspect_err(|e| report(key, modifiers, e))
            .ok();
    }
}

impl Element {
    /// Calls `f` when `key` is pressed with `modifiers`, even while another app has the keyboard, as long as
    /// this view is in an open window. Written to the log when another app has this shortcut already:
    /// [`GlobalShortcut::new`] tells it to the app.
    pub fn on_global_shortcut(self, key: Key, modifiers: Modifiers, f: impl FnMut() + 'static) -> Element {
        self.wrap(GlobalShortcutPrim {
            shortcut: Some((key, modifiers)),
            action: Action::new(f),
        })
    }
}

/// Opening the app when the user logs in, as `SMAppService.mainApp` of macOS. Only do it when the user asks.
///
/// ```
/// use veka_ui::LaunchAtLogin;
/// LaunchAtLogin::set_enabled(true).unwrap();
/// assert!(LaunchAtLogin::is_enabled());
/// ```
#[derive(Debug)]
pub struct LaunchAtLogin;

impl LaunchAtLogin {
    pub fn is_enabled() -> bool {
        Self::status() == LoginItemStatus::Enabled
    }

    /// Also tells when the user turned it off in the settings of the system.
    pub fn status() -> LoginItemStatus {
        services().login_item()
    }

    /// On macOS, the app must be packaged in a `.app`. Once the user turned it off in the settings of the
    /// system, only they can turn it on again: [`SystemError::NeedsApproval`].
    pub fn set_enabled(on: bool) -> Result<(), SystemError> {
        services().set_login_item(on)
    }
}

/// The icon of the app in the Dock of macOS and the taskbar of Windows.
///
/// ```
/// use veka_ui::{AppIcon, AppProgress};
/// AppIcon::set_badge(3);
/// AppIcon::set_progress(AppProgress::Value(0.4));
/// AppIcon::set_progress(None);
/// ```
#[derive(Debug)]
pub struct AppIcon;

impl AppIcon {
    /// A number or a short text on the icon; `0` or `""` removes it.
    pub fn set_badge(label: impl fmt::Display) {
        let label = match label.to_string() {
            l if l == "0" => String::new(),
            l => l,
        };
        if BADGE.with(|b| b.replace(label.clone())) != label {
            services().set_badge(&label);
        }
    }

    /// The badge now (`""`: none).
    pub fn badge() -> String {
        BADGE.with(|b| b.borrow().clone())
    }

    /// A progress bar on the icon; `None` removes it.
    pub fn set_progress(progress: impl Into<Option<AppProgress>>) {
        let progress = progress.into().map(AppProgress::clamped);
        if PROGRESS.replace(progress) != progress {
            services().set_progress(progress);
        }
    }

    pub fn progress() -> Option<AppProgress> {
        PROGRESS.get()
    }
}

/// Passwords, tokens and keys, encrypted by the system for this user: the Keychain on macOS, the data
/// protection of Windows (DPAPI). Each app has its own, named by its id (`App::app_id`).
///
/// ```
/// use veka_ui::SecureStorage;
/// SecureStorage::set("token", "s3cret").unwrap();
/// assert_eq!(SecureStorage::get("token").unwrap().as_deref(), Some("s3cret"));
/// SecureStorage::remove("token").unwrap();
/// ```
#[derive(Debug)]
pub struct SecureStorage;

impl SecureStorage {
    /// `None` when there is no secret of this name.
    pub fn get(key: &str) -> Result<Option<String>, SystemError> {
        services().secret(&app()?, key)
    }

    pub fn set(key: &str, value: &str) -> Result<(), SystemError> {
        services().set_secret(&app()?, key, Some(value))
    }

    /// Removes the secret, if there is one.
    pub fn remove(key: &str) -> Result<(), SystemError> {
        services().set_secret(&app()?, key, None)
    }
}

/// The id the secrets are kept under. It names a place of the system: nothing in it can lead elsewhere.
fn app() -> Result<String, SystemError> {
    let id = crate::app_id().unwrap_or_else(|| "veka".into());
    if id.is_empty() || id.contains(['\\', '\0']) {
        return Err(SystemError::Other(format!(
            "{id:?} is not an app id: write it as \"com.example.notes\""
        )));
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: (Key, Modifiers) = (Key::SPACE, Modifiers::ALT);

    fn count(n: &Rc<Cell<u32>>) -> impl Fn() + 'static {
        let n = n.clone();
        move || n.set(n.get() + 1)
    }

    /// Another app has F5; the rest is written down.
    #[derive(Default)]
    struct Fake(RefCell<Vec<String>>, InMemory);

    impl SystemServices for Fake {
        fn register_shortcut(&self, _: u32, key: Key, _: Modifiers) -> Result<(), SystemError> {
            if key == Key::F(5) {
                return Err(SystemError::Taken);
            }
            self.0.borrow_mut().push(format!("take {key:?}"));
            Ok(())
        }
        fn unregister_shortcut(&self, _: u32) {
            self.0.borrow_mut().push("give back".into());
        }
        fn login_item(&self) -> LoginItemStatus {
            self.1.login_item()
        }
        fn set_login_item(&self, on: bool) -> Result<(), SystemError> {
            self.1.set_login_item(on)
        }
        fn set_badge(&self, label: &str) {
            self.0.borrow_mut().push(format!("badge {label:?}"));
        }
        fn set_progress(&self, p: Option<AppProgress>) {
            self.0.borrow_mut().push(format!("progress {p:?}"));
        }
        fn secret(&self, app: &str, key: &str) -> Result<Option<String>, SystemError> {
            self.1.secret(app, key)
        }
        fn set_secret(&self, app: &str, key: &str, value: Option<&str>) -> Result<(), SystemError> {
            self.1.set_secret(app, key, value)
        }
    }

    #[test]
    fn the_last_shortcut_asked_gets_the_press() {
        let (a, b) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let first = GlobalShortcut::new(SPACE.0, SPACE.1, count(&a)).unwrap();
        let second = GlobalShortcut::new(SPACE.0, SPACE.1, count(&b)).unwrap();
        assert!(press_global_shortcut(SPACE.0, SPACE.1));
        drop(second);
        assert!(press_global_shortcut(SPACE.0, SPACE.1));
        drop(first);
        assert!(!press_global_shortcut(SPACE.0, SPACE.1));
        assert_eq!((a.get(), b.get()), (1, 1));
    }

    #[test]
    fn a_shortcut_never_takes_a_plain_letter() {
        for m in [Modifiers::NONE, Modifiers::SHIFT] {
            assert_eq!(
                GlobalShortcut::new(Key::Character('a'), m, || {}).unwrap_err(),
                SystemError::InvalidShortcut
            );
        }
        assert!(GlobalShortcut::new(Key::F(9), Modifiers::NONE, || {}).is_ok());
    }

    #[test]
    fn the_system_gets_what_was_asked_before_it() {
        let fake = Rc::new(Fake::default());
        let kept = GlobalShortcut::new(SPACE.0, SPACE.1, || {}).unwrap();
        AppIcon::set_badge(3);
        AppIcon::set_progress(AppProgress::Value(2.0));
        set_system_services(Some(fake.clone()));
        AppIcon::set_badge(3);
        AppIcon::set_badge(0);
        assert_eq!(
            GlobalShortcut::new(Key::F(5), Modifiers::NONE, || {}).unwrap_err(),
            SystemError::Taken
        );
        // A refused shortcut leaves nothing behind.
        assert!(!press_global_shortcut(Key::F(5), Modifiers::NONE));
        let again = GlobalShortcut::new(SPACE.0, SPACE.1, || {}).unwrap();
        drop(kept);
        drop(again);
        assert_eq!(
            *fake.0.borrow(),
            [
                "take Character(' ')",
                "badge \"3\"",
                "progress Some(Value(1.0))",
                "badge \"\"",
                "give back"
            ]
        );
    }

    #[test]
    fn a_view_holds_its_shortcut_while_it_shows() {
        use crate::prelude::*;
        use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
        static PRESSES: AtomicU32 = AtomicU32::new(0);
        // 0: the view is gone.
        let step = crate::Shared::new(1);
        let read = step.clone();
        let mut s = Surface::new(component(move || {
            let by = read.get();
            if by > 0 {
                Text("a").on_global_shortcut(SPACE.0, SPACE.1, move || {
                    PRESSES.fetch_add(by, Relaxed);
                })
            } else {
                Text("b").into_element()
            }
        }));
        s.resize(Size::new(100.0, 100.0), 1.0);
        s.frame();
        assert!(press_global_shortcut(SPACE.0, SPACE.1));
        // The action follows what the view reads.
        step.set(10);
        s.frame();
        assert!(press_global_shortcut(SPACE.0, SPACE.1));
        assert_eq!(PRESSES.load(Relaxed), 11);
        step.set(0);
        s.frame();
        assert!(!press_global_shortcut(SPACE.0, SPACE.1));
    }

    #[test]
    fn secrets_belong_to_an_app() {
        SecureStorage::set("token", "a").unwrap();
        SecureStorage::set("token", "b").unwrap();
        assert_eq!(SecureStorage::get("token").unwrap().as_deref(), Some("b"));
        SecureStorage::remove("token").unwrap();
        SecureStorage::remove("token").unwrap();
        assert_eq!(SecureStorage::get("token"), Ok(None));
    }
}
