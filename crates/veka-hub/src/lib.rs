//! Veka, the hub: the recent projects, and what Veka installs side by side (Veka Editor, the veka command,
//! the C and C++ SDK). Its interface is `apps/hub/hub.vk`.
//!
//! `Veka project.veka` (a double-click on a project) opens it in its editor without showing Veka.

use std::path::PathBuf;
use std::rc::Rc;

use veka::app::{App, AppError, Window};
use veka::lang::Val;
use veka::prelude::{Color, Size};

mod hub;
mod library;
pub use hub::{Check, Hub, Launcher, launch_editor};
pub use library::{Fetcher, INDEX_URL, Library};

pub const HUB_VK: &str = include_str!("../../../apps/hub/hub.vk");
/// The opening that plays over the window at launch ([`LAUNCH_VIEW`]), and its scene.
pub const OPENING_VK: &str = include_str!("../../../apps/hub/opening.vk");
pub const AURORA_VK: &str = include_str!("../../../apps/hub/aurora.vk");
/// Its background, for the window until the first frame.
const OPENING_COLOR: u32 = 0x0C1736;
pub const LAUNCH_VIEW: &str = "Launch";
/// The translations of its interface (`veka strings apps/hub` lists its texts).
pub const STRINGS: &str = include_str!("../../../apps/hub/Localizable.vktrad");
pub const HUB_VIEW: &str = "App";

pub const TITLE: &str = "Veka";
/// The size of the window at launch, and the smallest one.
pub const SIZE: (f32, f32) = (1040.0, 680.0);
pub const MIN_SIZE: (f32, f32) = (760.0, 480.0);

/// What `hub.vk` starts with: the page shown, why a project given to Veka didn't open (or `""`), and the
/// package a link asks to show (or `""`). The opening plays when there is neither a problem nor a link: they
/// are to be seen at once.
pub fn model(page: &str, problem: &str, package: &str) -> Val {
    Val::record([
        ("page", Val::from(page)),
        ("problem", Val::from(problem)),
        ("package", Val::from(package)),
        ("opening", Val::Bool(problem.is_empty() && page != "library")),
    ])
}

/// The package of a `veka://library/<author>/<name>` link (`""` for `veka://library`); `None` for anything
/// else.
pub fn linked_package(link: &str) -> Option<String> {
    let rest = link.strip_prefix("veka://library")?.trim_end_matches('/');
    let Some(id) = rest.strip_prefix('/') else {
        return rest.is_empty().then(String::new);
    };
    veka_project::addon::valid_id(id).then(|| id.to_string())
}

/// The editor built next to this program, in a development build.
fn dev_editor() -> Option<PathBuf> {
    if veka_install::releases::Version::current().is_some() {
        return None;
    }
    let name = if cfg!(windows) {
        "VekaEditor.exe"
    } else {
        "VekaEditor"
    };
    Some(std::env::current_exe().ok()?.parent()?.join(name)).filter(|p| p.is_file())
}

/// Opens the given projects in their editor, or shows Veka.
pub fn run(files: Vec<PathBuf>) -> Result<(), AppError> {
    let data = veka_install::data_dir().unwrap_or_else(|| std::env::temp_dir().join("Veka"));
    // The editor comes back here for updates.
    if veka_install::releases::Version::current().is_some()
        && let Ok(program) = std::env::current_exe()
    {
        let _ = veka_install::record_hub(&data, &program);
    }
    let app = App::new()
        .hot_reload(false)
        .strings_source(STRINGS)
        .launch_files(files.clone());
    let refresher = app.refresher();
    let hub = Hub::new(data, move || refresher.refresh()).with_dev_editor(dev_editor());
    let taking_over = hub.take_over();
    let mut problem = String::new();
    // A `veka://` link from the website opens the Library, on the package it names. A link launch
    // carries nothing else: no other argument is opened with it. Otherwise the arguments are projects.
    let link = files
        .iter()
        .find_map(|f| f.to_str().filter(|f| f.starts_with("veka:")));
    if link.is_none() {
        for file in &files {
            if let Err(e) = hub.open(file, "") {
                problem = e;
            }
        }
        if !files.is_empty() && problem.is_empty() {
            // The editor is open: what an older Veka left is finished before quitting.
            let _ = taking_over.join();
            return Ok(());
        }
    }
    let first = hub.nothing_installed();
    hub.check();
    hub.library().refresh();
    let mut app = app.host_system(Rc::new(hub));
    // With nothing installed, or no editor for the project asked, the Installs page is where to go.
    let page = if link.is_some() {
        "library"
    } else if problem == hub::NO_EDITOR || first {
        "installs"
    } else {
        "projects"
    };
    let package = link.and_then(linked_package).unwrap_or_default();
    let model = model(page, &problem, &package);
    let window = Window::new(TITLE)
        .size(Size::new(SIZE.0, SIZE.1))
        .min_size(Size::new(MIN_SIZE.0, MIN_SIZE.1));
    // Dark from the start, not white and then dark.
    let window = if model.get("opening") == Some(Val::Bool(true)) {
        window.first_color(Color::hex(OPENING_COLOR))
    } else {
        window
    };
    let source = [AURORA_VK, OPENING_VK, HUB_VK].join("\n");
    let program = app.window_vk_source(window, &source, LAUNCH_VIEW);
    program.set_model(model);
    app.run()
}
