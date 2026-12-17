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
    app.run_on(EditorPlatform(completion_state(program)))
}

pub(super) fn completion_state(program: &Program) -> Rc<Cell<bool>> {
    let active = Rc::new(Cell::new(false));
    let state = active.clone();
    program.on_event(move |view, event, value| {
        if view == crate::EDITOR_VIEW && event == "completionActive" {
            state.set(value.as_bool() == Some(true));
        }
    });
    active
}

struct EditorPlatform(Rc<Cell<bool>>);
impl Platform for EditorPlatform {
    fn run(self, app: Box<dyn PlatformApp>) -> veka_platform::Result<()> {
        NativePlatform::new().run(Box::new(EditorEvents { app, active: self.0 }))
    }
}

struct EditorEvents {
    app: Box<dyn PlatformApp>,
    active: Rc<Cell<bool>>,
}

impl PlatformApp for EditorEvents {
    fn event(&mut self, ctx: &mut dyn PlatformContext, mut event: PlatformEvent) {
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
