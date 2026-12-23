//! Veka Documentation: the guides, the Veka Guidelines, the reference of the views and modifiers and the wiki
//! of the open project, searchable, in a window of the app. Veka Editor shows it from its Help menu; any app
//! can.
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

mod guides;
mod pages;
mod quick_help;
mod search;
mod system;
mod wiki;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use veka::lang::Val;

pub use pages::{Link, Page, Section, WELCOME, WIKI, page, pages, resolve};
pub use quick_help::{QuickHelp, quick_help};
pub use search::search;
pub use wiki::{WIKI_DIR, WikiPage, delete_wiki_page, new_wiki_page, save_wiki_page, wiki_pages};

/// The id of the documentation window: `openWindow(id: "documentation")` in a `.vk`.
pub const WINDOW: &str = "documentation";

/// The interface of the window, and the translations of its own words.
const DOCUMENTATION_VK: &str = include_str!("documentation.vk");
const STRINGS: &str = include_str!("Localizable.vktrad");

/// The documentation window of an app. Cheap to clone: the clones are the same window.
#[derive(Clone)]
pub struct Documentation {
    program: veka::lang::Program,
    project: Rc<RefCell<Option<PathBuf>>>,
    request: Rc<system::Request>,
}

impl Default for Documentation {
    fn default() -> Self {
        Self::new()
    }
}

impl Documentation {
    /// The documentation, without a project.
    pub fn new() -> Self {
        match veka::ui::StringCatalog::parse(STRINGS) {
            Ok(catalog) => veka::ui::add_string_catalog_to("veka-docs", catalog),
            Err(e) => eprintln!("Veka Documentation's translations: {e}"),
        }
        let program = veka::lang::Program::new(DOCUMENTATION_VK);
        let project = Rc::new(RefCell::new(None));
        let request = Rc::new(system::Request {
            page: RefCell::new(String::new()),
            serial: Cell::new(0),
        });
        program.set_system(Rc::new(system::DocsSystem {
            project: project.clone(),
            request: request.clone(),
        }));
        Self {
            program,
            project,
            request,
        }
    }

    /// Shows the wiki of the project whose root is `root` (`None`: no project).
    pub fn set_project(&self, root: Option<&Path>) {
        let root = root.map(Path::to_path_buf);
        if *self.project.borrow() == root {
            return;
        }
        *self.project.borrow_mut() = root.clone();
        // The window is evaluated again.
        let shown = root.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        self.program.set_model(Val::from(shown));
    }

    /// Makes the window show the page `id` (`view/Button`); open it with `openWindow(id: "documentation")`.
    pub fn show(&self, id: &str) {
        *self.request.page.borrow_mut() = id.to_string();
        self.request.serial.set(self.request.serial.get() + 1);
        // The window is evaluated again.
        self.program.set_model(Val::Int(self.request.serial.get()));
    }

    /// The functions a host app gives its own `.vk`: `documentationProject(root)`, `showDocumentation(id)`
    /// and `docsQuickHelp(code, offset)`, which is `{ id, title, kind, summary, params }`, its `id` empty when
    /// the name there is not a view or a modifier. `None` for any other name.
    pub fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        Some(match (name, args) {
            ("documentationProject", [Val::Str(root)]) => {
                self.set_project((!root.is_empty()).then(|| Path::new(&**root)));
                Ok(Val::Unit)
            }
            ("showDocumentation", [Val::Str(id)]) => {
                self.show(id);
                Ok(Val::Unit)
            }
            ("docsQuickHelp", [Val::Str(code), Val::Int(offset)]) => {
                let help = quick_help(code, usize::try_from(*offset).unwrap_or(0));
                let text = |f: fn(&QuickHelp) -> &str| Val::from(help.as_ref().map_or("", f));
                Ok(Val::record([
                    ("id", text(|h| &h.id)),
                    ("title", text(|h| &h.title)),
                    ("kind", text(|h| h.kind)),
                    ("summary", text(|h| &h.summary)),
                    ("params", text(|h| &h.params)),
                ]))
            }
            ("documentationProject" | "showDocumentation" | "docsQuickHelp", _) => {
                Err(format!("`{name}`: wrong arguments"))
            }
            _ => return None,
        })
    }

    /// The `.vk` program of the window.
    pub fn program(&self) -> &veka::lang::Program {
        &self.program
    }

    /// Declares the window in `app`, without opening it: it opens with `openWindow(id: "documentation")`.
    pub fn install(&self, app: veka::App) -> veka::App {
        let program = self.program.clone();
        app.window_group(
            WINDOW,
            veka::Window::new("Veka Documentation")
                .size(veka::app::Size::new(1040.0, 720.0))
                .min_size(veka::app::Size::new(640.0, 420.0)),
            move || program.view("Documentation"),
        )
    }
}

/// Declares a documentation window without a project in `app`: [`Documentation::install`].
pub fn install(app: veka::App) -> veka::App {
    Documentation::new().install(app)
}
