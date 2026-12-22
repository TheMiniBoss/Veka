//! Veka Documentation: the Veka Guidelines and the reference of the views and modifiers, searchable, in a
//! window of the app. Veka Editor shows it from its Help menu; any app can.
//!
//! ```no_run
//! use veka::prelude::*;
//!
//! fn home() -> impl View {
//!     Button("Documentation", || veka::ui::window::open_window(veka_docs::WINDOW))
//! }
//!
//! veka_docs::install(App::new().window("Home", home)).run().unwrap();
//! ```

mod pages;
mod search;
mod system;

use std::rc::Rc;

pub use pages::{Link, Page, Section, WELCOME, page, pages, resolve};
pub use search::search;

/// The id of the documentation window: `openWindow(id: "documentation")` in a `.vk`.
pub const WINDOW: &str = "documentation";

/// The interface of the window.
const DOCUMENTATION_VK: &str = include_str!("documentation.vk");

/// Declares the documentation window in `app`, without opening it: it opens with
/// `openWindow(id: "documentation")`.
pub fn install(app: veka::App) -> veka::App {
    let program = program();
    app.window_group(
        WINDOW,
        veka::Window::new("Veka Documentation")
            .size(veka::app::Size::new(1040.0, 720.0))
            .min_size(veka::app::Size::new(640.0, 420.0)),
        move || program.view("Documentation"),
    )
}

/// The `.vk` program of the window, with its functions.
pub fn program() -> veka::lang::Program {
    let program = veka::lang::Program::new(DOCUMENTATION_VK);
    program.set_system(Rc::new(system::DocsSystem));
    program
}
