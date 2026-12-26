//! The editor's platform: the system's, with the keys of the suggestion list routed before the views.
use crate::input::{Completion, completion_state, repeats, route_tab};
use std::{cell::Cell, rc::Rc};
use veka::lang::Program;
use veka_platform::{Platform, PlatformApp, PlatformContext, PlatformEvent};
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

/// Runs `app`, whose window shows `editor`.
pub fn run(app: veka::app::App, editor: &Program) -> Result<(), veka::app::AppError> {
    // App::run_on leaves these native services to its caller.
    veka::ui::set_clipboard(Rc::new(Clipboard));
    veka::app::install_open_url();
    app.run_on(EditorPlatform(completion_state(editor)))
}

struct EditorPlatform(Rc<Cell<Completion>>);

impl Platform for EditorPlatform {
    fn run(self, app: Box<dyn PlatformApp>) -> veka_platform::Result<()> {
        NativePlatform::new().run(Box::new(Keys { app, active: self.0 }))
    }
}

struct Keys {
    app: Box<dyn PlatformApp>,
    active: Rc<Cell<Completion>>,
}

impl PlatformApp for Keys {
    fn event(&mut self, ctx: &mut dyn PlatformContext, mut event: PlatformEvent) {
        if let PlatformEvent::Key {
            key,
            modifiers,
            pressed: true,
            repeat,
            ..
        } = &mut event
            && (!*repeat || repeats(*key))
        {
            route_tab(key, modifiers, self.active.get());
        }
        self.app.event(ctx, event);
    }
}
