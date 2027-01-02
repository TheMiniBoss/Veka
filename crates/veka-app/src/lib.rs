//! # Veka App
//!
//! The "native window" host: it connects the OS platform → one [`Surface`] per window → the wgpu renderer. It
//! draws only when the surface asks for it: nothing at rest.
//!
//! ```no_run
//! use veka_app::App;
//! use veka_ui::prelude::*;
//!
//! fn bonjour() -> impl View {
//!     Text("Bonjour Veka")
//! }
//!
//! App::new().window("Bonjour", bonjour).run().unwrap();
//! ```
//!
//! A window can also come from a `.vk` file: [`App::window_vk`]. In debug, the file is read again as soon as
//! it changes (see [`App::hot_reload`]); an error shows in a banner, and the former version stays on screen.
//!
//! With `VEKA_EXIT_AFTER_FIRST_FRAME=1`, the app closes after its first frame (CI). With
//! `VEKA_DRIVE=<folder>`, a development build takes test commands (`cargo xtask drive`, see
//! `Docs/TEST_DRIVER.md`). With `VEKA_STATS=1`, each window prints every second (on the error output) its
//! number of frames and the mean and maximum time of a frame: interface (evaluating the views, layout, draw
//! list), then rendering and presentation (waiting for the screen included).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

pub mod host;
pub mod plugins;

use veka_foundation::startup;

mod capture;
mod documents;
#[cfg(debug_assertions)]
mod drive;
mod handles;
mod image_renderer;
mod monospace;
mod output;
mod places;
mod popups;
mod status;
mod system_fonts;
#[cfg(any(windows, target_os = "macos"))]
mod video;
mod web;
pub use documents::BytesDocument;
use documents::{DocKind, DocRequest};
pub use image_renderer::{ImageRenderer, PaperSize, PrintOptions, print};
pub use monospace::install_monospace_font;
pub use system_fonts::install_system_fonts;
use veka_lang::Diagnostic;
pub use veka_lang::{Program, Val};

use veka_platform::{
    DragData, DropOffer, Ime, MouseButton, Platform, PlatformApp, PlatformContext, PlatformError,
    PlatformEvent, Point, Rect, WindowId,
};
use veka_render::{FrameInfo, RenderError};
use veka_render_wgpu::SurfaceOptions;
use veka_ui::window::WindowRequest;
use veka_ui::{
    Axis, BackdropQuality, Color, Document, Element, FileDocument, Font, InputEvent, PointerButton, State,
    Surface, TextInput, View, WindowAction, WindowInfo, component, views,
};
use veka_ui::{ExternalDrag, views::DragItem, views::Payload};

pub use handles::{window_gpu, window_handle};
pub use raw_window_handle::RawWindowHandle;
pub use veka_platform::{ActivationPolicy, Chrome, Screen, Size, SystemBackdrop, WindowDesc, WindowLevel};
pub use veka_render_wgpu::{HostFormat, live::LiveImage};
pub use veka_ui::window::screens;

/// The settings of a window: `Window::new("Title").size(…).chrome(Chrome::custom())`.
pub type Window = WindowDesc;

/// An error at the launch of the app.
#[derive(Debug)]
pub enum AppError {
    Platform(PlatformError),
    Render(RenderError),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::Platform(e) => write!(f, "{e}"),
            AppError::Render(e) => write!(f, "rendering: {e}"),
        }
    }
}

impl std::error::Error for AppError {}

/// A Veka app: one or several windows, each with its root view.
pub struct App {
    windows: Vec<(WindowDesc, Element)>,
    groups: Vec<Group>,
    files: Vec<VkFile>,
    /// All the `.vk` programs (files and embedded sources), read again when `launchFiles()` changes.
    programs: Vec<Program>,
    launch_files: veka_system::LaunchFiles,
    /// The host app's own system functions and views (`App::host_system`), tried before the file
    /// functions and the plugins' views.
    host_system: Option<Rc<dyn veka_lang::System>>,
    refresher: Refresher,
    hot_reload: bool,
    backdrop_quality: BackdropQuality,
    control_tuning: veka_ui::ControlTuning,
    vibrance: veka_ui::Vibrance,
    /// The rules Veka Design Check skips (`App::design_allow`); `None`: the check is off.
    design: Option<Vec<String>>,
    /// The id of the app (`App::app_id`), which names the folder of its settings.
    app_id: Option<String>,
    locale: Option<String>,
    extra: Option<status::ExtraSpec>,
    /// `App::activation_policy`.
    activation: ActivationPolicy,
    /// The kinds of documents of `document_group`.
    doc_kinds: Vec<Rc<dyn DocKind>>,
    /// [`App::drivable`].
    drivable: bool,
    /// [`App::while_launching`].
    launching: Option<LaunchStep>,
    /// [`App::on_screens_change`].
    on_screens_change: Vec<ScreensChange>,
    /// [`App::restore_windows`].
    restore_windows: bool,
}

/// What [`App::on_screens_change`] calls.
type ScreensChange = Box<dyn Fn(&[Screen])>;

/// What [`App::while_launching`] calls after a frame.
type LaunchStep = Box<dyn FnMut() -> bool>;

/// Re-evaluates the `.vk` views from any thread: background work (network, computation) changed what
/// the host's system functions return. See [`App::refresher`].
#[derive(Clone, Default)]
pub struct Refresher {
    requested: Arc<AtomicBool>,
    waker: Arc<Mutex<Option<veka_platform::Waker>>>,
}

impl Refresher {
    /// Requests a re-evaluation of the views (coalesced with other requests). Before the windows are
    /// open, it happens as soon as they are.
    pub fn refresh(&self) {
        self.requested.store(true, Ordering::Release);
        let waker = self.waker.lock().ok().and_then(|w| w.clone());
        if let Some(wake) = waker {
            wake();
        }
    }

    fn take(&self) -> bool {
        self.requested.swap(false, Ordering::AcqRel)
    }
}

impl std::fmt::Debug for Refresher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Refresher").finish_non_exhaustive()
    }
}

impl Default for App {
    fn default() -> Self {
        // Known before `run`, to place the windows of the launch.
        if veka_ui::window::screens().is_empty() {
            veka_ui::window::set_screens(system_screens());
        }
        Self {
            windows: Vec::new(),
            groups: Vec::new(),
            files: Vec::new(),
            programs: Vec::new(),
            launch_files: Rc::default(),
            host_system: None,
            refresher: Refresher::default(),
            hot_reload: cfg!(debug_assertions),
            backdrop_quality: BackdropQuality::High,
            control_tuning: veka_ui::ControlTuning::default(),
            vibrance: veka_ui::Vibrance::Balanced,
            design: design_check_default(),
            app_id: None,
            locale: None,
            extra: None,
            activation: ActivationPolicy::Regular,
            doc_kinds: Vec::new(),
            drivable: true,
            launching: None,
            on_screens_change: Vec::new(),
            restore_windows: true,
        }
    }
}

/// The screens, asked of the system without a loop.
fn system_screens() -> Vec<Screen> {
    #[cfg(windows)]
    return veka_platform_windows::screens();
    #[cfg(target_os = "macos")]
    return veka_platform_macos::screens();
    #[cfg(all(debug_assertions, not(any(windows, target_os = "macos"))))]
    if drive::folder().is_some() {
        return drive::headless::screens();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Vec::new()
}

/// On in debug builds, off in release; `VEKA_DESIGN_CHECK=0` turns it off, `=1` on.
fn design_check_default() -> Option<Vec<String>> {
    let on = match std::env::var("VEKA_DESIGN_CHECK") {
        Ok(v) => v != "0",
        Err(_) => cfg!(debug_assertions),
    };
    on.then(Vec::new)
}

/// Veka Design Check on the views shown: each warning printed once, at most every two seconds a window.
struct DesignCheck {
    allow: Vec<String>,
    seen: std::collections::HashSet<veka_ui::DesignWarning>,
    last: HashMap<WindowId, std::time::Instant>,
}

impl DesignCheck {
    fn run(&mut self, window: WindowId, title: &str, surface: &Surface) {
        let now = std::time::Instant::now();
        if self
            .last
            .get(&window)
            .is_some_and(|t| now.duration_since(*t) < std::time::Duration::from_secs(2))
        {
            return;
        }
        self.last.insert(window, now);
        for w in surface.design_check(&self.allow) {
            if self.seen.insert(w.clone()) {
                eprintln!("warning[{}]: {} (window “{title}”)", w.rule, w.message);
                if self.seen.len() == 1 {
                    eprintln!(
                        "  Veka Design Check, debug builds only: see Docs/guidelines; skip a rule with \
                         App::design_allow([\"{}\"]), or all with VEKA_DESIGN_CHECK=0",
                        w.rule
                    );
                }
            }
        }
    }
}

/// A window declared by its name, opened by [`open_window`](veka_ui::window::open_window).
struct Group {
    id: String,
    desc: WindowDesc,
    view: Rc<dyn Fn() -> Element>,
}

/// A `.vk` file on screen: its program, and what redraws its error banner.
struct VkFile {
    path: PathBuf,
    /// Where its imports are read (its folder, its project's add-ons).
    imports: veka_project::AddonLoader,
    program: Program,
    banner: Banner,
    /// The file and its imports, read by the watching thread.
    paths: SharedPaths,
}

/// Paths shared with the watching thread.
type SharedPaths = Arc<Mutex<Vec<PathBuf>>>;

impl VkFile {
    fn update_paths(&self) {
        let mut all = vec![self.path.clone()];
        all.extend(
            self.program
                .imports()
                .into_iter()
                .filter_map(|i| self.imports.file(&i).ok()),
        );
        if let Ok(mut p) = self.paths.lock() {
            *p = all;
        }
    }
}

/// The errors to show over a `.vk` view.
#[derive(Clone, Default)]
struct Banner {
    errors: Rc<RefCell<Vec<String>>>,
    /// The state of the banner, known after its first evaluation.
    state: Rc<Cell<Option<State<u32>>>>,
}

impl Banner {
    /// `true` when what it shows changed.
    fn set(&self, errors: Vec<String>) -> bool {
        if *self.errors.borrow() == errors {
            return false;
        }
        for e in &errors {
            if !self.errors.borrow().contains(e) {
                eprintln!("Veka .vk: {e}");
            }
        }
        *self.errors.borrow_mut() = errors;
        if let Some(s) = self.state.get()
            && s.is_alive()
        {
            s.update(|g| *g += 1);
        }
        true
    }

    /// Adds the errors it does not show yet, keeping the others: each frame reports only its own (a
    /// shader's at every frame, one of its `args:` when the view is built), and showing just those would
    /// build the view again at every frame. `true` when one was added.
    fn add(&self, errors: &[String]) -> bool {
        let mut all = self.errors.borrow().clone();
        let before = all.len();
        for e in errors {
            if !all.contains(e) {
                all.push(e.clone());
            }
        }
        all.len() != before && self.set(all)
    }

    /// The view, with the banner on top when there are errors. The tree keeps the same shape with or without
    /// the banner: the view (and its states) is not created again.
    fn wrap(&self, content: impl Fn() -> Element + 'static) -> Element {
        let banner = self.clone();
        component(move || {
            let generation = State::new(0u32);
            banner.state.set(Some(generation));
            let _ = generation.get();
            let errors = banner.errors.borrow();
            let overlay = if errors.is_empty() {
                Vec::new()
            } else {
                let lines: Vec<Element> = errors
                    .iter()
                    .take(5)
                    .map(|e| {
                        views::Text(e.clone())
                            .font(Font::Footnote)
                            .foreground(Color::White)
                    })
                    .collect();
                // A band across the whole width: the text on the left, a `Spacer` on the right.
                let texte = views::stack(Axis::Vertical, Some(4.0), lines);
                let bandeau = views::stack(Axis::Horizontal, Some(0.0), vec![texte, views::Spacer()])
                    .padding(12)
                    .background(Color::Red);
                vec![bandeau, views::Spacer()]
            };
            views::stack(
                Axis::Depth,
                None,
                vec![content(), views::stack(Axis::Vertical, Some(0.0), overlay)],
            )
        })
    }
}

/// The id of the window of [`App::settings`].
pub const SETTINGS_WINDOW: &str = "settings";

/// The name of the `.vk` window that is the app's Settings window: `window Settings { … }`, as the
/// `Settings` scene of SwiftUI. Veka adds the Settings… command (Command or Ctrl and comma) to every
/// window and opens or brings forward this one.
pub const VK_SETTINGS_WINDOW: &str = "Settings";

/// The size of a Settings window that gives none.
const SETTINGS_SIZE: Size = Size::new(560.0, 420.0);

/// The « Settings… » command that opens the window of [`App::settings`].
fn settings_command() -> Element {
    use veka_ui::views::{Button, CommandGroup, CommandGroupPlacement, CommandGroupPosition};
    CommandGroup(
        CommandGroupPosition::Replacing,
        CommandGroupPlacement::AppSettings,
        vec![
            Button("Settings…", || veka_ui::window::open_window(SETTINGS_WINDOW)).keyboard_shortcut(
                veka_foundation::Key::Character(','),
                veka_foundation::Modifiers::COMMAND,
            ),
        ],
    )
}

/// The settings of a `window` of the `.vk`: `title:`, `width:`, `height:`, `minWidth:`, `minHeight:`,
/// `resizable:`, `chrome: .system / .hidden / .custom / .transparent`, `backdrop: .none / .mica / .micaAlt /
/// .acrylic`, `level: .desktop / .normal / .floating`, `activates:`, `inTaskSwitcher:`, `visible:`,
/// `captureBehind:`, `restoresFrame:`, `x:` and `y:`.
fn vk_window_desc(id: &str, args: &[(Option<String>, Val)]) -> Result<WindowDesc, String> {
    use veka_ui::window::{PreviewBackdrop, PreviewChrome};
    // The same reading as the window previews of `VkPreview`.
    let w = veka_lang::window_settings(id, args)?;
    let mut desc = WindowDesc::new(id);
    if args.iter().any(|(l, _)| l.as_deref() == Some("title")) {
        desc.title = w.title;
    }
    desc.size = w.size;
    desc.resizable = w.resizable;
    let has = |label: &str| args.iter().any(|(l, _)| l.as_deref() == Some(label));
    if has("minWidth") || has("minHeight") {
        desc.min_size = Some(w.min_size);
    }
    desc.chrome = match w.chrome {
        PreviewChrome::System => Chrome::System,
        PreviewChrome::Hidden => Chrome::Hidden,
        PreviewChrome::Custom => Chrome::custom(),
        PreviewChrome::Transparent => Chrome::transparent(),
    };
    desc.backdrop = match w.backdrop {
        PreviewBackdrop::None => SystemBackdrop::None,
        PreviewBackdrop::Mica => SystemBackdrop::Mica,
        PreviewBackdrop::MicaAlt => SystemBackdrop::MicaAlt,
        PreviewBackdrop::Acrylic => SystemBackdrop::Acrylic,
    };
    desc.level = w.level;
    desc.activates = w.activates;
    desc.in_task_switcher = w.in_task_switcher;
    desc.visible = w.visible;
    desc.capture_behind = w.capture_behind;
    desc.restores_frame = w.restores_frame;
    desc.position = w.position;
    Ok(desc)
}

/// The settings of the `.vk` window `name`. `window Settings` without a size takes the usual size of a
/// Settings window, and is not resizable unless it says so.
fn vk_declared_desc(name: &str, args: &[(Option<String>, Val)]) -> Result<WindowDesc, String> {
    let mut desc = vk_window_desc(name, args).map_err(|e| format!("`window {name}`: {e}"))?;
    let has = |label: &str| args.iter().any(|(l, _)| l.as_deref() == Some(label));
    if name == VK_SETTINGS_WINDOW && !has("width") && !has("height") {
        desc.size = SETTINGS_SIZE;
        desc.resizable = has("resizable") && desc.resizable;
    }
    Ok(desc)
}

/// A path with `/`, as the other paths of the `.vk`.
fn slash(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn messages(errors: &[Diagnostic]) -> Vec<String> {
    errors
        .iter()
        .filter(|d| d.is_error())
        .map(ToString::to_string)
        .collect()
}

fn modified(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("windows", &self.windows.len())
            .finish()
    }
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a window titled `title` whose content is `view` (called again when its state changes).
    pub fn window<F, V>(self, title: impl Into<String>, view: F) -> Self
    where
        F: Fn() -> V + 'static,
        V: View,
    {
        self.window_with(WindowDesc::new(title), view)
    }

    /// As [`window`](Self::window), with all the settings of the window.
    ///
    /// With an [`id`](WindowDesc::id), the app moves, hides and shows it by that name. A dock:
    ///
    /// ```no_run
    /// use veka_app::{App, Chrome, Size, Window, WindowLevel};
    /// use veka_ui::prelude::*;
    ///
    /// let dock = Window::new("Dock")
    ///     .id("dock")
    ///     .size(Size::new(400.0, 80.0))
    ///     .chrome(Chrome::transparent())
    ///     .level(WindowLevel::Floating)
    ///     .activates(false)
    ///     .in_task_switcher(false);
    /// App::new()
    ///     .window_with(dock, || Button("Hide", || hide_window("dock")))
    ///     .run()
    ///     .unwrap();
    /// ```
    pub fn window_with<F, V>(mut self, desc: WindowDesc, view: F) -> Self
    where
        F: Fn() -> V + 'static,
        V: View,
    {
        self.windows.push((desc, component(view)));
        self
    }

    /// Declares a window without opening it, as SwiftUI's `Window(id:)`. `open_window(id)` opens it (and
    /// brings it to the front if it is already open); `dismiss_window()` closes it from its view.
    ///
    /// ```no_run
    /// use veka_app::{App, Chrome, Window};
    /// use veka_ui::prelude::*;
    ///
    /// fn accueil() -> impl View {
    ///     Button("Réglages", || open_window("Reglages"))
    /// }
    /// fn reglages() -> impl View {
    ///     Button("Fermer", dismiss_window)
    /// }
    ///
    /// App::new()
    ///     .window("Accueil", accueil)
    ///     .window_group("Reglages", Window::new("Réglages").chrome(Chrome::Hidden), reglages)
    ///     .run()
    ///     .unwrap();
    /// ```
    pub fn window_group<F, V>(mut self, id: impl Into<String>, desc: WindowDesc, view: F) -> Self
    where
        F: Fn() -> V + 'static,
        V: View,
    {
        let view = Rc::new(view);
        self.groups.push(Group {
            id: id.into(),
            desc,
            view: Rc::new(move || {
                let view = view.clone();
                component(move || view())
            }),
        });
        self
    }

    /// The settings of the app, as SwiftUI's `Settings` scene: a window (id `"settings"`) that the
    /// « Settings… » command opens, in the app menu on macOS and the File menu on Windows, with
    /// Command (Ctrl) + comma. Use a `Form` (or a `TabView` of forms) for its content.
    pub fn settings<F, V>(self, view: F) -> Self
    where
        F: Fn() -> V + 'static,
        V: View,
    {
        self.window_group(
            SETTINGS_WINDOW,
            WindowDesc::new("Settings").size(SETTINGS_SIZE).resizable(false),
            view,
        )
    }

    /// Adds a window that shows the view `view` of the `.vk` file `path` (the title is the name of the view).
    /// The file is read at once; a file that is unreadable or wrong shows as an error.
    pub fn window_vk(self, path: impl Into<PathBuf>, view: &str) -> Self {
        self.window_vk_with(WindowDesc::new(view), path, view)
    }

    /// As [`window_vk`](Self::window_vk), with all the settings of the window.
    pub fn window_vk_with(mut self, desc: WindowDesc, path: impl Into<PathBuf>, view: &str) -> Self {
        self.window_vk_program(desc, path, view);
        self
    }

    /// As [`window_vk_with`](Self::window_vk_with), and returns the [`Program`] of the file: to give it data
    /// (`set_model`) and receive its events (`on_event`).
    pub fn window_vk_program(&mut self, desc: WindowDesc, path: impl Into<PathBuf>, view: &str) -> Program {
        let path = path.into();
        // `import "x.vk"`: relative to the file's folder; `import "@author/name"`: an add-on of its project.
        let imports = veka_project::loader_for_file(&path);
        // The plugins of its project, before the file is read (`prefix.name(…)` needs their prefixes).
        let mut plugin_errors = path
            .parent()
            .and_then(veka_project::Project::find_for)
            .map(|p| plugins::load_for_project(&p).errors)
            .unwrap_or_default();
        // Its custom symbols (`Ressources/Symbols/*.vkglyph`), for `Image(symbol:)`.
        plugin_errors.extend(veka_project::load_symbols_for_file(&path));
        // Its translations (`Ressources/*.vktrad`).
        for catalog in veka_project::string_catalogs_for_file(&path) {
            if let Err(e) = load_strings_once(&catalog) {
                plugin_errors.push(e);
            }
        }
        let files = imports.clone();
        let loader = move |p: &str| imports.load(p);
        let (program, mut errors) = match std::fs::read_to_string(&path) {
            Ok(source) => {
                let p = Program::with_loader(&source, veka_charts::schema::schema(), loader);
                let e = messages(&p.errors());
                (p, e)
            }
            Err(e) => (
                Program::with_loader("", veka_charts::schema::schema(), loader),
                vec![format!("{}: {e}", path.display())],
            ),
        };
        errors.splice(0..0, plugin_errors);
        // The views of plugins resolve their resources from the file's folder (`source_dir`).
        program.set_source_dir(path.parent().map(std::path::Path::to_path_buf));
        let banner = self.add_vk_window(desc, &program, errors, view);
        let file = VkFile {
            path,
            imports: files,
            program,
            banner,
            paths: Arc::new(Mutex::new(Vec::new())),
        };
        file.update_paths();
        let program = file.program.clone();
        self.files.push(file);
        program
    }

    /// Adds a window that shows the view `view` of a `.vk` embedded in the executable (`include_str!`):
    /// nothing to read on the disk, no hot reload, no `import`. Returns the [`Program`], as
    /// [`window_vk_program`](Self::window_vk_program).
    pub fn window_vk_source(&mut self, desc: WindowDesc, source: &str, view: &str) -> Program {
        // Its own `import "x.vk"`: impossible (nothing on disk). A full path is read: what a
        // `VkPreview(folder: …)` of the file asks for, with `<folder>/@author/name…` for an add-on of the
        // project of that folder (the editor previews a project that is not its own).
        let loader = |p: &str| {
            let path = std::path::Path::new(p);
            if !path.is_absolute() {
                return Err(format!("`import \"{p}\"`: impossible in an embedded .vk"));
            }
            match p.find("/@") {
                Some(i) => veka_project::loader_for_file(&std::path::Path::new(&p[..i]).join("_.vk"))
                    .load(&p[i + 1..]),
                None => veka_project::loader_for_file(path).load(p),
            }
        };
        let program = Program::with_loader(source, veka_charts::schema::schema(), loader);
        let errors = messages(&program.errors());
        self.add_vk_window(desc, &program, errors, view);
        program
    }

    /// The files that the system asks to open at launch (the arguments of the command line, on Windows):
    /// returned by `launchFiles()` in the `.vk`. On macOS, those of the Finder come as an event and are added
    /// to the list, even while the app runs.
    pub fn launch_files(self, paths: impl IntoIterator<Item = impl Into<PathBuf>>) -> Self {
        self.launch_files
            .borrow_mut()
            .extend(paths.into_iter().map(|p| slash(&p.into())));
        self
    }

    /// The app's own system functions (`appVersion()`, `updateStatus()`… for Veka Editor), tried
    /// before the file functions. Set it before adding `.vk` windows. Their names must be known to the
    /// language (`veka_lang`, list of system functions).
    pub fn host_system(mut self, system: Rc<dyn veka_lang::System>) -> Self {
        self.host_system = Some(system);
        self
    }

    /// Calls `f` when the screens change: one plugged in or unplugged, another resolution or scale, a taskbar
    /// that moves. The place to put a dock back at the edge of its screen, even hidden. A view that reads
    /// [`screens`] is evaluated again without it.
    ///
    /// ```no_run
    /// use veka_app::{App, Screen, WindowDesc};
    /// use veka_ui::{Rect, prelude::*};
    ///
    /// fn place(screens: &[Screen]) {
    ///     if let Some(s) = screens.iter().find(|s| s.primary) {
    ///         let f = s.work_area;
    ///         set_window_frame_on("dock", s, Rect::new(f.x(), f.max_y() - 64.0, f.width(), 64.0));
    ///     }
    /// }
    ///
    /// App::new()
    ///     .window_with(WindowDesc::new("Dock").id("dock"), || {
    ///         Text("Dock").on_appear(|| place(&screens()))
    ///     })
    ///     .on_screens_change(place)
    ///     .run()
    ///     .unwrap();
    /// ```
    pub fn on_screens_change(mut self, f: impl Fn(&[Screen]) + 'static) -> Self {
        self.on_screens_change.push(Box::new(f));
        self
    }

    /// Whether the windows open with the size and the place they were left with. On by default, for the ordinary
    /// windows: [`WindowDesc::restores_frame`] decides for one window. `false`: none of them does.
    pub fn restore_windows(mut self, on: bool) -> Self {
        self.restore_windows = on;
        self
    }

    /// A handle that re-evaluates the `.vk` views from another thread (see [`Refresher`]).
    pub fn refresher(&self) -> Refresher {
        self.refresher.clone()
    }

    /// Connects the system functions and the window of a `.vk` program; returns its error banner.
    fn add_vk_window(
        &mut self,
        desc: WindowDesc,
        program: &Program,
        errors: Vec<String>,
        view: &str,
    ) -> Banner {
        // Files and folders for the `.vk` (`readFile`, `listDir`…), and the functions of the plugins.
        let files = Rc::new(system().with_launch_files(self.launch_files.clone()));
        program.set_system(Rc::new(HostThenFiles {
            host: self.host_system.clone(),
            files,
        }));
        let banner = Banner::default();
        banner.set(errors);
        // `documentGroup Note(…) { … }`: a document app. Its main view opens too, if the file has it.
        let kinds = documents::vk_kinds(program);
        let has_view = program.view_names().iter().any(|v| v == view);
        if kinds.is_empty() || has_view {
            let root = {
                let (program, view) = (program.clone(), view.to_string());
                banner.wrap(move || program.view(&view))
            };
            self.windows.push((desc, root));
        }
        self.doc_kinds.extend(kinds);
        self.programs.push(program.clone());
        banner
    }

    /// A document app, as SwiftUI's `DocumentGroup`: one window per document of type `D`, made by `new`
    /// (File > New) or read from a file (File > Open, a double-click in the Finder or the Explorer), and
    /// shown by `editor`. Veka gives the File menu (New, Open, Open Recent, Save, Save As, Revert to Saved,
    /// Close), the file's name in the title with the edited mark, the alert when an edited document
    /// closes, and a copy of each edited document every 30 seconds, brought back after a crash.
    ///
    /// ```no_run
    /// use veka_app::App;
    /// use veka_ui::prelude::*;
    /// use veka_ui::{ContentType, FileDocument};
    ///
    /// #[derive(Clone, Default)]
    /// struct TextFile { text: String }
    ///
    /// impl FileDocument for TextFile {
    ///     fn readable_types() -> Vec<ContentType> { vec![ContentType::plain_text()] }
    ///     fn read(bytes: &[u8]) -> Result<Self, String> {
    ///         Ok(TextFile { text: String::from_utf8_lossy(bytes).into_owned() })
    ///     }
    ///     fn write(&self) -> Result<Vec<u8>, String> { Ok(self.text.clone().into_bytes()) }
    /// }
    ///
    /// App::new()
    ///     .document_group(TextFile::default, |doc: Document<TextFile>| {
    ///         TextEditor(doc.bind(|d| d.text.clone(), |d, t| d.text = t))
    ///     })
    ///     .run()
    ///     .unwrap();
    /// ```
    pub fn document_group<D, V>(
        self,
        new: impl Fn() -> D + 'static,
        editor: impl Fn(Document<D>) -> V + 'static,
    ) -> Self
    where
        D: FileDocument,
        V: View,
    {
        self.document_group_with(
            WindowDesc::new("Untitled").size(Size::new(720.0, 520.0)),
            new,
            editor,
        )
    }

    /// Like [`document_group`](Self::document_group), with the settings of its windows.
    pub fn document_group_with<D, V>(
        mut self,
        desc: WindowDesc,
        new: impl Fn() -> D + 'static,
        editor: impl Fn(Document<D>) -> V + 'static,
    ) -> Self
    where
        D: FileDocument,
        V: View,
    {
        self.doc_kinds.push(Rc::new(documents::Typed {
            new: Rc::new(new),
            editor: documents::editor(editor),
            desc,
        }));
        self
    }

    /// A document app whose kinds of files are known at run time (the C API): each document is its
    /// bytes, made by `new` or read from a file of `types`, and shown by `editor`. See
    /// [`document_group`](Self::document_group).
    pub fn document_group_bytes<V: View>(
        mut self,
        types: Vec<veka_ui::ContentType>,
        desc: WindowDesc,
        new: impl Fn() -> Vec<u8> + 'static,
        editor: impl Fn(BytesDocument) -> V + 'static,
    ) -> Self {
        self.doc_kinds.push(Rc::new(documents::BytesKind {
            types,
            new: Rc::new(new),
            editor: Rc::new(move |d| editor(d).into_element()),
            desc,
        }));
        self
    }

    /// Names the app, as a bundle identifier (`"com.example.notes"`): `AppStorage` and `SceneStorage` are
    /// kept in `settings.json` in the folder of its data (`%APPDATA%\com.example.notes\` on Windows,
    /// `~/Library/Application Support/com.example.notes/` on macOS). By default, the name of the program.
    pub fn app_id(mut self, id: impl Into<String>) -> Self {
        self.app_id = Some(id.into());
        self
    }

    /// An icon of the app in the menu bar of macOS or the notification area of Windows, with a menu made
    /// of `content`'s `Button`, `Toggle`, `Divider` and `Menu`, as SwiftUI's `MenuBarExtra`. `system_image`
    /// names a symbol (`"bolt"`). An app with only this icon runs without a window until it quits.
    pub fn menu_bar_extra<F>(
        mut self,
        title: impl Into<String>,
        system_image: impl Into<String>,
        content: F,
    ) -> Self
    where
        F: Fn() -> Vec<Element> + 'static,
    {
        self.extra = Some(status::ExtraSpec {
            title: title.into(),
            system_image: system_image.into(),
            content: Rc::new(content),
        });
        self
    }

    /// Whether the app shows in the Dock of macOS: `ActivationPolicy::Accessory` for an app that lives in
    /// the menu bar (`menu_bar_extra`), without changing its `Info.plist`. Nothing changes on Windows.
    pub fn activation_policy(mut self, policy: ActivationPolicy) -> Self {
        self.activation = policy;
        self
    }

    /// Shows the app in `identifier` (`"fr-FR"`, `"ar"`) whatever the language of the system, with the
    /// core's formats: to try a translation. `VEKA_LOCALE=fr-FR` does the same without rebuilding.
    pub fn locale(mut self, identifier: impl Into<String>) -> Self {
        self.locale = Some(identifier.into());
        self
    }

    /// Adds the translations of a `.vktrad` file (the JSON of Apple's `.xcstrings`): the texts of the
    /// app are shown in the language of the system when it has them. The `.vktrad` files in the
    /// `Ressources/` of a project are read by themselves.
    pub fn strings(self, path: impl AsRef<std::path::Path>) -> Self {
        if let Err(e) = load_strings_once(path.as_ref()) {
            eprintln!("veka: {e}");
        }
        self
    }

    /// The same, from the text of the file (`include_str!("fr.vktrad")`).
    pub fn strings_source(self, json: &str) -> Self {
        match veka_ui::StringCatalog::parse(json) {
            Ok(c) => veka_ui::add_string_catalog(c),
            Err(e) => eprintln!("veka: {e}"),
        }
        self
    }

    /// Reads the `.vk` files again when they change. By default: yes in debug, no in release.
    pub fn hot_reload(mut self, on: bool) -> Self {
        self.hot_reload = on;
        self
    }

    /// Quality of the background effects (blur, glass) of all the windows. `Off`: plain tones.
    pub fn backdrop_quality(mut self, quality: BackdropQuality) -> Self {
        self.backdrop_quality = quality;
        self
    }

    /// How the controls of every window are adapted in Abstract Waves: their clarity, relief, roundness
    /// and bounce, for all of them or one kind (see [`veka_ui::ControlTuning`]).
    pub fn control_tuning(mut self, tuning: veka_ui::ControlTuning) -> Self {
        self.control_tuning = tuning;
        self
    }

    /// How much color and life every window shows (Veka Guidelines « Color and life »):
    /// [`Vibrance::Balanced`](veka_ui::Vibrance::Balanced) by default, with a soft ambient background
    /// behind the content of each window; `Calm` for dense tools, `Vivid` for welcome screens or games.
    pub fn vibrance(mut self, vibrance: veka_ui::Vibrance) -> Self {
        self.vibrance = vibrance;
        self
    }

    /// Rules of the Veka Guidelines that Veka Design Check does not report for this app
    /// (`["VG-SPACING-01"]`). The check runs in debug builds and prints its warnings in the console:
    /// spacing off the scale, more than one prominent button in a window or sheet, an icon-only button
    /// without a name, a destructive choice without Cancel. `VEKA_DESIGN_CHECK=0` turns it off.
    pub fn design_allow<I, S>(mut self, rules: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if let Some(allow) = &mut self.design {
            allow.extend(rules.into_iter().map(Into::into));
        }
        self
    }

    /// Opens the windows with the OS platform and runs until the last one closes.
    pub fn run(self) -> Result<(), AppError> {
        #[cfg(all(debug_assertions, not(any(windows, target_os = "macos"))))]
        if drive::folder().is_some() {
            return self.run_on(drive::headless::Headless);
        }
        warm_up(
            self.windows
                .first()
                .is_some_and(|(desc, _)| desc.is_transparent()),
        );
        #[cfg(any(windows, target_os = "macos"))]
        veka_ui::set_clipboard(Rc::new(SystemClipboard));
        install_open_url();
        #[cfg(windows)]
        return self.run_on(veka_platform_windows::WindowsPlatform::new());
        #[cfg(target_os = "macos")]
        return self.run_on(veka_platform_macos::MacPlatform::new());
        #[cfg(not(any(windows, target_os = "macos")))]
        Err(AppError::Platform(PlatformError::Unsupported(
            "no Veka platform for this system yet".into(),
        )))
    }

    /// Whether the test driver of development builds (`cargo xtask drive`) takes this app. `false` for a
    /// second app of the same process, such as a splash screen.
    pub fn drivable(mut self, on: bool) -> Self {
        self.drivable = on;
        self
    }

    /// Work of the launch that must stay on the main thread, done with a window already on screen: `step`
    /// is called after each frame shown, until it returns `false`. The window opens at once on a loading
    /// screen, `step` does one part of the work, changes what the views show
    /// ([`Refresher::refresh`]) and comes back after the next frame.
    pub fn while_launching(mut self, step: impl FnMut() -> bool + 'static) -> Self {
        self.launching = Some(Box::new(step));
        self
    }

    /// As [`run`](Self::run), with a given platform.
    pub fn run_on(self, platform: impl Platform) -> Result<(), AppError> {
        startup::mark("platform run");
        let exit_after_first_frame =
            std::env::var_os("VEKA_EXIT_AFTER_FIRST_FRAME").is_some_and(|v| v != "0");
        let error = Rc::new(RefCell::new(None));
        plugins::set_refresher(self.refresher.clone());
        let app_id = self.app_id.clone().or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        });
        match app_id {
            Some(id) if veka_ui::app_id().as_deref() != Some(&id) => veka_ui::set_app_id(&id),
            _ => {}
        }
        #[cfg(debug_assertions)]
        let drivable = self.drivable;
        let host = Host {
            extra_spec: self.extra,
            extra: None,
            activation: self.activation,
            quitting: false,
            dismissed: Vec::new(),
            locale: std::env::var("VEKA_LOCALE")
                .ok()
                .filter(|l| !l.is_empty())
                .or(self.locale),
            pending: self.windows,
            groups: self.groups,
            windows: HashMap::new(),
            popups: HashMap::new(),
            pointer_in: None,
            error: None,
            exit_after_first_frame,
            backdrop_quality: self.backdrop_quality,
            control_tuning: self.control_tuning,
            vibrance: self.vibrance,
            design: self.design.map(|allow| DesignCheck {
                allow,
                seen: Default::default(),
                last: HashMap::new(),
            }),
            programs: self.programs,
            launch_files: self.launch_files,
            refresher: self.refresher,
            watch: Watch {
                files: self.files,
                changed: Vec::new(),
                on: self.hot_reload,
            },
            menu: None,
            doc_kinds: self.doc_kinds,
            docs: HashMap::new(),
            backup_due: Arc::new(AtomicBool::new(false)),
            drift_timer: FrameTimer::default(),
            places_due: None,
            places_timer: FrameTimer::default(),
            restore_windows: self.restore_windows,
            launching: self.launching,
            on_screens_change: self.on_screens_change,
            captures: capture::Captures::default(),
            web: None,
            #[cfg(debug_assertions)]
            drivable,
            #[cfg(debug_assertions)]
            drive: None,
        };
        let result = platform
            .run(Box::new(Reporter {
                host,
                error: error.clone(),
            }))
            .map_err(AppError::Platform);
        #[cfg(debug_assertions)]
        if drivable {
            drive::ended();
        }
        plugins::shutdown();
        // Written out and dropped now, while its writing thread runs: on Windows, the end of the process
        // stops that thread before the thread-local store would be dropped.
        veka_ui::set_standard_defaults(veka_ui::UserDefaults::in_memory());
        result?;
        error.borrow_mut().take().map_or(Ok(()), Err)
    }
}

/// Keeps the first error of the host, returned at the end of `run`.
struct Reporter {
    host: Host,
    error: Rc<RefCell<Option<AppError>>>,
}

impl PlatformApp for Reporter {
    fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent) {
        self.host.event(ctx, event);
        if let Some(e) = self.host.error.take() {
            self.error.borrow_mut().get_or_insert(e);
        }
    }
}

/// The system clipboard, for the text fields.
#[cfg(any(windows, target_os = "macos"))]
struct SystemClipboard;

#[cfg(any(windows, target_os = "macos"))]
impl veka_ui::Clipboard for SystemClipboard {
    fn get_data(&self, kind: &str) -> Option<Vec<u8>> {
        if kind != veka_ui::views::RTF {
            return None;
        }
        #[cfg(windows)]
        return veka_platform_windows::clipboard_rtf();
        #[cfg(target_os = "macos")]
        veka_platform_macos::clipboard_rtf()
    }

    fn set_data(&self, text: Option<&str>, data: &[(String, Vec<u8>)]) -> bool {
        // Rich text alone: the other kinds of data stay with Veka.
        let [(kind, rtf)] = data else { return false };
        if kind != veka_ui::views::RTF {
            return false;
        }
        #[cfg(windows)]
        veka_platform_windows::set_clipboard_rtf(text.unwrap_or_default(), rtf);
        #[cfg(target_os = "macos")]
        veka_platform_macos::set_clipboard_rtf(text.unwrap_or_default(), rtf);
        true
    }

    fn get(&self) -> Option<String> {
        #[cfg(windows)]
        return veka_platform_windows::clipboard_text();
        #[cfg(target_os = "macos")]
        return veka_platform_macos::clipboard_text();
    }

    fn set(&self, text: &str) {
        #[cfg(windows)]
        veka_platform_windows::set_clipboard_text(text);
        #[cfg(target_os = "macos")]
        veka_platform_macos::set_clipboard_text(text);
    }
}

/// Opens the GPU on another thread, for the first window to find it ready: it is the longest step of a launch.
/// [`App::run`] does it; an app with work to do before calls it first. `transparent`: that window is
/// see-through ([`Chrome::transparent`]).
pub fn warm_up(transparent: bool) {
    #[cfg(any(windows, target_os = "macos"))]
    veka_render_wgpu::warm_up(SurfaceOptions { transparent });
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = transparent;
}

/// `Link` and the links of a `Text` open their address in the system's browser, and `ShareLink` opens
/// the system's share sheet ([`install_share`]).
pub fn install_open_url() {
    #[cfg(windows)]
    veka_ui::set_open_url(Some(Rc::new(veka_platform_windows::open_url)));
    #[cfg(target_os = "macos")]
    veka_ui::set_open_url(Some(Rc::new(veka_platform_macos::open_url)));
    install_share();
    install_image_fetcher();
    install_video_engine();
    install_spell_checker();
    install_monospace_font();
    install_system_fonts();
}

/// The text fields under `.spell_checking(true)` ask the system's checker: `NSSpellChecker` on macOS,
/// `ISpellChecker` on Windows.
pub fn install_spell_checker() {
    #[cfg(any(windows, target_os = "macos"))]
    veka_ui::set_spell_checker(Some(Rc::new(SystemSpelling)));
}

#[cfg(any(windows, target_os = "macos"))]
struct SystemSpelling;

#[cfg(any(windows, target_os = "macos"))]
impl veka_ui::SpellChecker for SystemSpelling {
    fn check(&self, text: &str, language: &str) -> Vec<std::ops::Range<usize>> {
        #[cfg(windows)]
        return veka_platform_windows::spell_check(text, language);
        #[cfg(target_os = "macos")]
        veka_platform_macos::spell_check(text, language)
    }

    fn suggestions(&self, word: &str, language: &str) -> Vec<String> {
        #[cfg(windows)]
        return veka_platform_windows::spell_suggestions(word, language);
        #[cfg(target_os = "macos")]
        veka_platform_macos::spell_suggestions(word, language)
    }

    fn learn(&self, word: &str) {
        // Windows keeps one user dictionary for each language: the app's.
        #[cfg(windows)]
        veka_platform_windows::spell_learn(word, veka_ui::current_locale().identifier());
        #[cfg(target_os = "macos")]
        veka_platform_macos::spell_learn(word);
    }
}

/// `AsyncImage` downloads with the system: `NSURLSession` on macOS, WinHTTP on Windows.
pub fn install_image_fetcher() {
    #[cfg(target_os = "macos")]
    use veka_platform_macos::fetch_url;
    #[cfg(windows)]
    use veka_platform_windows::fetch_url;
    #[cfg(any(windows, target_os = "macos"))]
    veka_ui::set_image_fetcher(Some(Rc::new(|request: veka_ui::ImageRequest| {
        let url = request.url().to_owned();
        fetch_url(
            &url,
            Box::new(move |result| match result {
                Ok(bytes) => request.finish(&bytes),
                Err(e) => request.fail(e),
            }),
        );
    })));
}

/// `VideoPlayer` and `VideoView` play with the system: AVFoundation on macOS, Media Foundation on Windows.
pub fn install_video_engine() {
    #[cfg(any(windows, target_os = "macos"))]
    veka_ui::set_video_engine(Some(Rc::new(video::SystemEngine)));
}

/// `ShareLink` opens the system's share sheet, pointing at the button.
pub fn install_share() {
    #[cfg(any(windows, target_os = "macos"))]
    veka_ui::set_share(Some(Rc::new(|r: &veka_ui::ShareRequest| {
        let (mut texts, mut urls, mut files) = (Vec::new(), Vec::new(), Vec::new());
        for item in &r.items {
            match item {
                veka_ui::ShareItem::Text(t) => texts.push(t.clone()),
                veka_ui::ShareItem::Url(u) => urls.push(u.clone()),
                veka_ui::ShareItem::File(f) => files.push(f.to_string_lossy().into_owned()),
            }
        }
        #[cfg(windows)]
        return veka_platform_windows::share(
            &texts,
            &urls,
            &files,
            r.subject.as_deref(),
            r.message.as_deref(),
        );
        #[cfg(target_os = "macos")]
        {
            // The sheet shares the message as one more text.
            if let Some(m) = &r.message {
                texts.insert(0, m.clone());
            }
            let a = r.anchor;
            veka_platform_macos::share(
                &texts,
                &urls,
                &files,
                [a.x() as f64, a.y() as f64, a.width() as f64, a.height() as f64],
            )
        }
    })));
}

/// Seconds since the first frame drawn: the clock of the GPU views.
fn gpu_clock() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// The host app's functions, then the file functions.
struct HostThenFiles {
    host: Option<Rc<dyn veka_lang::System>>,
    files: Rc<veka_system::FsSystem>,
}

impl veka_lang::System for HostThenFiles {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        if name.contains('.') {
            return plugins::PluginSystem.call(name, args);
        }
        self.host
            .as_ref()
            .and_then(|h| h.call(name, args))
            .or_else(|| self.files.call(name, args))
    }

    fn view(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<veka_ui::Element>,
    ) -> Option<Result<veka_ui::Element, String>> {
        self.view_in(name, args, children, None)
    }

    fn view_in(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<veka_ui::Element>,
        source_dir: Option<&std::path::Path>,
    ) -> Option<Result<veka_ui::Element, String>> {
        self.host
            .as_ref()
            .and_then(|h| h.view_in(name, args, children.clone(), source_dir))
            .or_else(|| plugins::PluginSystem.view_in(name, args, children, source_dir))
    }
}

/// The system functions of the `.vk`: files, and dialogs on Windows and macOS.
fn system() -> veka_system::FsSystem {
    #[cfg(any(windows, target_os = "macos"))]
    return veka_system::FsSystem::with_dialogs(Rc::new(SystemDialogs));
    // Driven without a screen, the panels are answered by the test driver.
    #[cfg(all(debug_assertions, not(any(windows, target_os = "macos"))))]
    if drive::folder().is_some() {
        return veka_system::FsSystem::with_dialogs(Rc::new(SystemDialogs));
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    veka_system::FsSystem::new()
}

/// The system's Open dialog, for files with one of `extensions` (without dot; none: any file). Returns
/// the chosen path, or `None` if it was cancelled or the system has no such dialog (Linux).
pub fn open_file_dialog(extensions: &[String], title: &str) -> Option<String> {
    #[cfg(debug_assertions)]
    if let Some(answer) = drive::panel("open") {
        return answer;
    }
    #[cfg(windows)]
    return veka_platform_windows::open_file_dialog(extensions, title);
    #[cfg(target_os = "macos")]
    return veka_platform_macos::open_file_dialog(extensions, title);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (extensions, title);
        None
    }
}

/// The system's Open dialog for one or more files (`multiple`) with one of `extensions`. Returns the
/// chosen paths, empty if it was cancelled or the system has no such dialog (Linux).
pub fn open_files_dialog(extensions: &[String], title: &str, multiple: bool) -> Vec<String> {
    #[cfg(debug_assertions)]
    if let Some(answer) = drive::panel("open") {
        return answer.into_iter().collect();
    }
    #[cfg(windows)]
    return veka_platform_windows::open_files_dialog(extensions, title, multiple);
    #[cfg(target_os = "macos")]
    return veka_platform_macos::open_files_dialog(extensions, title, multiple);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (extensions, title, multiple);
        Vec::new()
    }
}

/// The system's Save dialog, proposing `default_name`, for files with one of `extensions`. Returns the
/// chosen path, or `None` if it was cancelled or the system has no such dialog (Linux).
pub fn save_file_dialog(default_name: &str, extensions: &[String], title: &str) -> Option<String> {
    #[cfg(debug_assertions)]
    if let Some(answer) = drive::panel(&format!("save {default_name}")) {
        return answer;
    }
    #[cfg(windows)]
    return veka_platform_windows::save_file_dialog(default_name, extensions, title);
    #[cfg(target_os = "macos")]
    return veka_platform_macos::save_file_dialog(default_name, extensions, title);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (default_name, extensions, title);
        None
    }
}

/// The system's Open, Save and Choose Folder dialogs.
#[cfg(any(windows, target_os = "macos", debug_assertions))]
struct SystemDialogs;

#[cfg(any(windows, target_os = "macos", debug_assertions))]
impl veka_system::Dialogs for SystemDialogs {
    fn open_file(&self, extensions: &[String], title: &str) -> Option<String> {
        open_file_dialog(extensions, title)
    }

    fn save_file(&self, default_name: &str, extensions: &[String], title: &str) -> Option<String> {
        save_file_dialog(default_name, extensions, title)
    }

    fn choose_folder(&self, title: &str) -> Option<String> {
        #[cfg(debug_assertions)]
        if let Some(answer) = drive::panel("choose a folder") {
            return answer;
        }
        #[cfg(windows)]
        return veka_platform_windows::choose_folder_dialog(title);
        #[cfg(target_os = "macos")]
        return veka_platform_macos::choose_folder_dialog(title);
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = title;
            None
        }
    }
}

/// Wakes the loop for the next frame of what moves slowly. One wait at a time, unless a sooner one is asked: a window
/// that drifts every 100 ms must not hold back the waves of another.
#[derive(Clone)]
struct FrameTimer(Arc<AtomicU64>);

impl Default for FrameTimer {
    fn default() -> Self {
        Self(Arc::new(AtomicU64::new(u64::MAX)))
    }
}

impl FrameTimer {
    /// Calls `waker` `delay` after `now` (nanoseconds), unless a wait ends by then.
    fn start(&self, now: u64, delay: Duration, waker: veka_platform::Waker) {
        let end = now + delay.as_nanos() as u64;
        if self.0.load(Ordering::Acquire) <= end {
            return;
        }
        self.0.store(end, Ordering::Release);
        let pending = self.0.clone();
        let started = std::thread::Builder::new()
            .name("veka-drift".into())
            .spawn(move || {
                std::thread::sleep(delay);
                // Kept when a sooner wait took its place.
                let _ = pending.compare_exchange(end, u64::MAX, Ordering::AcqRel, Ordering::Acquire);
                waker();
            });
        if started.is_err() {
            self.0.store(u64::MAX, Ordering::Release);
        }
    }
}

struct HostWindow {
    surface: Surface,
    /// The title it opened with, to name it in the console.
    title: String,
    /// Where it is, for its next opening.
    place: Option<places::Place>,
    renderer: output::Output,
    /// `VEKA_STATS=1`: the time of the frames, printed every second.
    stats: Option<Stats>,
    /// Transparent window: clicks go through where nothing is drawn. Frames left before
    /// `PlatformWindow::end_first_color`.
    first_color: Option<u8>,
    click_through: bool,
    /// The area last given to the IME.
    ime_area: Option<Rect>,
    /// The name of the window, if `open_window` opened it.
    group: Option<String>,
    /// A floating window declared by a view of another window (`Element::floating_window`).
    floating: Option<Floating>,
    /// `WindowDesc::activates`.
    activates: bool,
    level: veka_platform::WindowLevel,
    /// `WindowDesc::capture_behind`.
    capture_behind: bool,
    /// The desktop shows through it (`WindowDesc::is_transparent`).
    transparent: bool,
    /// The web pages of its last frame.
    web: Vec<veka_ui::WebPlace>,
    /// It is drawn over the web pages it shows.
    web_layer: bool,
}

/// What the views know of a window. One that never takes the keyboard is not « in the background »: its
/// ambient background and its controls stay lit.
fn info_for_views(mut info: WindowInfo, activates: bool) -> WindowInfo {
    info.active |= !activates;
    info
}

/// What ties a floating window to the window whose view declares it.
struct Floating {
    parent: WindowId,
    decl: veka_ui::views::FloatingWindow,
    /// Its frame as the view knows it: relative to the parent's content, in points.
    frame: Rect,
}

/// The time spent per frame, added up over a second.
struct Stats {
    since: std::time::Instant,
    frames: u32,
    ui: f64,
    ui_max: f64,
    render: f64,
    render_max: f64,
}

impl Stats {
    fn from_env() -> Option<Stats> {
        std::env::var_os("VEKA_STATS")
            .is_some_and(|v| v != "0")
            .then(|| Stats {
                since: std::time::Instant::now(),
                frames: 0,
                ui: 0.0,
                ui_max: 0.0,
                render: 0.0,
                render_max: 0.0,
            })
    }

    fn add(&mut self, id: WindowId, ui: f64, render: f64) {
        self.frames += 1;
        self.ui += ui;
        self.ui_max = self.ui_max.max(ui);
        self.render += render;
        self.render_max = self.render_max.max(render);
        let elapsed = self.since.elapsed().as_secs_f64();
        if elapsed >= 1.0 {
            let n = f64::from(self.frames);
            eprintln!(
                "Veka [window {}]: {:.0} frames/s; interface {:.2} ms (max {:.2}); drawing and presentation {:.2} ms (max {:.2})",
                id.0,
                n / elapsed,
                self.ui / n * 1e3,
                self.ui_max * 1e3,
                self.render / n * 1e3,
                self.render_max * 1e3,
            );
            *self = Stats {
                since: std::time::Instant::now(),
                ..Stats::from_env().expect("VEKA_STATS is set")
            };
        }
    }
}

struct Host {
    /// `App::menu_bar_extra`, made into a status item at launch.
    extra_spec: Option<status::ExtraSpec>,
    activation: ActivationPolicy,
    extra: Option<status::Extra>,
    /// « Quit » of the status item: the app ends with its last window.
    quitting: bool,
    /// Windows whose views called `dismissWindow()` while their frame was built (`.onChange`).
    dismissed: Vec<WindowId>,
    /// The locale given by `App::locale` or `VEKA_LOCALE`, over the system's.
    locale: Option<String>,
    pending: Vec<(WindowDesc, Element)>,
    groups: Vec<Group>,
    windows: HashMap<WindowId, HostWindow>,
    /// The menus and popovers shown out of their window.
    popups: HashMap<WindowId, popups::Popup>,
    /// The window the pointer moved in last.
    pointer_in: Option<WindowId>,
    error: Option<AppError>,
    exit_after_first_frame: bool,
    backdrop_quality: BackdropQuality,
    control_tuning: veka_ui::ControlTuning,
    vibrance: veka_ui::Vibrance,
    design: Option<DesignCheck>,
    programs: Vec<Program>,
    launch_files: veka_system::LaunchFiles,
    refresher: Refresher,
    watch: Watch,
    /// The menu bar given to the system (macOS), and the window whose `.commands` it shows.
    menu: Option<(WindowId, veka_platform::menu::MenuBar)>,
    /// The kinds of documents (`App::document_group`).
    doc_kinds: Vec<Rc<dyn DocKind>>,
    /// The windows of documents.
    docs: HashMap<WindowId, DocWindow>,
    /// Raised every 30 seconds: time to copy the edited documents.
    backup_due: Arc<AtomicBool>,
    /// A timer runs for the next frame of a slow drift ([`Host::schedule_drift`]).
    drift_timer: FrameTimer,
    /// When the places of the windows are written (`places`), and what wakes the loop for it.
    places_due: Option<u64>,
    places_timer: FrameTimer,
    restore_windows: bool,
    /// [`App::while_launching`], until it is done.
    launching: Option<LaunchStep>,
    on_screens_change: Vec<ScreensChange>,
    /// The screens captured for the windows with `WindowDesc::capture_behind`.
    captures: capture::Captures,
    /// The web pages of the windows, from the first one.
    web: Option<web::Web>,
    #[cfg(debug_assertions)]
    drivable: bool,
    /// The jobs of the test driver (`VEKA_DRIVE`).
    #[cfg(debug_assertions)]
    drive: Option<std::sync::mpsc::Receiver<drive::Job>>,
}

/// A document's window.
struct DocWindow {
    doc: Rc<dyn documents::AnyDoc>,
    kind: usize,
    /// The name of its copy (`Autosave/<backup>.bak`).
    backup: Rc<str>,
    /// The title and edited mark given to the window last.
    shown: Option<(String, bool, Option<PathBuf>)>,
}

/// Hot reload: a thread watches the date of the files and wakes the loop.
struct Watch {
    files: Vec<VkFile>,
    /// One flag per file, raised by the watching thread.
    changed: Vec<Arc<AtomicBool>>,
    on: bool,
}

impl Watch {
    fn start(&mut self, ctx: &dyn PlatformContext) {
        if !self.on || self.files.is_empty() {
            return;
        }
        let Some(waker) = ctx.waker() else { return };
        self.changed = self
            .files
            .iter()
            .map(|_| Arc::new(AtomicBool::new(false)))
            .collect();
        let watched: Vec<(SharedPaths, Arc<AtomicBool>)> = self
            .files
            .iter()
            .zip(&self.changed)
            .map(|(f, c)| (f.paths.clone(), c.clone()))
            .collect();
        let spawned = std::thread::Builder::new()
            .name("veka-vk-watch".into())
            .spawn(move || {
                // The date of each file; a new import is noted without triggering.
                let mut dates: HashMap<PathBuf, Option<SystemTime>> = HashMap::new();
                loop {
                    let mut wake = false;
                    for (paths, flag) in &watched {
                        let paths = paths.lock().map(|p| p.clone()).unwrap_or_default();
                        for path in paths {
                            let now = modified(&path);
                            match dates.insert(path, now) {
                                Some(before) if before != now => flag.store(true, Ordering::Release),
                                _ => {}
                            }
                        }
                        // Still waiting (a lost wake-up): ask again.
                        wake |= flag.load(Ordering::Acquire);
                    }
                    if wake {
                        waker();
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
        if spawned.is_err() {
            eprintln!("Veka .vk: hot reload is unavailable (no thread)");
        }
    }

    /// Reads the flagged files again.
    fn reload(&self) {
        for (file, flag) in self.files.iter().zip(&self.changed) {
            if !flag.swap(false, Ordering::AcqRel) {
                continue;
            }
            match std::fs::read_to_string(&file.path) {
                // An editor may empty the file before writing it: wait for the rest.
                Ok(source) if source.trim().is_empty() => {}
                Ok(source) => {
                    match file.program.reload(&source) {
                        Ok(()) => {
                            file.banner.set(Vec::new());
                        }
                        Err(errors) => {
                            file.banner.set(messages(&errors));
                        }
                    }
                    file.update_paths();
                }
                Err(e) => {
                    file.banner.set(vec![format!("{}: {e}", file.path.display())]);
                }
            }
        }
    }

    /// The errors of the shaders of the last frame; `true` when a banner changed to show them.
    fn shader_errors(&self) -> bool {
        let errors = veka_ui::take_shader_errors();
        if errors.is_empty() {
            return false;
        }
        let mut changed = false;
        for f in &self.files {
            changed |= f.banner.add(&errors);
        }
        changed
    }

    /// An error in a `.vk` action (after a click…).
    fn runtime_errors(&self) {
        if let Some(d) = Program::take_runtime_error() {
            for f in &self.files {
                f.banner.set(vec![d.to_string()]);
            }
        }
        // A `source(…)` read since the last pass: its file is watched too.
        for f in &self.files {
            let known = f.paths.lock().map(|p| p.len()).unwrap_or(0);
            if f.program.imports().len() + 1 != known {
                f.update_paths();
            }
        }
    }
}

impl Host {
    fn open(
        &mut self,
        ctx: &mut dyn PlatformContext,
        mut desc: WindowDesc,
        root: Element,
        group: Option<String>,
        scene: &str,
    ) -> Result<WindowId, AppError> {
        // Known by its name, or by its rank for the windows of the launch.
        let place = self
            .restore_windows
            .then(|| places::restore(&mut desc, group.as_deref().unwrap_or(scene)))
            .flatten();
        // The animation it announces does not play, or the window has no color of its own.
        if ctx.appearance().reduce_motion || desc.is_transparent() {
            desc.first_color = None;
        }
        // Windows shows nothing, or the desktop through a window without a title bar, until the first frame.
        #[cfg(windows)]
        if desc.first_color.is_none() && !desc.is_transparent() && desc.backdrop == SystemBackdrop::None {
            let env = veka_ui::Environment {
                color_scheme: ctx.appearance().scheme,
                ..Default::default()
            };
            desc.first_color = Some(env.color(&veka_ui::Token::WindowBackground.into()));
        }
        // Two frames later, the first one is on screen for sure.
        let first_color = desc.first_color.map(|_| 3);
        let transparent = desc.is_transparent();
        // A window of the app (not a floating panel, not see-through, without a system material) gets
        // the ambient background of its vibrance behind its content.
        let root = if desc.owner.is_none() && !transparent && desc.backdrop == SystemBackdrop::None {
            root.window_ambient_background()
        } else {
            root
        };
        // With a settings window, every window of the app has the command that opens it.
        let root = if desc.owner.is_none() && self.has_settings() {
            root.commands(vec![settings_command()])
        } else {
            root
        };
        let click_through = desc.chrome.is_transparent();
        let activates = desc.activates;
        let level = desc.level;
        let capture_behind = desc.capture_behind;
        #[cfg(windows)]
        if capture_behind {
            // The captured textures are for Direct3D 12.
            veka_render_wgpu::gpu_views::prefer_native_backend();
        }
        let title = desc.title.clone();
        startup::mark("create window");
        let id = ctx.create_window(desc.clone()).map_err(AppError::Platform)?;
        startup::mark("window created");
        let window = ctx.window(id);
        let place = place.map(|(mut place, saved)| {
            place.opened(window, &desc, saved);
            place
        });
        let mut surface = Surface::new(root);
        surface.set_scene_id(scene);
        if transparent {
            let mut env = surface.environment().clone();
            env.background = Color::Clear.into();
            surface.set_environment(env);
        }
        surface.resize(window.size(), window.scale());
        surface.set_waker(window.redraw_requester());
        surface.set_window_info(info_for_views(window.info(), activates));
        if let Some(origin) = window.position() {
            surface.set_window_origin(origin);
        }
        let appearance = ctx.appearance();
        surface.set_system_appearance(appearance.scheme, appearance.accent);
        surface.set_reduce_motion(appearance.reduce_motion);
        surface.set_reduce_transparency(appearance.reduce_transparency);
        surface.set_accessibility_display(
            appearance.increase_contrast,
            appearance.differentiate_without_color,
        );
        surface.set_backdrop_quality(self.backdrop_quality);
        surface.set_control_tuning(self.control_tuning.clone());
        let mut env = surface.environment().clone();
        env.vibrance = self.vibrance;
        surface.set_environment(env);
        let (width, height) = window.pixel_size();
        let frame = FrameInfo {
            width,
            height,
            scale: window.scale(),
        };
        // SAFETY: the renderer is removed (and destroyed) before its window closes.
        let renderer = unsafe { output::Output::open(window, frame, SurfaceOptions { transparent }) };
        let renderer = match renderer {
            Ok(r) => r,
            Err(e) => {
                ctx.close_window(id);
                return Err(AppError::Render(e));
            }
        };
        startup::mark("renderer ready");
        if let Some(name) = &group {
            handles::opened(name, id, window, renderer.gpu());
        }
        window.request_redraw();
        self.windows.insert(
            id,
            HostWindow {
                title,
                place,
                surface,
                renderer,
                stats: Stats::from_env(),
                click_through,
                first_color,
                ime_area: None,
                group,
                floating: None,
                activates,
                level,
                capture_behind,
                transparent,
                web: Vec::new(),
                web_layer: false,
            },
        );
        Ok(id)
    }

    /// Opens, moves, retitles and closes the floating windows the view of `parent` declares.
    fn sync_floating(&mut self, ctx: &mut dyn PlatformContext, parent: WindowId) {
        let Some(declared) = self
            .windows
            .get(&parent)
            .filter(|w| w.floating.is_none())
            .map(|w| w.surface.floating_windows())
        else {
            return;
        };
        let origin = ctx.window(parent).position().unwrap_or(Point::ZERO);
        let gone: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|(_, w)| {
                w.floating
                    .as_ref()
                    .is_some_and(|f| f.parent == parent && !declared.iter().any(|d| d.id == f.decl.id))
            })
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            self.close(ctx, id);
        }
        for d in declared {
            let open = self.windows.iter_mut().find(|(_, w)| {
                w.floating
                    .as_ref()
                    .is_some_and(|f| f.parent == parent && f.decl.id == d.id)
            });
            match open {
                Some((&id, w)) => {
                    let Some(f) = w.floating.as_mut() else { continue };
                    if f.decl.generation != d.generation {
                        w.surface.set_root(d.content.clone());
                        ctx.window(id).request_redraw();
                    }
                    if d.title != f.decl.title {
                        ctx.window(id).set_title(&d.title);
                    }
                    if d.frame != f.decl.frame && d.frame != f.frame {
                        f.frame = d.frame;
                        let screen = Rect::new(
                            origin.x + d.frame.x(),
                            origin.y + d.frame.y(),
                            d.frame.width(),
                            d.frame.height(),
                        );
                        ctx.window(id).set_frame(screen);
                    }
                    f.decl = d;
                }
                None => {
                    let desc = WindowDesc::new(d.title.to_string())
                        .size(d.frame.size)
                        .position(Point::new(origin.x + d.frame.x(), origin.y + d.frame.y()))
                        .owner(parent);
                    let scene = format!("floating-{}", d.title);
                    match self.open(ctx, desc, d.content.clone(), None, &scene) {
                        Ok(id) => {
                            if let Some(w) = self.windows.get_mut(&id) {
                                w.floating = Some(Floating {
                                    parent,
                                    frame: d.frame,
                                    decl: d,
                                });
                            }
                        }
                        Err(e) => eprintln!("Veka: floating window `{}`: {e:?}", d.id),
                    }
                }
            }
        }
    }

    /// The person moved or resized the floating window `id`: its view is told the new frame.
    /// The window moved: what is behind it, given by `.behind_window`, stays where it is on the screen.
    fn place_behind(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        if let Some(w) = self.windows.get_mut(&id)
            && let Some(origin) = ctx.window(id).position()
            && w.surface.set_window_origin(origin)
        {
            ctx.window(id).request_redraw();
        }
    }

    fn floating_moved(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        let Some(f) = self.windows.get(&id).and_then(|w| w.floating.as_ref()) else {
            return;
        };
        let (Some(origin), Some(p)) = (ctx.window(f.parent).position(), ctx.window(id).position()) else {
            return;
        };
        let size = ctx.window(id).size();
        let frame = Rect::new(p.x - origin.x, p.y - origin.y, size.width, size.height);
        let Some(f) = self.windows.get_mut(&id).and_then(|w| w.floating.as_mut()) else {
            return;
        };
        if (frame.x() - f.frame.x()).abs() < 0.5
            && (frame.y() - f.frame.y()).abs() < 0.5
            && (frame.width() - f.frame.width()).abs() < 0.5
            && (frame.height() - f.frame.height()).abs() < 0.5
        {
            return;
        }
        f.frame = frame;
        if let Some(on_move) = f.decl.on_move.clone() {
            on_move(frame);
            let parent = f.parent;
            self.after_input(ctx, parent);
        }
    }

    /// Opens a window for `doc`, of the kind `kind`.
    fn open_document_window(
        &mut self,
        ctx: &mut dyn PlatformContext,
        kind: usize,
        doc: Rc<dyn documents::AnyDoc>,
    ) -> Option<WindowId> {
        let k = self.doc_kinds.get(kind)?.clone();
        let backup: Rc<str> = Rc::from(documents::new_backup_id());
        let root = documents::document_root(&k, doc.clone(), backup.clone());
        let mut desc = k.desc();
        desc.title = documents::window_title(&doc.display_name(), doc.is_edited());
        match self.open(ctx, desc, root, None, places::DOCUMENT) {
            Ok(id) => {
                self.docs.insert(
                    id,
                    DocWindow {
                        doc,
                        kind,
                        backup,
                        shown: None,
                    },
                );
                self.start_backups(ctx);
                Some(id)
            }
            Err(e) => {
                eprintln!("Veka: the document's window did not open: {e}");
                None
            }
        }
    }

    /// File > New: an untitled document of the kind `kind`.
    fn new_document(&mut self, ctx: &mut dyn PlatformContext, kind: usize) {
        let Some(k) = self.doc_kinds.get(kind).cloned() else {
            return;
        };
        self.open_document_window(ctx, kind, k.new_document());
    }

    /// Opens the file `path` as a document (or brings its window to the front if it is open).
    fn open_document(&mut self, ctx: &mut dyn PlatformContext, path: &Path) {
        let same = |p: &Path| std::fs::canonicalize(p).ok() == std::fs::canonicalize(path).ok();
        if let Some((&id, _)) = self
            .docs
            .iter()
            .find(|(_, d)| d.doc.path().is_some_and(|p| same(&p)))
        {
            ctx.window(id).perform(WindowAction::Activate);
            return;
        }
        let kind = self
            .doc_kinds
            .iter()
            .position(|k| k.readable().iter().any(|t| t.matches(path)))
            .unwrap_or(0);
        let Some(k) = self.doc_kinds.get(kind).cloned() else {
            return;
        };
        let doc = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| k.read_bytes(&bytes));
        match doc {
            Ok(doc) => {
                doc.set_path(Some(path.to_path_buf()));
                documents::add_recent(path);
                self.open_document_window(ctx, kind, doc);
            }
            Err(e) => eprintln!("Veka: “{}” could not be opened: {e}", path.display()),
        }
    }

    /// At launch: the copies left by a crash, the files the system asks to open, or a new document.
    fn documents_at_launch(&mut self, ctx: &mut dyn PlatformContext) {
        if self.doc_kinds.is_empty() {
            return;
        }
        // A double-click in the Explorer opens the documents with the app (an installed build).
        #[cfg(windows)]
        if !cfg!(debug_assertions)
            && let (Some(id), Ok(exe)) = (veka_ui::app_id(), std::env::current_exe())
        {
            let types: Vec<(String, Vec<String>)> = self
                .doc_kinds
                .iter()
                .flat_map(|k| k.readable())
                .map(|t| (t.name, t.extensions))
                .collect();
            veka_platform_windows::register_document_types(&id, &exe, &types);
        }
        documents::set_open_types(
            self.doc_kinds
                .iter()
                .flat_map(|k| k.readable())
                .flat_map(|t| t.extensions)
                .collect(),
        );
        for b in documents::take_backups() {
            let Some(k) = self.doc_kinds.get(b.kind).cloned() else {
                continue;
            };
            match k.read_bytes(&b.bytes) {
                Ok(doc) => {
                    doc.set_path(b.path);
                    doc.mark_edited();
                    self.open_document_window(ctx, b.kind, doc);
                }
                Err(e) => eprintln!("Veka: a copy of a document could not be read: {e}"),
            }
        }
        let mut files: Vec<PathBuf> = self.launch_files.borrow().iter().map(PathBuf::from).collect();
        // On Windows, a double-click passes the file as an argument.
        if cfg!(windows) {
            files.extend(
                std::env::args_os()
                    .skip(1)
                    .map(PathBuf::from)
                    .filter(|p| p.is_file()),
            );
        }
        files.dedup();
        for f in files {
            if self
                .doc_kinds
                .iter()
                .any(|k| k.readable().iter().any(|t| t.matches(&f)))
            {
                self.open_document(ctx, &f);
            }
        }
        if self.docs.is_empty() {
            self.new_document(ctx, 0);
        }
    }

    /// A window that draws nothing every frame but moves slowly (waves at rest, its ambient background) gets its next
    /// frame from a timer: the loop sleeps in between instead of drawing at the display's rate.
    fn schedule_drift(&self, ctx: &mut dyn PlatformContext) {
        let now = ctx.now();
        let mut next: Option<Duration> = None;
        for (&id, w) in self.windows.iter().filter(|(_, w)| !w.surface.needs_frame_now()) {
            if Self::drift_due(w, now) {
                // Its frame sets the next timer. A hidden window gets none, and must not keep the loop awake.
                ctx.window(id).request_redraw();
            } else if let Some(delay) = w.surface.next_frame_delay(now) {
                next = Some(next.map_or(delay, |n| n.min(delay)));
            }
        }
        let Some(delay) = next else { return };
        if let Some(waker) = ctx.waker() {
            self.drift_timer.start(now.0, delay, waker);
        }
    }

    /// Whether the drift of `w` is due (its timer rang).
    fn drift_due(w: &HostWindow, now: veka_platform::Instant) -> bool {
        w.surface
            .next_frame_delay(now)
            .is_some_and(|d| d <= Duration::from_millis(2))
    }

    /// Starts the clock of the copies (once): every 30 seconds, it wakes the loop.
    fn start_backups(&mut self, ctx: &mut dyn PlatformContext) {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::AcqRel) {
            return;
        }
        let Some(waker) = ctx.waker() else { return };
        let due = self.backup_due.clone();
        let _ = std::thread::Builder::new()
            .name("veka-autosave".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(30));
                    due.store(true, Ordering::Release);
                    waker();
                }
            });
    }

    /// Copies each edited document (and forgets the copies of the others).
    fn write_backups(&self) {
        for d in self.docs.values() {
            if d.doc.is_edited() {
                if let Err(e) = documents::write_backup(&d.backup, d.kind, &*d.doc) {
                    eprintln!("Veka: no copy of “{}”: {e}", d.doc.display_name());
                }
            } else {
                documents::remove_backup(&d.backup);
            }
        }
    }

    fn close(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        // Its floating windows first.
        let children: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|(_, w)| w.floating.as_ref().is_some_and(|f| f.parent == id))
            .map(|(&c, _)| c)
            .collect();
        for c in children {
            self.close_popups(ctx, c);
            self.windows.remove(&c);
            self.web.iter_mut().for_each(|w| w.closing(c));
            ctx.close_window(c);
        }
        self.close_popups(ctx, id);
        self.place_changed(ctx, id);
        self.write_places();
        handles::closed(id);
        // The renderer first, then the window.
        self.windows.remove(&id);
        self.web.iter_mut().for_each(|w| w.closing(id));
        if let Some(d) = self.docs.remove(&id) {
            documents::remove_backup(&d.backup);
        }
        ctx.close_window(id);
        if self.windows.is_empty() && (self.extra.is_none() || self.quitting) {
            ctx.exit();
        }
    }

    fn input(&mut self, ctx: &mut dyn PlatformContext, id: WindowId, event: InputEvent) {
        let Some(w) = self.windows.get_mut(&id) else {
            return;
        };
        w.surface.set_now(ctx.now());
        w.surface.handle(event);
        self.after_input(ctx, id);
    }

    /// A drag from another app over the window `id`.
    fn external_drag(
        &mut self,
        ctx: &mut dyn PlatformContext,
        id: WindowId,
        event: ExternalDrag,
        offer: DropOffer,
    ) {
        let Some(w) = self.windows.get_mut(&id) else {
            return;
        };
        w.surface.set_now(ctx.now());
        let operation = w.surface.external_drag_offer(event, offer);
        ctx.set_drop_operation(operation);
        self.after_input(ctx, id);
    }

    /// After an event: repaints, runs the window actions, handles the requests.
    fn after_input(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        self.watch.runtime_errors();
        let Some(w) = self.windows.get_mut(&id) else {
            return;
        };
        // A drag that left the window: the system carries it on to other apps.
        if let Some(out) = w.surface.take_external_drag() {
            let operations = w.surface.external_drag_operations();
            if !ctx.window(id).start_drag(drag_data(&out), operations) {
                w.surface.external_drag_ended(None);
            }
        }
        let actions = w.surface.take_window_actions();
        let force_close = w.surface.take_force_close();
        let quit = w
            .surface
            .take_app_commands()
            .contains(&veka_platform::menu::StandardCommand::Quit);
        if w.surface.needs_frame_now() {
            ctx.window(id).request_redraw();
        }
        // After handling: an action may close the window.
        for action in actions {
            ctx.window(id).perform(action);
        }
        if force_close {
            self.close(ctx, id);
            return;
        }
        if quit {
            // « Exit » of the File menu: each window is asked to close, as the system does on macOS.
            let ids: Vec<WindowId> = self.windows.keys().copied().collect();
            for window in ids {
                self.event(ctx, PlatformEvent::CloseRequested { window });
            }
            return;
        }
        self.requests(ctx);
    }

    /// The menu bar of the system (macOS): the menus of the window in front, given again when they change.
    fn sync_menu_bar(&mut self, ctx: &mut dyn PlatformContext, id: WindowId) {
        if !ctx.has_menu_bar() || !ctx.window(id).info().active {
            return;
        }
        let Some(w) = self.windows.get_mut(&id) else {
            return;
        };
        if w.floating.is_some() {
            return;
        }
        let bar = w.surface.menu_bar_for(true);
        if self.menu.as_ref().is_some_and(|(wid, b)| *wid == id && *b == bar) {
            return;
        }
        ctx.set_menu_bar(&bar);
        self.menu = Some((id, bar));
    }

    /// `open_window` and `dismiss_window_id` asked by the views.
    fn requests(&mut self, ctx: &mut dyn PlatformContext) {
        for r in documents::take_requests() {
            match r {
                DocRequest::New => self.new_document(ctx, 0),
                DocRequest::Open => {
                    if let Some(path) = documents::open_dialog() {
                        self.open_document(ctx, &path);
                    }
                }
                DocRequest::OpenPath(path) => self.open_document(ctx, &path),
            }
        }
        for request in veka_ui::window::take_window_requests() {
            match request {
                WindowRequest::Hide(id) => {
                    if let Some(open) = self.find(&id) {
                        self.close_popups(ctx, open);
                        ctx.window(open).set_visible(false);
                    }
                }
                WindowRequest::CaptureBehind(id, capture) => {
                    if let Some(w) = self.find(&id).and_then(|open| self.windows.get_mut(&open)) {
                        #[cfg(windows)]
                        veka_render_wgpu::gpu_views::prefer_native_backend();
                        w.capture_behind = capture;
                    }
                }
                WindowRequest::SetFrame(id, frame) => {
                    if let Some(open) = self.find(&id) {
                        ctx.window(open).set_frame(frame);
                    }
                }
                WindowRequest::SetFrameOn(id, screen, frame) => {
                    if let Some(open) = self.find(&id) {
                        ctx.window(open).set_frame_on(&screen, frame);
                    }
                }
                WindowRequest::Open(id) | WindowRequest::Show(id) => {
                    if let Some(open) = self.find(&id) {
                        ctx.window(open).perform(WindowAction::Activate);
                        // Its content may have changed while it was hidden.
                        ctx.window(open).request_redraw();
                        continue;
                    }
                    let Some((mut desc, root)) = self.declared(&id) else {
                        eprintln!("Veka: `open_window(\"{id}\")`: no window is declared under this name");
                        continue;
                    };
                    // Asked for now: `visible: false` is for the launch.
                    desc.visible = true;
                    if let Err(e) = self.open(ctx, desc, root, Some(id.clone()), &id) {
                        eprintln!(
                            "Veka: `open_window`: {}",
                            match &e {
                                AppError::Platform(e) => e.to_string(),
                                AppError::Render(e) => e.to_string(),
                            }
                        );
                    }
                }
                WindowRequest::Dismiss(id) => {
                    if let Some(open) = self.find(&id) {
                        self.close(ctx, open);
                    }
                }
            }
        }
        self.watch.runtime_errors();
    }

    /// The window open under the name `id`.
    fn find(&self, id: &str) -> Option<WindowId> {
        self.windows
            .iter()
            .find(|(_, w)| w.group.as_deref() == Some(id))
            .map(|(&wid, _)| wid)
    }

    /// True if the app has a Settings window: [`App::settings`] or a `.vk` `window Settings`.
    fn has_settings(&self) -> bool {
        self.groups.iter().any(|g| g.id == SETTINGS_WINDOW)
            || self
                .programs
                .iter()
                .any(|p| p.window_names().iter().any(|n| n == VK_SETTINGS_WINDOW))
    }

    /// The settings and the content of the window declared as `id`: in Rust, then in the `.vk` files, then in
    /// the embedded `.vk` sources.
    fn declared(&self, id: &str) -> Option<(WindowDesc, Element)> {
        if let Some(g) = self.groups.iter().find(|g| g.id == id) {
            return Some((g.desc.clone(), (g.view)()));
        }
        // The Settings… command opens `window Settings` of the `.vk`.
        let name = if id == SETTINGS_WINDOW {
            VK_SETTINGS_WINDOW
        } else {
            id
        };
        let desc_of = |args: Result<veka_lang::WindowArgs, Diagnostic>| -> Result<WindowDesc, String> {
            vk_declared_desc(name, &args.map_err(|e| e.to_string())?)
        };
        for f in &self.watch.files {
            let Some(args) = f.program.window_args(name) else {
                continue;
            };
            let desc = desc_of(args).unwrap_or_else(|e| {
                f.banner.set(vec![e]);
                WindowDesc::new(name)
            });
            return Some((desc, f.program.window_view(name)));
        }
        for p in &self.programs {
            let Some(args) = p.window_args(name) else {
                continue;
            };
            let desc = desc_of(args).unwrap_or_else(|_| WindowDesc::new(name));
            return Some((desc, p.window_view(name)));
        }
        None
    }

    fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent) {
        let Some(event) = self.popup_event(ctx, event) else {
            return;
        };
        let drawn = match event {
            PlatformEvent::RedrawRequested { window } => Some(window),
            _ => None,
        };
        let redraw = drawn.is_some();
        if !self.web_event(ctx, &event) {
            self.handle_event(ctx, event);
        }
        self.notifications(ctx);
        self.file_dialogs(ctx, redraw);
        self.late_requests(ctx, redraw);
        self.close_dismissed(ctx, redraw);
        self.sync_status_item(ctx, false);
        self.sync_captures(ctx);
        self.sync_web(ctx, drawn);
        self.sync_cursor(ctx);
    }

    /// The window the pointer is in shows the cursor its views ask for.
    fn sync_cursor(&self, ctx: &dyn PlatformContext) {
        let Some(over) = self.pointer_in else { return };
        // A menu out of its window belongs to the surface of that window.
        if let Some(w) = self.windows.get(&self.family(over)) {
            ctx.window(over).set_cursor(w.surface.cursor());
        }
    }

    /// Captures the screen behind the windows that ask for it and show, and gives them its picture.
    fn sync_captures(&mut self, ctx: &mut dyn PlatformContext) {
        if self.captures.is_idle() && !self.windows.values().any(|w| w.capture_behind) {
            return;
        }
        let asking: Vec<capture::Asking> = self
            .windows
            .iter()
            .filter(|(_, w)| {
                let env = w.surface.environment();
                w.capture_behind
                    && w.transparent
                    && !env.reduce_transparency
                    && env.backdrop_quality != BackdropQuality::Off
            })
            .filter_map(|(&id, _)| {
                let window = ctx.window(id);
                if !window.is_visible() {
                    return None;
                }
                let (at, size) = (window.position()?, window.size());
                Some(capture::Asking {
                    id,
                    handle: window.window_handle().ok()?.as_raw(),
                    screen: window.screen()?,
                    frame: Rect::new(at.x, at.y, size.width, size.height),
                })
            })
            .collect();
        self.captures.sync(&asking, &veka_ui::window::screens());
        for (&id, w) in &mut self.windows {
            if w.surface.set_behind_window(self.captures.behind(id)) {
                ctx.window(id).request_redraw();
            }
        }
    }

    /// The window requests made outside an input (`.onAppear`, `.onChange`, `App::while_launching`…). Not while
    /// a frame is drawn: the loop is woken, and they are done at the next event.
    fn late_requests(&mut self, ctx: &mut dyn PlatformContext, drawing: bool) {
        if !veka_ui::window::has_window_requests() {
            return;
        }
        if drawing && let Some(wake) = ctx.waker() {
            wake();
            return;
        }
        self.requests(ctx);
    }

    /// Closes the windows dismissed while a frame was built. Not while it is drawn: the loop is woken, and
    /// they close at the next event.
    fn close_dismissed(&mut self, ctx: &mut dyn PlatformContext, drawing: bool) {
        if self.dismissed.is_empty() {
            return;
        }
        if drawing && let Some(wake) = ctx.waker() {
            wake();
            return;
        }
        for id in std::mem::take(&mut self.dismissed) {
            if self.windows.contains_key(&id) {
                self.close(ctx, id);
            }
        }
    }

    /// The status item, when its menu changed (`force`: built again).
    /// Shows the Open and Save dialogs the views asked for (`.file_importer`, `.file_exporter`). Not while
    /// a frame is drawn: the loop is woken, and they open at the next event.
    fn file_dialogs(&mut self, ctx: &mut dyn PlatformContext, drawing: bool) {
        if !veka_ui::has_file_dialog_requests() {
            return;
        }
        if drawing && let Some(wake) = ctx.waker() {
            wake();
            return;
        }
        for request in veka_ui::take_file_dialog_requests() {
            match request {
                veka_ui::FileDialogRequest::Import(r) => {
                    let paths = open_files_dialog(&r.extensions(), "", r.multiple);
                    r.complete(paths.into_iter().map(PathBuf::from).collect());
                }
                veka_ui::FileDialogRequest::Export(r) => {
                    let path = save_file_dialog(&r.default_name, &r.content_type.extensions, "");
                    r.complete(path.map(PathBuf::from));
                }
            }
        }
        self.requests(ctx);
        self.redraw_dirty(ctx);
    }

    /// Shows the notifications the views asked for. Run by `cargo run`, or where the system cannot (an
    /// app not packaged on macOS), they are written to the log instead, and allowed.
    fn notifications(&mut self, ctx: &mut dyn PlatformContext) {
        let requests = veka_ui::take_notification_requests();
        if requests.is_empty() {
            return;
        }
        let app_id = veka_ui::app_id().unwrap_or_else(|| "veka".into());
        let logged = std::env::var_os("CARGO").is_some();
        for request in requests {
            match request {
                veka_ui::NotificationRequest::Authorize => {
                    if logged || !ctx.request_notification_authorization(&app_id) {
                        veka_ui::deliver_notification_authorization(true);
                    }
                }
                veka_ui::NotificationRequest::Post(n) => {
                    if logged || !ctx.post_notification(&app_id, &n) {
                        eprintln!("{}", notification_log_line(&n));
                    }
                }
            }
        }
        self.redraw_dirty(ctx);
    }

    /// Asks a frame of each window whose views changed outside of its own events.
    fn redraw_dirty(&mut self, ctx: &mut dyn PlatformContext) {
        let dirty: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|(_, w)| w.surface.needs_frame_now())
            .map(|(id, _)| *id)
            .collect();
        for id in dirty {
            ctx.window(id).request_redraw();
        }
    }

    fn sync_status_item(&mut self, ctx: &mut dyn PlatformContext, force: bool) {
        let Some(extra) = self.extra.as_mut() else { return };
        if !force && !extra.needs_update() {
            return;
        }
        if let Some(item) = extra.changed() {
            ctx.set_status_item(Some(&item));
        }
    }

    fn handle_event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent) {
        match event {
            PlatformEvent::Resumed => {
                // On the real platforms only: the test driver has windows in memory.
                veka_ui::web::set_web_engine(cfg!(any(windows, target_os = "macos")));
                veka_ui::window::set_screens(ctx.screens());
                if let Some(name) = ctx.app_name() {
                    veka_ui::views::set_app_name(name);
                }
                apply_locale(self.locale.as_deref(), ctx.locale());
                if self.activation != ActivationPolicy::Regular {
                    ctx.set_activation_policy(self.activation);
                }
                if let Some(spec) = self.extra_spec.take() {
                    self.extra = Some(status::Extra::new(&spec));
                    self.sync_status_item(ctx, true);
                }
                for (i, (desc, root)) in std::mem::take(&mut self.pending).into_iter().enumerate() {
                    let id = desc.id.clone();
                    // Named, it opens again by its name once closed.
                    if let Some(id) = id.clone() {
                        let (desc, root) = (desc.clone(), root.clone());
                        self.groups.push(Group {
                            id,
                            desc,
                            view: Rc::new(move || root.clone()),
                        });
                    }
                    if let Err(e) = self.open(ctx, desc, root, id, &format!("window-{}", i + 1)) {
                        self.error = Some(e);
                        ctx.exit();
                        return;
                    }
                }
                self.documents_at_launch(ctx);
                if self.windows.is_empty() && self.extra.is_none() {
                    ctx.exit();
                }
                self.watch.start(ctx);
                #[cfg(debug_assertions)]
                if self.drivable
                    && let Some(folder) = drive::folder()
                    && let Some(waker) = ctx.waker()
                {
                    self.drive = Some(drive::start(folder, waker));
                }
                if let Some(waker) = ctx.waker() {
                    // An image downloaded on another thread wakes the loop for its frame.
                    veka_ui::set_image_waker(Some(waker.clone()));
                    if let Ok(mut w) = self.refresher.waker.lock() {
                        *w = Some(waker.clone());
                    }
                    veka_ui::set_main_thread_waker(Some(waker.clone()));
                    // A GPU view asks for a frame from another thread.
                    veka_render_wgpu::gpu_views::set_waker(waker.clone());
                    // A request made before the windows were open.
                    if self.refresher.requested.load(Ordering::Acquire) {
                        waker();
                    }
                }
            }
            PlatformEvent::OpenFiles { paths } => {
                if !self.doc_kinds.is_empty() {
                    // Links (`veka://…`) are for the views to read, not documents.
                    for p in paths.iter().filter(|p| !p.to_string_lossy().contains("://")) {
                        self.open_document(ctx, p);
                    }
                }
                self.launch_files
                    .borrow_mut()
                    .extend(paths.iter().map(|p| slash(p)));
                // `launchFiles()` changed: the views are evaluated again.
                for p in &self.programs {
                    p.set_model(p.model());
                }
                for (&id, w) in self.windows.iter() {
                    if w.surface.needs_frame_now() {
                        ctx.window(id).request_redraw();
                    }
                }
            }
            PlatformEvent::ScreensChanged { screens } => {
                if veka_ui::window::set_screens(screens) {
                    let screens = veka_ui::window::screens();
                    for f in &self.on_screens_change {
                        f(&screens);
                    }
                    for (&id, w) in self.windows.iter() {
                        if w.surface.needs_frame_now() {
                            ctx.window(id).request_redraw();
                        }
                    }
                }
            }
            // `popup_event` closed the menus.
            PlatformEvent::PressedElsewhere => {}
            PlatformEvent::Wake => {
                #[cfg(debug_assertions)]
                if let Some(jobs) = &self.drive {
                    for job in jobs.try_iter().collect::<Vec<_>>() {
                        job(self, ctx);
                    }
                }
                if self.backup_due.swap(false, Ordering::AcqRel) {
                    self.write_backups();
                }
                self.write_places_if_due(ctx);
                veka_ui::run_main_thread();
                self.watch.reload();
                if self.refresher.take() {
                    for p in &self.programs {
                        p.set_model(p.model());
                    }
                }
                let gpu = veka_render_wgpu::gpu_views::wants_frame();
                let now = ctx.now();
                for (&id, w) in self.windows.iter() {
                    if gpu
                        || w.surface.needs_frame_now()
                        || w.renderer.wants_frame()
                        || Self::drift_due(w, now)
                    {
                        ctx.window(id).request_redraw();
                    }
                }
                self.schedule_drift(ctx);
            }
            PlatformEvent::WindowResized {
                window,
                size,
                width,
                height,
            } => {
                if let Some(w) = self.windows.get_mut(&window) {
                    let scale = ctx.window(window).scale();
                    w.surface.resize(size, scale);
                    w.renderer.resize(FrameInfo { width, height, scale });
                    ctx.window(window).request_redraw();
                }
                self.place_behind(ctx, window);
                self.place_changed(ctx, window);
                self.floating_moved(ctx, window);
            }
            PlatformEvent::WindowMoved { window, .. } => {
                self.place_behind(ctx, window);
                self.place_changed(ctx, window);
                self.floating_moved(ctx, window);
            }
            PlatformEvent::ScaleChanged { window, scale } => {
                if let Some(w) = self.windows.get_mut(&window) {
                    let size = w.surface.size();
                    w.surface.resize(size, scale);
                    ctx.window(window).request_redraw();
                }
            }
            PlatformEvent::RedrawRequested { window } => {
                let Some(w) = self.windows.get_mut(&window) else {
                    return;
                };
                // The platform's time: animations advance up to it. While an animation runs, `needs_frame`
                // stays true and the window draws at each vertical sync.
                let t0 = std::time::Instant::now();
                let area = popups::overlay_area(ctx.window(window), &veka_ui::window::screens());
                w.surface.set_overlay_area(area);
                let _ = w.surface.frame_at(ctx.now());
                // Read now: the next event may be for another window.
                if w.surface.take_force_close() && !self.dismissed.contains(&window) {
                    self.dismissed.push(window);
                }
                let list = w.surface.draw_list();
                if w.click_through {
                    ctx.window(window).set_hit_area(Some(&list.painted_bounds(16)));
                }
                let t1 = std::time::Instant::now();
                w.renderer.set_time(gpu_clock());
                let result = w.renderer.render(list);
                // A shader that does not compile is said on the `.vk` banner (Rust apps: on stderr).
                if self.watch.shader_errors() {
                    ctx.window(window).request_redraw();
                }
                if let Some(design) = &mut self.design {
                    design.run(window, &w.title, &w.surface);
                }
                if let Some(stats) = &mut w.stats {
                    stats.add(window, (t1 - t0).as_secs_f64(), t1.elapsed().as_secs_f64());
                }
                if let Some(regions) = w.surface.take_regions_if_changed() {
                    ctx.window(window).set_regions(&regions);
                }
                if let Some(scheme) = w.surface.take_preferred_color_scheme_if_changed() {
                    ctx.window(window).set_color_scheme(scheme);
                }
                if let Some(d) = self.docs.get_mut(&window) {
                    let now = (d.doc.display_name(), d.doc.is_edited(), d.doc.path());
                    if d.shown.as_ref() != Some(&now) {
                        let pw = ctx.window(window);
                        pw.set_title(&documents::window_title(&now.0, now.1));
                        pw.set_document(now.1, now.2.as_deref());
                        d.shown = Some(now);
                    }
                }
                // Screen readers: the tree of the frame (built only while one listens).
                let surface = &w.surface;
                ctx.window(window)
                    .update_accessibility(&mut || surface.accessibility_update());
                let ime = w.surface.text_input_area();
                if ime != w.ime_area {
                    w.ime_area = ime;
                    ctx.window(window).set_ime_area(ime);
                }
                match result {
                    Ok(()) => {
                        if let Some(left) = w.first_color.as_mut() {
                            *left -= 1;
                            if *left == 0 {
                                w.first_color = None;
                                ctx.window(window).end_first_color();
                            }
                        }
                        // The first frames of the launch, all windows together.
                        static TRACED: AtomicUsize = AtomicUsize::new(0);
                        if startup::enabled() && TRACED.fetch_add(1, Ordering::Relaxed) < 12 {
                            startup::mark(&format!(
                                "frame of “{}” ({:.1} ms view, {:.1} ms gpu)",
                                w.title,
                                (t1 - t0).as_secs_f64() * 1000.0,
                                t1.elapsed().as_secs_f64() * 1000.0
                            ));
                        }
                        // The next step of the launch, now that this frame is on screen.
                        if self.launching.as_mut().is_some_and(|step| !step()) {
                            self.launching = None;
                        }
                        if self.exit_after_first_frame && self.launching.is_none() {
                            ctx.exit();
                        }
                    }
                    // Lost surface (change of screen, sleep…): it is configured again, then retried.
                    Err(RenderError::Lost) => ctx.window(window).request_redraw(),
                    Err(e) => {
                        self.error = Some(AppError::Render(e));
                        ctx.exit();
                    }
                }
                if w.surface.needs_frame_now()
                    || w.renderer.wants_frame()
                    || veka_render_wgpu::gpu_views::wants_frame()
                {
                    ctx.window(window).request_redraw();
                } else {
                    self.schedule_drift(ctx);
                }
                self.sync_floating(ctx, window);
                self.sync_popups(ctx, window);
                self.sync_menu_bar(ctx, window);
            }
            PlatformEvent::AccessibilityAction { window, request } => {
                let Some(w) = self.windows.get_mut(&window) else {
                    return;
                };
                w.surface.set_now(ctx.now());
                w.surface.perform_accessibility_action(request);
                self.after_input(ctx, window);
            }
            PlatformEvent::StatusItemCommand { id } => {
                let quit = self.extra.as_mut().is_some_and(|e| e.perform(id));
                if quit {
                    // As « Quit » of a menu: each window is asked to close, then the app ends.
                    self.quitting = true;
                    let ids: Vec<WindowId> = self.windows.keys().copied().collect();
                    if ids.is_empty() {
                        ctx.exit();
                    }
                    for window in ids {
                        self.handle_event(ctx, PlatformEvent::CloseRequested { window });
                    }
                    return;
                }
                // Its actions may open windows or change what they show.
                self.requests(ctx);
                self.redraw_dirty(ctx);
            }
            PlatformEvent::NotificationAuthorization { granted } => {
                veka_ui::deliver_notification_authorization(granted);
                self.requests(ctx);
                self.redraw_dirty(ctx);
            }
            PlatformEvent::NotificationResponse { response } => {
                veka_ui::deliver_notification_response(&response);
                self.requests(ctx);
                self.redraw_dirty(ctx);
            }
            PlatformEvent::MenuCommand { id } => {
                let Some((window, _)) = self.menu else {
                    return;
                };
                let Some(w) = self.windows.get_mut(&window) else {
                    return;
                };
                w.surface.set_now(ctx.now());
                w.surface.perform_menu_item(id);
                self.after_input(ctx, window);
            }
            PlatformEvent::WindowStateChanged { window, info } => {
                if let Some(w) = self.windows.get_mut(&window) {
                    w.surface.set_window_info(info_for_views(info, w.activates));
                    // The keys go to another window: it does not learn that one is released.
                    if !info.active {
                        w.surface
                            .handle(InputEvent::Modifiers(veka_foundation::Modifiers::NONE));
                    }
                    if w.surface.needs_frame_now() {
                        ctx.window(window).request_redraw();
                    }
                }
                self.place_changed(ctx, window);
                // Another window in front: its menus.
                self.sync_menu_bar(ctx, window);
            }
            PlatformEvent::AppearanceChanged { appearance } => {
                // Windows draws the status icon after the theme of the taskbar.
                if let Some(extra) = self.extra.as_mut() {
                    extra.forget_shown();
                }
                for (&id, w) in self.windows.iter_mut() {
                    w.surface
                        .set_system_appearance(appearance.scheme, appearance.accent);
                    w.surface.set_reduce_motion(appearance.reduce_motion);
                    w.surface.set_reduce_transparency(appearance.reduce_transparency);
                    w.surface.set_accessibility_display(
                        appearance.increase_contrast,
                        appearance.differentiate_without_color,
                    );
                    if w.surface.needs_frame_now() {
                        ctx.window(id).request_redraw();
                    }
                }
            }
            PlatformEvent::CloseRequested { window } => {
                // A floating window: its view decides (`on_close`), and stops declaring it to close it.
                if let Some(f) = self.windows.get(&window).and_then(|w| w.floating.as_ref()) {
                    let parent = f.parent;
                    if let Some(on_close) = f.decl.on_close.clone() {
                        on_close.call();
                    }
                    self.after_input(ctx, parent);
                    return;
                }
                // `.on_close_request` keeps the window open: the view decides.
                let kept = self
                    .windows
                    .get_mut(&window)
                    .is_some_and(|w| w.surface.request_close());
                if kept {
                    self.after_input(ctx, window);
                } else {
                    self.close(ctx, window);
                }
            }
            PlatformEvent::WindowClosed { window } => {
                self.windows.remove(&window);
                if let Some(d) = self.docs.remove(&window) {
                    documents::remove_backup(&d.backup);
                }
            }
            PlatformEvent::PointerMoved { window, position } => {
                self.input(ctx, window, InputEvent::PointerMoved { position })
            }
            PlatformEvent::PointerButton {
                window,
                position,
                button,
                pressed,
                modifiers,
            } => {
                // The held keys first: Shift + click extends a selection.
                self.input(ctx, window, InputEvent::Modifiers(modifiers));
                let button = match button {
                    MouseButton::Primary => PointerButton::Primary,
                    MouseButton::Secondary => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    MouseButton::Other(_) => return,
                };
                let event = if pressed {
                    InputEvent::PointerDown { position, button }
                } else {
                    InputEvent::PointerUp { position, button }
                };
                self.input(ctx, window, event);
            }
            PlatformEvent::PointerLeft { window } => self.input(ctx, window, InputEvent::PointerLeft),
            PlatformEvent::Key {
                window,
                key,
                modifiers,
                pressed,
                repeat,
            } => self.input(
                ctx,
                window,
                InputEvent::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat,
                },
            ),
            PlatformEvent::ModifiersChanged { window, modifiers } => {
                self.input(ctx, window, InputEvent::Modifiers(modifiers));
            }
            PlatformEvent::Char { window, ch } => self.input(ctx, window, InputEvent::Char(ch)),
            PlatformEvent::Scroll {
                window,
                position,
                delta,
                phase,
            } => self.input(
                ctx,
                window,
                InputEvent::Scroll {
                    position,
                    delta,
                    phase,
                },
            ),
            PlatformEvent::Magnify {
                window,
                position,
                delta,
                phase,
            } => self.input(
                ctx,
                window,
                InputEvent::Magnify {
                    position,
                    delta,
                    phase,
                },
            ),
            PlatformEvent::DragOver {
                window,
                position,
                items,
                offer,
            } => self.external_drag(
                ctx,
                window,
                ExternalDrag::Over {
                    position,
                    payload: payload_of(items),
                },
                offer,
            ),
            PlatformEvent::DragLeft { window } => {
                self.external_drag(ctx, window, ExternalDrag::Exited, DropOffer::default());
            }
            PlatformEvent::DragEnded { window, operation } => {
                if let Some(w) = self.windows.get_mut(&window) {
                    w.surface.external_drag_ended(operation);
                    self.after_input(ctx, window);
                }
            }
            PlatformEvent::Dropped {
                window,
                position,
                items,
                offer,
            } => self.external_drag(
                ctx,
                window,
                ExternalDrag::Dropped {
                    position,
                    payload: payload_of(items),
                },
                offer,
            ),
            PlatformEvent::Ime { window, ime } => {
                let Some(w) = self.windows.get_mut(&window) else {
                    return;
                };
                let input = match ime {
                    Ime::Preedit { text, cursor } => TextInput::Compose { text, cursor },
                    Ime::Commit(text) => TextInput::Commit(text),
                };
                if w.surface.text_input(input) {
                    ctx.window(window).request_redraw();
                }
                self.requests(ctx);
            }
        }
    }
}

/// The items of a drag from another app.
fn payload_of(items: Vec<DragData>) -> Payload {
    Payload {
        items: items
            .into_iter()
            .map(|i| match i {
                DragData::Text(t) => DragItem::text(&t),
                DragData::File(p) => DragItem::file(&p.to_string_lossy()),
            })
            .collect(),
    }
}

/// The text and files of a drag, for other apps.
fn drag_data(payload: &Payload) -> Vec<DragData> {
    payload
        .items
        .iter()
        .filter_map(|i| {
            let text = i.as_text()?;
            match &*i.kind {
                veka_ui::views::TEXT_KIND => Some(DragData::Text(text.to_string())),
                veka_ui::views::FILE_KIND => Some(DragData::File(text.into())),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    fn args(source: &str, name: &str) -> veka_lang::WindowArgs {
        let p = Program::new(source);
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        p.window_args(name).expect("declared").expect("valid")
    }

    #[test]
    fn a_vk_settings_window_takes_the_usual_size() {
        let source = "window Settings { Text(\"General\") }\nview App { Text(\"App\") }";
        let p = Program::new(source);
        assert!(p.window_names().iter().any(|n| n == VK_SETTINGS_WINDOW));
        let desc = vk_declared_desc(VK_SETTINGS_WINDOW, &args(source, "Settings")).unwrap();
        assert_eq!(desc.title, "Settings");
        assert_eq!(desc.size, SETTINGS_SIZE);
        assert!(!desc.resizable);
    }

    #[test]
    fn a_vk_settings_window_keeps_its_own_settings() {
        let source = "window Settings(title: \"Preferences\", width: 640, height: 480, resizable: true) { Text(\"A\") }";
        let desc = vk_declared_desc(VK_SETTINGS_WINDOW, &args(source, "Settings")).unwrap();
        assert_eq!(desc.title, "Preferences");
        assert_eq!(desc.size, Size::new(640.0, 480.0));
        assert!(desc.resizable);
        // Another window keeps the plain rules.
        let source = "window Panel { Text(\"A\") }";
        let desc = vk_declared_desc("Panel", &args(source, "Panel")).unwrap();
        assert_ne!(desc.size, SETTINGS_SIZE);
    }
}

/// How a notification is written to the log when it cannot be shown.
fn notification_log_line(n: &veka_ui::Notification) -> String {
    let mut line = format!("Veka: notification \"{}\"", n.title);
    if !n.subtitle.is_empty() {
        line.push_str(&format!(" ({})", n.subtitle));
    }
    if !n.body.is_empty() {
        line.push_str(&format!(": {}", n.body));
    }
    if !n.actions.is_empty() {
        let titles: Vec<&str> = n.actions.iter().map(|a| a.title.as_str()).collect();
        line.push_str(&format!(" [{}]", titles.join(", ")));
    }
    line
}

thread_local! {
    static LOADED_CATALOGS: RefCell<Vec<std::path::PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// Adds the catalog of `path`, once.
fn load_strings_once(path: &std::path::Path) -> Result<(), String> {
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if LOADED_CATALOGS.with(|l| l.borrow().contains(&key)) {
        return Ok(());
    }
    let catalog = veka_ui::StringCatalog::load(path)?;
    veka_ui::add_string_catalog(catalog);
    LOADED_CATALOGS.with(|l| l.borrow_mut().push(key));
    Ok(())
}

/// Puts the language and formats of the system (or `forced`, with the core's formats) in the core.
fn apply_locale(forced: Option<&str>, system: Option<veka_platform::LocaleInfo>) {
    if let Some(id) = forced {
        veka_ui::set_locale_formatter(None);
        veka_ui::set_system_locale(veka_ui::Locale::new(id));
        return;
    }
    let Some(info) = system.filter(|i| !i.identifier.is_empty()) else {
        return;
    };
    let locale = veka_ui::Locale::new(&info.identifier);
    veka_ui::set_system_locale(locale.clone());
    let complete = info.month_names.len() == 12
        && info.month_short_names.len() == 12
        && info.weekday_names.len() == 7
        && info.weekday_short_names.len() == 7;
    if !complete {
        return;
    }
    veka_ui::set_locale_formatter(Some(Rc::new(veka_ui::SystemFormats {
        locale,
        decimal_separator: info.decimal_separator,
        group_separator: info.group_separator,
        month_names: info.month_names,
        month_short_names: info.month_short_names,
        weekday_names: info.weekday_names,
        weekday_short_names: info.weekday_short_names,
        first_weekday: veka_ui::Weekday::from_index(info.first_weekday.into()),
        date_patterns: info.date_patterns,
        time_patterns: info.time_patterns,
        am: info.am,
        pm: info.pm,
    })));
}

#[cfg(test)]
mod notification_tests {
    use super::*;

    #[test]
    fn a_notification_is_written_to_the_log_in_one_line() {
        let n = veka_ui::Notification::new("Export done", "photos.zip is ready.")
            .subtitle("Photos")
            .action("show", "Show")
            .action("later", "Later");
        assert_eq!(
            notification_log_line(&n),
            "Veka: notification \"Export done\" (Photos): photos.zip is ready. [Show, Later]"
        );
    }
}

#[cfg(test)]
mod host_system_tests {
    use super::*;

    struct Host;

    impl veka_lang::System for Host {
        fn call(&self, _name: &str, _args: &[Val]) -> Option<Result<Val, String>> {
            None
        }

        fn view(
            &self,
            name: &str,
            _args: &[(Option<String>, Val)],
            _children: Vec<veka_ui::Element>,
        ) -> Option<Result<veka_ui::Element, String>> {
            (name == "host.Page").then(|| Err("the host's page".into()))
        }
    }

    #[test]
    fn the_host_app_gives_its_own_views() {
        let system = HostThenFiles {
            host: Some(Rc::new(Host)),
            files: Rc::new(system()),
        };
        let view = |name| veka_lang::System::view_in(&system, name, &[], Vec::new(), None).map(|r| r.err());
        assert_eq!(view("host.Page"), Some(Some("the host's page".to_string())));
        // Anything else is still a plugin's view (none here).
        assert_eq!(view("other.Page"), None);
    }
}

#[cfg(test)]
mod banner_tests {
    use super::Banner;

    /// Seen on a real Mac: a bad `args:` value beside a shader in error rebuilt the view at every frame,
    /// the banner going from one message to the other.
    #[test]
    fn errors_of_different_frames_add_up() {
        let banner = Banner::default();
        let (args, compile) = ("args".to_string(), "compile".to_string());
        assert!(banner.add(&[args.clone(), compile.clone()]));
        assert!(!banner.add(std::slice::from_ref(&compile)));
        assert!(!banner.add(&[args]));
        assert!(!banner.add(&[compile]));
    }
}

#[cfg(test)]
mod frame_timer_tests {
    use super::*;
    use std::sync::mpsc;

    /// Seen on a real Mac: a dock with waves fell to 9 pictures a second beside a window whose background drifts.
    #[test]
    fn a_long_wait_does_not_hold_back_a_short_one() {
        let timer = FrameTimer::default();
        let (rung, rings) = mpsc::channel();
        let waker = |name: &'static str| -> veka_platform::Waker {
            let rung = Mutex::new(rung.clone());
            Arc::new(move || rung.lock().unwrap().send(name).unwrap())
        };
        timer.start(0, Duration::from_millis(400), waker("long"));
        timer.start(0, Duration::from_millis(20), waker("short"));
        // A wait that ends later than the one in progress starts nothing.
        timer.start(0, Duration::from_millis(300), waker("useless"));
        assert_eq!(rings.recv(), Ok("short"));
        // The next one starts, though the long one is still there.
        timer.start(20_000_000, Duration::from_millis(20), waker("next"));
        assert_eq!(rings.recv(), Ok("next"));
        assert_eq!(rings.recv(), Ok("long"));
        assert!(rings.recv_timeout(Duration::from_millis(50)).is_err());
    }
}
