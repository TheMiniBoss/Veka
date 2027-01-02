//! Veka Editor: the editor `apps/editor/editor.vk`, embedded in a standalone executable.
//!
//! - Windows: `VekaEditor.exe`, without a console, with its icon; a double-clicked `.veka` comes as an
//!   argument.
//! - macOS: `VekaEditor.app` (`cargo xtask bundle`); the Finder sends the `.veka` as an event.
//!
//! In both cases, the `.vk` reads the files to open with `launchFiles()`.
//!
//! During development, `cargo run -p veka-run -- apps/editor/editor.vk --size 1280x780` keeps hot reload.

mod assistance;
pub mod hub;
#[cfg(any(windows, target_os = "macos", test))]
mod input;
#[cfg(any(windows, target_os = "macos"))]
mod keys;
pub mod launch;
pub mod library;
pub mod player;
pub mod symbols;
pub mod update;

/// Lets plugins build views (`VekaApi`): called first by `VekaEditor`, `VekaPlayer` and `veka`.
pub use veka_c::install_plugin_views;

use std::ffi::OsString;
use std::path::PathBuf;

/// The source of the editor, compiled into the executable.
pub const EDITOR_VK: &str = include_str!("../../../apps/editor/editor.vk");

/// The translations of the editor's interface (`veka strings apps/editor` lists its texts).
pub const EDITOR_STRINGS: &str = include_str!("../../../apps/editor/Localizable.vktrad");

/// Loads the editor's translations in the table `editor` (`.stringTable("editor")` in `editor.vk`), apart from
/// those of the apps it previews.
pub fn load_strings() {
    veka_symbols_view::load_strings();
    match veka::ui::StringCatalog::parse(EDITOR_STRINGS) {
        Ok(c) => veka::ui::add_string_catalog_to("editor", c),
        Err(e) => eprintln!("Veka Editor's translations: {e}"),
    }
}
/// The scene of Veka's opening, for the window of Veka Setup.
pub const AURORA_VK: &str = include_str!("../../../apps/hub/aurora.vk");
/// The editor's window while it opens, around [`EDITOR_VIEW`].
pub const LOADING_VK: &str = include_str!("../../../apps/editor/loading.vk");
/// The view of [`LOADING_VK`] the window shows.
pub const LAUNCH_VIEW: &str = "Launch";

/// A window that Veka paints whole, with the corners and the shadow of the system. Opaque, so that it is seen
/// before its first frame.
pub fn floating_window(title: &str, width: f32, height: f32) -> veka::app::Window {
    use veka::app::{Chrome, Size, Window};
    let window = Window::new(title)
        .size(Size::new(width, height))
        .resizable(false)
        .resize_margin(0.)
        .chrome(Chrome::custom());
    #[cfg(windows)]
    {
        use windows::Win32::UI::{
            HiDpi::GetDpiForSystem,
            WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
        };
        // SAFETY: these queries have no pointer arguments. Both use the caller's DPI context.
        let (w, h) = unsafe {
            let scale = GetDpiForSystem().max(96) as f32 / 96.;
            (
                GetSystemMetrics(SM_CXSCREEN) as f32 / scale,
                GetSystemMetrics(SM_CYSCREEN) as f32 / scale,
            )
        };
        window.position(veka::prelude::Point::new((w - width) * 0.5, (h - height) * 0.5))
    }
    #[cfg(not(windows))]
    window
}

/// Keep the artwork in the executable, independent of the working directory.
pub fn launch_art(name: &str, args: &[veka::lang::Val]) -> Option<Result<veka::lang::Val, String>> {
    use veka::lang::Val;
    if name != "loadImage" || !matches!(args, [Val::Str(path)] if path.as_ref() == "veka:mark") {
        return None;
    }
    static MARK: std::sync::OnceLock<Result<veka::graphics::Image, String>> = std::sync::OnceLock::new();
    Some(
        MARK.get_or_init(|| {
            veka::graphics::Image::decode(include_bytes!("../../../site/assets/img/mark-color.png"))
        })
        .clone()
        .map(Val::Image),
    )
}

/// The root view of the editor.
pub const EDITOR_VIEW: &str = "App";
/// The view inside it that is the editor (`App` puts it in the language picked, see `editor.vk`): its events
/// come from there.
pub const EDITOR_BODY: &str = "Editor";

/// The title of the window.
pub const TITLE: &str = "Veka Editor";

/// The size of the window at launch.
pub const SIZE: (f32, f32) = (1280.0, 780.0);

/// The smallest window: the three panes at their minimum width (sources 190, code 260, preview 270)
/// and the top bar, whose buttons that no longer fit go into its « … » menu. Narrower, the panes
/// would be cut on both sides.
pub const MIN_SIZE: (f32, f32) = (760.0, 480.0);

/// The files to open among the arguments: options are ignored (`-psn_…` that macOS used to add, `--…`), the
/// rest is a path.
pub fn launch_args(args: impl IntoIterator<Item = OsString>) -> Vec<PathBuf> {
    args.into_iter()
        .filter(|a| !a.to_string_lossy().starts_with('-'))
        .map(PathBuf::from)
        .collect()
}

/// Opens the editor (for `VekaEditor` and `veka editor`), with automatic updates: checked at launch,
/// the views are re-evaluated when the update state changes. Installed by Veka, it leaves updates to it.
pub fn run(files: Vec<PathBuf>) -> Result<(), veka::app::AppError> {
    use veka::prelude::*;
    let data = veka_install::data_dir();
    let exe = std::env::current_exe().ok();
    let managed = matches!((&data, &exe), (Some(d), Some(e)) if hub::installed_by_veka(d, e));
    // Without a project, Veka is where one is chosen. Windows only: on macOS the project arrives after
    // the launch. `veka editor` (the command) still opens the editor.
    if cfg!(windows)
        && managed
        && files.is_empty()
        && exe
            .as_deref()
            .is_some_and(|e| e.file_stem().is_some_and(|n| n == "VekaEditor"))
        && data.as_deref().is_some_and(|d| hub::open_hub(d).is_ok())
    {
        return Ok(());
    }
    veka::app::warm_up(false);
    // The plugins run in the editor: they register their panels.
    veka::app::plugins::set_editor(true);
    let library = std::rc::Rc::new(library::Library::new());
    let launch = launch::Launch::new(&files);
    load_strings();
    // Help > Veka Documentation opens the window that `veka-docs` declares.
    let documentation = veka_docs::Documentation::new();
    let app = documentation.install(
        App::new()
            .hot_reload(false)
            .system_services(false)
            .launch_files(files),
    );
    let refresher = app.refresher();
    let (step, plugins, shown) = (launch.clone(), library.clone(), app.refresher());
    let app = app.while_launching(move || {
        let more = step.advance(&plugins);
        shown.refresh();
        more
    });
    let mut updater = update::Updater::new(move || refresher.refresh());
    if let Some(data) = data.clone().filter(|_| managed) {
        updater = updater.with_hub(move || {
            if let Err(e) = hub::open_hub(&data) {
                eprintln!("Veka Editor: {e}");
            }
        });
    }
    let mut app = app.host_system(std::rc::Rc::new(EditorSystem {
        assistance: Default::default(),
        launch,
        updater: updater.clone(),
        library,
        data,
        documentation,
    }));
    updater.check();
    veka::foundation::startup::mark("update check started");
    let window = Window::new(TITLE)
        .size(Size::new(SIZE.0, SIZE.1))
        .min_size(Size::new(MIN_SIZE.0, MIN_SIZE.1));
    // The editor draws its own title area, as Xcode does: the sidebar runs to the top of the window.
    #[cfg(any(windows, target_os = "macos"))]
    let window = window
        .chrome(veka::app::Chrome::Hidden)
        .window_buttons(Point::new(20.0, 21.0));
    let source = [LOADING_VK, EDITOR_VK].join("\n");
    let program = app.window_vk_source(window, &source, LAUNCH_VIEW);
    veka::foundation::startup::mark("editor.vk read");
    program.set_model(veka::lang::Val::from(std::env::consts::OS));
    #[cfg(any(windows, target_os = "macos"))]
    return keys::run(app, &program);
    #[cfg(not(any(windows, target_os = "macos")))]
    app.run()
}

/// The editor's own system functions: updates, then the Library.
struct EditorSystem {
    launch: launch::Launch,
    assistance: assistance::Assistance,
    updater: update::Updater,
    library: std::rc::Rc<library::Library>,
    /// Veka's data folder.
    data: Option<PathBuf>,
    documentation: veka_docs::Documentation,
}

impl veka::lang::System for EditorSystem {
    fn call(&self, name: &str, args: &[veka::lang::Val]) -> Option<Result<veka::lang::Val, String>> {
        if let Some(result) = launch_art(name, args) {
            return Some(result);
        }
        if name == "editorLaunch" {
            return Some(Ok(self.launch.state()));
        }
        if name == "designCheck" {
            return Some(self.assistance.check(args));
        }
        if let Some(result) = self.documentation.call(name, args) {
            return Some(result);
        }
        if let Some(result) = symbols::editor_call(name, args) {
            return Some(result);
        }
        if let Some(result) = self
            .data
            .as_deref()
            .and_then(|d| hub::project_call(d, name, args))
        {
            return Some(result);
        }
        self.updater
            .call(name, args)
            .or_else(|| self.library.call(name, args))
    }

    fn view_in(
        &self,
        name: &str,
        _args: &[(Option<String>, veka::lang::Val)],
        _children: Vec<veka::ui::Element>,
        _source_dir: Option<&std::path::Path>,
    ) -> Option<Result<veka::ui::Element, String>> {
        symbols::editor_view(name)
    }
}
