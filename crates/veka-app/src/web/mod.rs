//! The web pages of the windows (`veka_ui::web`): the browser engine of the system, WebView2 on Windows and WebKit
//! on macOS, shows each page under Veka's own drawing, which leaves it a hole. See `Docs/VEKA_WEB.md`.
//!
//! The engine answers later, from the event loop: its answers wait in a box, read at the next event, so that
//! nothing of the app changes in the middle of a call.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use veka_foundation::{Key, Modifiers, Rect, Vector};
use veka_platform::{MouseButton, PlatformContext, PlatformEvent, Point, WindowId};
use veka_ui::web::{ProfileCommand, WebPage, WebProfile};
use veka_ui::{InputEvent, WebPlace};

use crate::Host;

mod extensions;
use extensions::{Record, Store};

#[cfg(target_os = "macos")]
#[path = "picture_macos.rs"]
mod picture;
#[cfg(windows)]
#[path = "picture_windows.rs"]
mod picture;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "none.rs"]
mod system;

/// A window that shows, for the engine.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct Window<'a> {
    pub id: WindowId,
    pub scale: f32,
    pub pages: &'a [WebPlace],
}

/// What the engine answers.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) enum Answer {
    /// The extension `id` of `profile` is loaded, and the engine knows it by this name; or it was refused.
    Extension {
        profile: String,
        id: String,
        result: Result<String, String>,
    },
    /// The page took the keyboard, or lost it.
    Focus(u64, bool),
    /// A shortcut of the app, typed in a page.
    #[cfg_attr(not(windows), allow(dead_code))]
    Key(Key, Modifiers),
}

/// What the pointer does over a page.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum Mouse {
    Move,
    Leave,
    Button(MouseButton, bool),
    Scroll(Vector),
    /// ⌃ + wheel, as [`PlatformEvent::Magnify`].
    Zoom(f32),
}

/// The name of a profile for the engine and the disk.
fn key_of(profile: &WebProfile) -> String {
    match profile.name() {
        Some(name) => extensions::folder_name(name),
        None => format!("Private-{}", profile.id()),
    }
}

/// `%LOCALAPPDATA%\<app>\Web`, `~/Library/Application Support/<app>/Web`.
fn data_dir() -> Option<PathBuf> {
    let app = veka_ui::app_data_dir()?;
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| cfg!(windows) && !v.is_empty());
    let app = match (local, app.file_name()) {
        (Some(local), Some(id)) => PathBuf::from(local).join(id),
        _ => app,
    };
    Some(app.join("Web"))
}

/// A named profile in use.
struct Profile {
    profile: WebProfile,
    store: Store,
    records: Vec<Record>,
}

impl Profile {
    fn show(&self) {
        let list = self.records.iter().map(|r| r.shown(system::SCHEME)).collect();
        self.profile.update_info(|i| i.extensions = list);
    }

    fn save(&self) {
        if let Err(e) = self.store.save(&self.records) {
            self.profile.update_info(|i| i.error = Some(e));
        }
    }
}

/// The extensions copied by other threads: the profile, and what was copied.
type Installed = Arc<Mutex<Vec<(String, Result<Record, String>)>>>;

pub(crate) struct Web {
    engine: system::Engine,
    profiles: HashMap<String, Profile>,
    installed: Installed,
    /// The window and the page under the pointer.
    over: Option<(WindowId, u64)>,
    /// The page that keeps the pointer while buttons are held, and how many.
    held: Option<(WindowId, u64, u32)>,
    /// Buttons held by the views of Veka: a page they are dragged over does not see them.
    views_hold: u32,
    /// The page that has the keyboard.
    focused: Option<(WindowId, u64)>,
    /// Where the pointer was last, in each window.
    pointer: HashMap<WindowId, Point>,
}

impl Web {
    pub fn new() -> Self {
        Self {
            engine: system::Engine::new(data_dir()),
            profiles: HashMap::new(),
            installed: Installed::default(),
            over: None,
            held: None,
            views_hold: 0,
            focused: None,
            pointer: HashMap::new(),
        }
    }

    /// Before the window `id` is destroyed: its pages that live on leave it.
    pub fn closing(&mut self, id: WindowId) {
        self.engine.closing(id);
        self.pointer.remove(&id);
        self.over = self.over.filter(|o| o.0 != id);
        self.held = self.held.filter(|o| o.0 != id);
        self.focused = self.focused.filter(|o| o.0 != id);
    }

    /// The profiles the app uses: reads the new ones, and does what they ask.
    fn sync_profiles(&mut self) {
        for profile in WebProfile::all() {
            let key = key_of(&profile);
            if !self.profiles.contains_key(&key) {
                let Some(data) = data_dir() else { continue };
                let store = Store::new(data.join(&key).join("Extensions"));
                let new = Profile {
                    records: store.load(),
                    store,
                    profile: profile.clone(),
                };
                new.show();
                self.engine.open_profile(
                    &key,
                    new.records
                        .iter()
                        .map(|r| (r.clone(), new.store.folder(&r.id)))
                        .collect(),
                );
                self.profiles.insert(key.clone(), new);
            }
            for command in profile.take_commands() {
                self.command(&key, command);
            }
        }
        let installed = std::mem::take(&mut *self.installed.lock().unwrap_or_else(PoisonError::into_inner));
        for (key, result) in installed {
            self.installed(&key, result);
        }
    }

    fn command(&mut self, key: &str, command: ProfileCommand) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        match command {
            ProfileCommand::AddExtension(path) => {
                p.profile.update_info(|i| i.installing += 1);
                let (store, name, done) = (p.store.clone(), key.to_owned(), self.installed.clone());
                let work = move || {
                    let result = store.install(&path);
                    done.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((name, result));
                    veka_ui::run_on_main_thread(|| {});
                };
                if let Err(e) = std::thread::Builder::new()
                    .name("veka-extension".into())
                    .spawn(work)
                {
                    self.installed(key, Err(e.to_string()));
                }
            }
            ProfileCommand::EnableExtension(id, enabled) => {
                if let Some(r) = p.records.iter_mut().find(|r| r.id == id) {
                    r.enabled = enabled;
                    self.engine.enable_extension(key, r);
                }
                p.save();
                p.show();
            }
            ProfileCommand::RemoveExtension(id) => {
                if let Some(i) = p.records.iter().position(|r| r.id == id) {
                    let record = p.records.remove(i);
                    self.engine.remove_extension(key, &record);
                    p.store.delete(&id);
                }
                p.save();
                p.show();
            }
            ProfileCommand::ClearData => self.engine.clear(key),
        }
    }

    fn installed(&mut self, key: &str, result: Result<Record, String>) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        p.profile.update_info(|i| {
            i.installing = i.installing.saturating_sub(1);
            i.error = result.as_ref().err().cloned();
        });
        let Ok(mut record) = result else { return };
        // The same one again: an update.
        match p.records.iter_mut().find(|r| r.id == record.id) {
            Some(old) => {
                record.engine = old.engine.take();
                record.enabled = old.enabled;
                *old = record.clone();
            }
            None => p.records.push(record.clone()),
        }
        p.save();
        p.show();
        self.engine
            .add_extension(key, &record, p.store.folder(&record.id));
    }

    fn extension_answer(&mut self, key: &str, id: &str, result: Result<String, String>) {
        let Some(p) = self.profiles.get_mut(key) else {
            return;
        };
        let Some(r) = p.records.iter_mut().find(|r| r.id == id) else {
            return;
        };
        match result {
            Ok(engine) => (r.engine, r.error) = (Some(engine), None),
            Err(e) => r.error = Some(e),
        }
        p.save();
        p.show();
    }
}

impl Host {
    /// Shows, moves and hides the web pages as the windows do. `drawn`: the window whose frame was just drawn.
    pub(crate) fn sync_web(&mut self, ctx: &mut dyn PlatformContext, drawn: Option<WindowId>) {
        if self.web.is_none() && !veka_ui::web::uses_web() {
            return;
        }
        if let Some(w) = drawn.and_then(|id| self.windows.get_mut(&id)) {
            w.web = w.surface.web_pages();
        }
        // A window in memory (test driver) has no handle, and shows no page.
        let handle = |ctx: &dyn PlatformContext, id| ctx.window(id).window_handle().ok().map(|h| h.as_raw());
        let web = self.web.get_or_insert_with(Web::new);
        web.sync_profiles();
        for (&id, w) in &mut self.windows {
            if w.web.is_empty() || w.web_layer {
                continue;
            }
            let Some(handle) = handle(ctx, id) else { continue };
            w.web_layer = true;
            // The window is drawn over the pages from now on.
            if let Err(e) = web.engine.open_window(id, handle, &mut w.renderer) {
                eprintln!("Veka: this window cannot show web pages: {e}");
                web.engine.refuse_window(id, e);
            }
            ctx.window(id).request_redraw();
        }
        let windows: Vec<Window<'_>> = self
            .windows
            .iter()
            .filter(|(id, w)| !w.web.is_empty() && ctx.window(**id).is_visible())
            .map(|(&id, w)| Window {
                id,
                scale: ctx.window(id).scale(),
                pages: &w.web,
            })
            .collect();
        web.engine.sync(&windows);
        drop(windows);
        let focused = web.focused.map(|f| f.0);
        if let Some(w) = drawn
            .filter(|_| drawn == focused)
            .and_then(|id| self.windows.get(&id))
        {
            web.engine.set_shortcuts(shortcuts(&w.surface));
        }
        if !system::NEEDS_EVENTS {
            for (&id, w) in self.windows.iter().filter(|(_, w)| w.web_layer) {
                let over = web
                    .pointer
                    .get(&id)
                    .is_some_and(|&p| w.surface.web_page_at(p).is_some());
                web.engine.let_pointer_through(id, over);
            }
        }
        self.web_answers(ctx);
    }

    fn web_answers(&mut self, ctx: &mut dyn PlatformContext) {
        let Some(web) = &mut self.web else { return };
        let mut keys = Vec::new();
        for answer in web.engine.take_answers() {
            match answer {
                Answer::Extension { profile, id, result } => web.extension_answer(&profile, &id, result),
                Answer::Focus(page, true) => {
                    let window = self
                        .windows
                        .iter_mut()
                        .find(|(_, w)| w.web.iter().any(|p| p.page.id() == page));
                    if let Some((&id, w)) = window {
                        web.focused = Some((id, page));
                        w.surface.leave_focus();
                        web.engine.set_shortcuts(shortcuts(&w.surface));
                        if w.surface.needs_frame_now() {
                            ctx.window(id).request_redraw();
                        }
                    }
                }
                Answer::Focus(page, false) => web.focused = web.focused.filter(|f| f.1 != page),
                Answer::Key(key, modifiers) => keys.extend(web.focused.map(|f| (f.0, key, modifiers))),
            }
        }
        for (window, key, modifiers) in keys {
            for pressed in [true, false] {
                let event = InputEvent::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat: false,
                };
                self.input(ctx, window, event);
            }
        }
    }

    /// The pointer and the keyboard over the pages, where the engine does not take them itself. `true`: the
    /// event was for a page, the views do not see it.
    pub(crate) fn web_event(&mut self, ctx: &mut dyn PlatformContext, event: &PlatformEvent) -> bool {
        let Some(web) = &mut self.web else { return false };
        if let PlatformEvent::PointerMoved { window, position }
        | PlatformEvent::PointerButton { window, position, .. } = *event
        {
            web.pointer.insert(window, position);
        }
        if !system::NEEDS_EVENTS {
            return false;
        }
        match *event {
            PlatformEvent::PointerMoved { window, position } => {
                self.web_pointer(ctx, window, position, Mouse::Move)
            }
            PlatformEvent::PointerButton {
                window,
                position,
                button,
                pressed,
                ..
            } => self.web_pointer(ctx, window, position, Mouse::Button(button, pressed)),
            PlatformEvent::Scroll {
                window,
                position,
                delta,
                ..
            } => self.web_pointer(ctx, window, position, Mouse::Scroll(delta)),
            PlatformEvent::Magnify {
                window,
                position,
                delta,
                ..
            } => self.web_pointer(ctx, window, position, Mouse::Zoom(delta)),
            PlatformEvent::PointerLeft { window } => {
                if let Some(web) = &mut self.web {
                    web.point_at(window, None);
                }
                false
            }
            PlatformEvent::WindowMoved { window, .. } => {
                if let Some(web) = &mut self.web {
                    web.engine.window_moved(window);
                }
                false
            }
            // The system gives the keyboard back to the window: the page had it.
            PlatformEvent::WindowStateChanged { window, info } if info.active => {
                if let Some(web) = &mut self.web
                    && let Some((_, page)) = web.focused.filter(|f| f.0 == window)
                {
                    web.engine.focus(page);
                }
                false
            }
            _ => false,
        }
    }

    fn web_pointer(&mut self, ctx: &dyn PlatformContext, id: WindowId, at: Point, mouse: Mouse) -> bool {
        let (Some(web), Some(w)) = (&mut self.web, self.windows.get_mut(&id)) else {
            return false;
        };
        // A release the system kept for itself (it moved the window).
        if matches!(mouse, Mouse::Move) && !system::buttons_held() {
            (web.held, web.views_hold) = (None, 0);
        }
        let page = match web.held {
            Some((_, page, _)) => Some(page),
            None if web.views_hold > 0 || w.web.is_empty() => None,
            None => w.surface.web_page_at(at).map(|p| p.id()),
        };
        let pressed = matches!(mouse, Mouse::Button(_, true));
        if let Mouse::Button(..) = mouse {
            let count = match (&mut web.held, page) {
                (Some(held), _) => &mut held.2,
                (None, Some(page)) if pressed => &mut web.held.insert((id, page, 0)).2,
                _ => &mut web.views_hold,
            };
            *count = if pressed {
                *count + 1
            } else {
                count.saturating_sub(1)
            };
        }
        web.point_at(id, page);
        let Some(page) = page else {
            if pressed && web.focused.take().is_some() {
                web.engine.unfocus(id);
            }
            return false;
        };
        if pressed && web.focused != Some((id, page)) {
            web.focused = Some((id, page));
            web.engine.focus(page);
            web.engine.set_shortcuts(shortcuts(&w.surface));
            w.surface.leave_focus();
        }
        web.engine.mouse(page, mouse, at);
        web.held = web.held.filter(|h| h.2 > 0);
        // The views learn that the pointer is elsewhere.
        if matches!(mouse, Mouse::Move) {
            w.surface.handle(InputEvent::PointerMoved { position: at });
        }
        if w.surface.needs_frame_now() {
            ctx.window(id).request_redraw();
        }
        true
    }
}

impl Web {
    /// The pointer is over this page of the window.
    fn point_at(&mut self, window: WindowId, page: Option<u64>) {
        let now = page.map(|p| (window, p));
        if self.over == now || self.over.is_some_and(|o| now.is_none() && o.0 != window) {
            return;
        }
        if let Some((_, old)) = std::mem::replace(&mut self.over, now) {
            self.engine.mouse(old, Mouse::Leave, Point::ZERO);
        }
        self.engine.show_cursor_of(window, page);
    }
}

/// The shortcuts of the views the app may take from a page: not the plain keys, nor those that edit a text.
fn shortcuts(surface: &veka_ui::Surface) -> Vec<(Key, Modifiers)> {
    let of_the_app = |(key, modifiers): &(Key, Modifiers)| {
        let held = [Modifiers::COMMAND, Modifiers::CONTROL, Modifiers::ALT];
        let edits = *modifiers == Modifiers::COMMAND
            && matches!(key, Key::Character('a' | 'c' | 'v' | 'x' | 'y' | 'z'));
        !edits && (held.iter().any(|m| modifiers.contains(*m)) || matches!(key, Key::F(_)))
    };
    surface.shortcuts().into_iter().filter(of_the_app).collect()
}

/// Where a page lies in its window, in pixels: left, top, right, bottom.
#[cfg_attr(not(windows), allow(dead_code))]
fn pixels(rect: Rect, scale: f32) -> [i32; 4] {
    let px = |v: f32| (v * scale).round() as i32;
    [px(rect.x()), px(rect.y()), px(rect.max_x()), px(rect.max_y())]
}

/// The page failed before it could load.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn fail(page: &WebPage, why: &str) {
    page.update_info(|i| {
        i.error = Some(why.to_owned());
        i.is_loading = false;
        i.is_ready = false;
    });
}
