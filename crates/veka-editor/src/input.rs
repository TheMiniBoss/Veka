//! Route Tab before TextEditor handles indentation. All other events go to the
//! standard Veka application, including Shift+Tab, paste and IME composition.
use std::{cell::Cell, rc::Rc};
use veka::lang::Program;
use veka_platform::{Key, Modifiers, Platform, PlatformApp, PlatformContext, PlatformEvent};
#[cfg(target_os = "macos")]
use veka_platform_macos::{self as native, MacPlatform as NativePlatform};
#[cfg(windows)]
use veka_platform_windows::{self as native, WindowsPlatform as NativePlatform};

struct Clipboard;
impl veka::ui::Clipboard for Clipboard {
    fn get(&self) -> Option<String> {
        native::clipboard_text()
    }
    fn set(&self, text: &str) {
        native::set_clipboard_text(text);
    }
}

pub(super) fn run(app: veka::app::App, program: &Program) -> Result<(), veka::app::AppError> {
    // App::run_on leaves these two native services to its caller.
    veka::ui::set_clipboard(Rc::new(Clipboard));
    veka::app::install_open_url();
    let ready = Rc::new(Cell::new(false));
    app.run_on(EditorPlatform(listen(program, ready.clone()), ready))
}

#[cfg(test)]
pub(super) fn completion_state(program: &Program) -> Rc<Cell<bool>> {
    listen(program, Rc::default())
}

fn listen(program: &Program, ready: Rc<Cell<bool>>) -> Rc<Cell<bool>> {
    let active = Rc::new(Cell::new(false));
    let state = active.clone();
    program.on_event(move |view, event, value| {
        if view == "Startup" && event == "finished" {
            ready.set(true);
        } else if view == crate::EDITOR_VIEW && event == "completionActive" {
            state.set(value.as_bool() == Some(true));
        }
    });
    active
}

struct EditorPlatform(Rc<Cell<bool>>, Rc<Cell<bool>>);
impl Platform for EditorPlatform {
    fn run(self, app: Box<dyn PlatformApp>) -> veka_platform::Result<()> {
        NativePlatform::new().run(Box::new(EditorEvents {
            app,
            active: self.0,
            ready: self.1,
            splash: None,
            launched: false,
        }))
    }
}

struct EditorEvents {
    app: Box<dyn PlatformApp>,
    active: Rc<Cell<bool>>,
    ready: Rc<Cell<bool>>,
    splash: Option<veka_platform::WindowId>,
    launched: bool,
}

fn float_splash(window: &dyn veka_platform::PlatformWindow) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    #[cfg(windows)]
    if let raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw() {
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
        // SAFETY: Veka owns this live window on the current UI thread.
        unsafe {
            let _ = SetWindowPos(
                HWND(win.hwnd.get() as _),
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }
    #[cfg(target_os = "macos")]
    if let raw_window_handle::RawWindowHandle::AppKit(mac) = handle.as_raw() {
        // SAFETY: the handle borrows Veka's NSView on the AppKit thread.
        let view = unsafe { mac.ns_view.cast::<objc2_app_kit::NSView>().as_ref() };
        if let Some(window) = view.window() {
            window.setLevel(objc2_app_kit::NSFloatingWindowLevel);
        }
    }
}

impl PlatformApp for EditorEvents {
    fn event(&mut self, ctx: &mut dyn PlatformContext, mut event: PlatformEvent) {
        if !self.launched
            && self.splash.is_none()
            && let PlatformEvent::RedrawRequested { window } = &event
        {
            float_splash(ctx.window(*window));
            self.splash = Some(*window);
        }
        if !self.launched
            && matches!(
                event,
                PlatformEvent::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            )
        {
            self.ready.set(true);
        }
        if let PlatformEvent::Key {
            key,
            modifiers,
            pressed: true,
            repeat: false,
            ..
        } = &mut event
        {
            route_tab(key, modifiers, self.active.get());
        }
        self.app.event(ctx, event);
        if !self.launched
            && self.ready.get()
            && let Some(window) = self.splash.take()
        {
            self.launched = true;
            // Veka drains window requests after input. End the splash's pointer
            // tracking and open the editor before closing the last live window.
            veka::ui::window::open_window("Editor");
            self.app.event(ctx, PlatformEvent::PointerLeft { window });
            self.app.event(ctx, PlatformEvent::CloseRequested { window });
        }
    }
}

pub(super) fn route_tab(key: &mut Key, modifiers: &mut Modifiers, active: bool) {
    if active && *key == Key::Tab && modifiers.is_empty() {
        // Use the very same menu command as Ctrl/Command+J.
        *key = Key::Character('j');
        *modifiers = Modifiers::COMMAND;
    }
}

#[test]
fn indentation_keys_are_preserved_outside_completion() {
    for (active, original) in [(false, Modifiers::NONE), (true, Modifiers::SHIFT)] {
        let (mut key, mut modifiers) = (Key::Tab, original);
        route_tab(&mut key, &mut modifiers, active);
        assert_eq!((key, modifiers), (Key::Tab, original));
    }
}
