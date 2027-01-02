//! # Veka Platform
//!
//! The traits of the Platform layer: windows, input, clock. No implementation here, and no call to the
//! system: each OS has its crate (`veka-platform-windows`, `veka-platform-macos`).
//!
//! The principle: the platform owns the event loop ([`Platform::run`]) and calls the app
//! ([`PlatformApp::event`]) with a context ([`PlatformContext`]) that can create windows, read the time and
//! quit. All sizes and positions are in **logical points** (independent of the screen); the scale (`scale`)
//! gives the number of pixels per point.

pub use accesskit;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
pub use veka_foundation::menu;
pub use veka_foundation::{
    Color, ColorScheme, Cursor, DropOffer, DropOperation, DropOperations, Instant, Key, Modifiers,
    Notification, NotificationAction, NotificationResponse, Point, Rect, RegionKind, Screen, ScrollPhase,
    Size, Vector, WindowAction, WindowControl, WindowInfo, WindowLevel, WindowRegion,
};

/// The appearance chosen in the system's settings.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Appearance {
    /// Light or dark mode of the apps.
    pub scheme: ColorScheme,
    /// Accent color, if the system has one.
    pub accent: Option<Color>,
    /// "Reduce motion" (macOS: Accessibility > Display; Windows: Accessibility > Visual effects > Animation
    /// effects off).
    pub reduce_motion: bool,
    /// "Reduce transparency" (macOS: Accessibility > Display; Windows: Personalization > Colors >
    /// Transparency effects off).
    pub reduce_transparency: bool,
    /// "Increase contrast" (macOS: Accessibility > Display; Windows: a contrast theme).
    pub increase_contrast: bool,
    /// "Differentiate without color" (macOS: Accessibility > Display; Windows has none).
    pub differentiate_without_color: bool,
}

/// The language and formats the user chose in the settings of the system (macOS: Language & Region;
/// Windows: Time & language > Region).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LocaleInfo {
    /// BCP 47 (`"fr-FR"`).
    pub identifier: String,
    pub decimal_separator: String,
    pub group_separator: String,
    /// The 12 months, from January, and their short names.
    pub month_names: Vec<String>,
    pub month_short_names: Vec<String>,
    /// The 7 days, from Monday, and their short names.
    pub weekday_names: Vec<String>,
    pub weekday_short_names: Vec<String>,
    /// 0 (Monday) to 6 (Sunday).
    pub first_weekday: u8,
    /// Patterns of dates (`d`, `dd`, `M`, `MM`, `MMM`, `MMMM`, `y`, `yy`, `yyyy`, `EEE`, `EEEE`, text
    /// between `'`): numeric, abbreviated, long, complete.
    pub date_patterns: [String; 4],
    /// Patterns of times (`H`, `HH`, `h`, `hh`, `mm`, `ss`, `a`): without and with seconds.
    pub time_patterns: [String; 2],
    pub am: String,
    pub pm: String,
}

/// The icon of the app in the menu bar of macOS or the notification area of Windows, with its menu
/// (SwiftUI's `MenuBarExtra`).
#[derive(Debug, Clone, PartialEq)]
pub struct StatusItem {
    /// Shown when there is no icon (macOS), and as the tooltip.
    pub title: String,
    pub icon: Option<StatusIcon>,
    /// Its lines; a chosen one comes back as [`PlatformEvent::StatusItemCommand`].
    pub menu: menu::Menu,
}

/// The picture of a [`StatusItem`]: RGBA pixels, drawn in black with alpha. macOS uses it as a template
/// (it takes the color of the menu bar); Windows draws it in white or black after the theme.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Whether the app shows in the Dock of macOS and its app switcher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ActivationPolicy {
    /// In the Dock, with a menu bar: an ordinary app.
    #[default]
    Regular,
    /// Not in the Dock: an app of the menu bar (`menu_bar_extra`), whose windows still open in front.
    Accessory,
}

/// An error of a platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// This platform cannot do this yet (for example a `Chrome` not built yet).
    Unsupported(String),
    /// A call to the system failed, with its message.
    Os(String),
}

impl std::fmt::Display for PlatformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlatformError::Unsupported(m) => write!(f, "not supported: {m}"),
            PlatformError::Os(m) => write!(f, "system error: {m}"),
        }
    }
}

impl std::error::Error for PlatformError {}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// Identifier of a window, unique for the whole life of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u64);

/// Decoration of a window.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Chrome {
    /// The system's title bar and buttons.
    #[default]
    System,
    /// Hidden bar: macOS keeps the traffic lights, Windows keeps the border.
    Hidden,
    /// No decoration from the system: Veka draws everything.
    Custom {
        /// Transparent window background.
        transparent: bool,
        /// Drop shadow asked of the system.
        shadow: bool,
        /// Corner radius asked of the system (in points).
        corner_radius: f32,
    },
}

impl Chrome {
    /// Opaque `Custom`, with a shadow and rounded corners.
    pub const fn custom() -> Self {
        Chrome::Custom {
            transparent: false,
            shadow: true,
            corner_radius: 8.0,
        }
    }

    /// Transparent `Custom`: the desktop shows where Veka draws nothing.
    pub const fn transparent() -> Self {
        Chrome::Custom {
            transparent: true,
            shadow: false,
            corner_radius: 0.0,
        }
    }

    /// The window lets what is behind it show.
    pub const fn is_transparent(&self) -> bool {
        matches!(
            self,
            Chrome::Custom {
                transparent: true,
                ..
            }
        )
    }
}

/// The system's material behind the content of the window. The desktop shows only through it: a glass of Veka
/// reads only what Veka draws. Veka draws over it, on a transparent background.
///
/// | Valeur | Windows 11 | macOS |
/// |---|---|---|
/// | `Mica` | Mica | window background (`underWindowBackground`) |
/// | `MicaAlt` | Mica Alt (tabs) | sidebar (`sidebar`) |
/// | `Acrylic` | Acrylic (transient windows) | HUD (`hudWindow`) |
///
/// No effect on Windows 10 (the background stays the window's) and when "Reduce transparency" is on in macOS
/// (the system then gives a plain tone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SystemBackdrop {
    #[default]
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

/// What it takes to create a window.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowDesc {
    /// The name `open_window`, `show_window`, `hide_window` and `set_window_frame` know it by. `None`: a
    /// window opened at launch has none, one of `App::window_group` has the name it was declared with.
    pub id: Option<String>,
    pub title: String,
    /// Size of the content, in points.
    pub size: Size,
    /// The smallest size of the content, in points.
    pub min_size: Option<Size>,
    pub resizable: bool,
    pub chrome: Chrome,
    /// Width of the resizing edges, in points (windows without the system's decoration).
    pub resize_margin: f32,
    /// The system's material behind the content.
    pub backdrop: SystemBackdrop,
    /// Where the content's top-left corner goes on the screen, in points from the top-left of the main
    /// screen. `None`: where the system puts new windows.
    pub position: Option<Point>,
    /// A window this one belongs to: it stays in front of it (a floating panel of a view). Ignored where
    /// the platform does not know how.
    pub owner: Option<WindowId>,
    /// macOS, with a hidden title bar: the top-left corner of the close button, in points from the
    /// window's top-left corner; the other two follow. For a window that draws its own toolbar, taller
    /// than the title bar. `None`: where the system puts them. Ignored elsewhere.
    pub window_buttons: Option<Point>,
    /// The color of the window until its first frame, for an app that opens on an animation of its own
    /// color. `None`: the system's. With « reduce motion », the animation does not play: Veka ignores it.
    pub first_color: Option<Color>,
    /// Where it stands among the windows of every app.
    pub level: WindowLevel,
    /// `false`: a click works in the window without taking the keyboard from the app in use, and showing
    /// it does not either (a dock, a bar). Nothing can be typed in it.
    pub activates: bool,
    /// `false`: not in the taskbar nor in Alt+Tab (Windows), nor in Mission Control, the window cycle and
    /// the Window menu (macOS).
    pub in_task_switcher: bool,
    /// `false`: it opens hidden, until `show_window`.
    pub visible: bool,
    /// `true`: Veka captures the screen behind the window while it shows, and its glass, its Abstract Waves and
    /// its blurred materials bend it (a transparent window only). Off by default, because of what it costs:
    ///
    /// - macOS asks the user for the permission to record the screen, and asks again from time to time. Without
    ///   it, or before macOS 12.3, the window keeps what it has: give a panel that fills its window
    ///   a [`SystemBackdrop`] too.
    /// - Windows asks nothing, but the window is then missing from the screenshots and from a shared screen.
    /// - It uses the GPU each time something changes behind the window.
    ///
    /// An app that has the picture of the desktop gives it instead, with `.behind_window`, which wins.
    pub capture_behind: bool,
    /// Whether it opens next time with the size and the place it was left with. `None`: an ordinary window does, and
    /// not one with a [`position`](Self::position), one that does not take the keyboard, or one of another level.
    pub restores_frame: Option<bool>,
    /// It opens maximized.
    pub maximized: bool,
}

impl WindowDesc {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            size: Size::new(480.0, 320.0),
            min_size: None,
            resizable: true,
            chrome: Chrome::System,
            resize_margin: 6.0,
            backdrop: SystemBackdrop::None,
            position: None,
            owner: None,
            window_buttons: None,
            first_color: None,
            level: WindowLevel::Normal,
            activates: true,
            in_task_switcher: true,
            visible: true,
            capture_behind: false,
            restores_frame: None,
            maximized: false,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn level(mut self, level: WindowLevel) -> Self {
        self.level = level;
        self
    }

    pub fn activates(mut self, activates: bool) -> Self {
        self.activates = activates;
        self
    }

    pub fn in_task_switcher(mut self, shown: bool) -> Self {
        self.in_task_switcher = shown;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// See the field of the same name for what it costs.
    pub fn capture_behind(mut self, capture: bool) -> Self {
        self.capture_behind = capture;
        self
    }

    /// `false`: always the size and the place given here. `true`: those it was left with, even for a window with a
    /// position, which is then only the first one.
    pub fn restores_frame(mut self, restores: bool) -> Self {
        self.restores_frame = Some(restores);
        self
    }

    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    pub fn first_color(mut self, color: Color) -> Self {
        self.first_color = Some(color);
        self
    }

    pub fn window_buttons(mut self, at: Point) -> Self {
        self.window_buttons = Some(at);
        self
    }

    pub fn position(mut self, position: Point) -> Self {
        self.position = Some(position);
        self
    }

    pub fn owner(mut self, owner: WindowId) -> Self {
        self.owner = Some(owner);
        self
    }

    /// The content is drawn on a transparent background (transparent window or system material).
    pub fn is_transparent(&self) -> bool {
        self.chrome.is_transparent() || self.backdrop != SystemBackdrop::None
    }

    pub fn backdrop(mut self, backdrop: SystemBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn min_size(mut self, size: Size) -> Self {
        self.min_size = Some(size);
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn chrome(mut self, chrome: Chrome) -> Self {
        self.chrome = chrome;
        self
    }

    pub fn resize_margin(mut self, margin: f32) -> Self {
        self.resize_margin = margin;
        self
    }
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Primary,
    Secondary,
    Middle,
    Other(u16),
}

/// An IME event (step 9).
#[derive(Debug, Clone, PartialEq)]
pub enum Ime {
    /// The text being composed, underlined in the field (empty: the composition is cancelled). `cursor`: the
    /// selection in this text, in bytes.
    Preedit {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    /// The chosen text, which replaces the composition.
    Commit(String),
}

/// What goes between apps in a drag and drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragData {
    /// A text.
    Text(String),
    /// A file, by its path.
    File(std::path::PathBuf),
}

/// An event sent by the platform to the app.
#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    /// The loop starts: this is the time to create the windows.
    Resumed,
    /// The system asks to open these files (a double click on a document of the app). macOS sends them this
    /// way, at launch as well as while the app runs; Windows passes them as arguments. A link of the app's
    /// own scheme (`veka://…`) comes the same way, as it is.
    OpenFiles {
        paths: Vec<std::path::PathBuf>,
    },
    /// The new size of the content. `size` in points; `width` and `height` in pixels.
    WindowResized {
        window: WindowId,
        size: Size,
        width: u32,
        height: u32,
    },
    /// A new scale (the window changed screens, or the user changed the zoom).
    ScaleChanged {
        window: WindowId,
        scale: f32,
    },
    /// The user wants to close the window. Nothing happens until the app closes it.
    CloseRequested {
        window: WindowId,
    },
    /// Maximized, full screen, active: see [`WindowInfo`].
    WindowStateChanged {
        window: WindowId,
        info: WindowInfo,
    },
    /// The window moved: `position` is its content's top-left corner on the screen, in points (see
    /// [`WindowDesc::position`]).
    WindowMoved {
        window: WindowId,
        position: Point,
    },
    /// The window was destroyed.
    WindowClosed {
        window: WindowId,
    },
    /// The window must be drawn.
    RedrawRequested {
        window: WindowId,
    },
    PointerMoved {
        window: WindowId,
        position: Point,
    },
    PointerButton {
        window: WindowId,
        position: Point,
        button: MouseButton,
        pressed: bool,
        /// The modifier keys held during the click (Shift + click, ⌘ + click).
        modifiers: Modifiers,
    },
    /// The pointer left the window.
    PointerLeft {
        window: WindowId,
    },
    /// The wheel or the trackpad (step 10). `delta`: how far to scroll, in points (positive `y` toward the
    /// bottom of the content, positive `x` to the right), with the system's "natural" direction already
    /// applied.
    Scroll {
        window: WindowId,
        position: Point,
        delta: Vector,
        phase: ScrollPhase,
    },
    /// A pinch on the trackpad (macOS), or ⌃ + wheel (Windows: a precision touchpad's pinch comes so).
    /// `delta`: the change of scale (0.1: 10 % bigger).
    Magnify {
        window: WindowId,
        position: Point,
        delta: f32,
        phase: ScrollPhase,
    },
    /// A drag from another app came over the window, or moved on it. The app says whether it takes it
    /// there, and what a drop would do, with [`PlatformContext::set_drop_operation`].
    DragOver {
        window: WindowId,
        position: Point,
        items: Vec<DragData>,
        offer: DropOffer,
    },
    /// The drag from another app left the window, or was cancelled.
    DragLeft {
        window: WindowId,
    },
    /// The drag from another app was dropped at `position`.
    Dropped {
        window: WindowId,
        position: Point,
        items: Vec<DragData>,
        offer: DropOffer,
    },
    /// The drag that [`PlatformWindow::start_drag`] carried out of the window is over: what the drop did, or
    /// `None` when it was cancelled or refused.
    DragEnded {
        window: WindowId,
        operation: Option<DropOperation>,
    },
    /// The modifier keys held changed (Shift, Ctrl, Alt or ⌥, ⌘), even during a press or a drag.
    ModifiersChanged {
        window: WindowId,
        modifiers: Modifiers,
    },
    /// A key pressed or released (step 9). `repeat`: a held key repeats.
    Key {
        window: WindowId,
        key: Key,
        modifiers: Modifiers,
        pressed: bool,
        repeat: bool,
    },
    /// A typed character, after the dead keys (`^` then `e` gives `ê`). Never a control character: Enter,
    /// Tab, Backspace… come only as [`Key`](PlatformEvent::Key).
    Char {
        window: WindowId,
        ch: char,
    },
    /// The composition of an IME (Japanese, Chinese, Korean…): the current text, then the chosen text.
    Ime {
        window: WindowId,
        ime: Ime,
    },
    /// The user changed the light or dark mode or the accent color of the system.
    AppearanceChanged {
        appearance: Appearance,
    },
    /// A screen was plugged in, unplugged, moved or resized, or the area the system leaves free changed:
    /// all the screens, as [`PlatformContext::screens`].
    ScreensChanged {
        screens: Vec<Screen>,
    },
    /// The mouse was pressed in a window of another app, or on the desktop: see
    /// [`PlatformContext::watch_presses`].
    PressedElsewhere,
    /// Another thread called the [`Waker`] of the loop (a file read again, a finished task…).
    Wake,
    /// A line of the menu bar given by [`PlatformContext::set_menu_bar`] was chosen: its `id`.
    MenuCommand {
        id: u32,
    },
    /// A line of the menu of the [`StatusItem`] was chosen: its `id`.
    StatusItemCommand {
        id: u32,
    },
    /// The answer to [`PlatformContext::request_notification_authorization`].
    NotificationAuthorization {
        granted: bool,
    },
    /// The user clicked a notification of the app, or one of its buttons.
    NotificationResponse {
        response: NotificationResponse,
    },
    /// A screen reader (VoiceOver, Narrator) asks something of a view of the window: click it, focus it,
    /// increase it… (see [`PlatformWindow::update_accessibility`]).
    AccessibilityAction {
        window: WindowId,
        request: accesskit::ActionRequest,
    },
}

/// Wakes the loop from any thread: it receives a [`PlatformEvent::Wake`]. Several close calls may give only
/// one event.
pub type Waker = std::sync::Arc<dyn Fn() + Send + Sync>;

/// An open window. Its `raw-window-handle` handles serve the renderer.
pub trait PlatformWindow: HasWindowHandle + HasDisplayHandle {
    fn id(&self) -> WindowId;
    /// Size of the content, in points.
    fn size(&self) -> Size;
    /// Size of the content, in pixels.
    fn pixel_size(&self) -> (u32, u32);
    /// Pixels per point (1.0 at 100 %, 1.5 at 150 %, 2.0 on a Retina screen).
    fn scale(&self) -> f32;
    fn set_title(&self, title: &str);
    /// The window shows a document: `edited` (the dot in the close button on macOS) and its file (the
    /// icon in the title bar on macOS). Windows shows nothing more: the app marks the title itself.
    fn set_document(&self, edited: bool, path: Option<&std::path::Path>) {
        let _ = (edited, path);
    }
    /// Asks for a `RedrawRequested` (grouped with the other requests).
    fn request_redraw(&self);
    /// A function that asks for a redraw, to keep elsewhere (for example in a `Surface`). It must be called
    /// on the thread of the loop.
    fn redraw_requester(&self) -> Box<dyn Fn() + 'static>;
    /// The areas of the window for the system (drag, buttons). See [`WindowRegion`].
    fn set_regions(&self, regions: &[WindowRegion]);
    /// The light or dark mode of the window itself (the system's title bar); `None`: the system's.
    fn set_color_scheme(&self, scheme: Option<ColorScheme>) {
        let _ = scheme;
    }
    /// The first frames are on screen: the window goes back to the system's color, after
    /// [`WindowDesc::first_color`].
    fn end_first_color(&self) {}
    /// Transparent window: the areas where Veka draws, in points. Elsewhere, clicks go to the windows below.
    /// `None`: the whole window takes clicks.
    fn set_hit_area(&self, area: Option<&[Rect]>) {
        let _ = area;
    }
    /// The area of the text being edited, in points, to place the IME's window right below. `None`: nothing
    /// takes text, and the IME can be turned off.
    fn set_ime_area(&self, area: Option<Rect>) {
        let _ = area;
    }
    /// The cursor of the mouse over the content, while the pointer is in the window. Over a web page, the
    /// page's own one shows.
    fn set_cursor(&self, cursor: Cursor) {
        let _ = cursor;
    }
    /// Starts a drag of `items` to other apps, from the press in progress in the window (the pointer left
    /// the window while dragging a view); a drop can do one of `operations`, and
    /// [`PlatformEvent::DragEnded`] tells which. Returns `false` when the platform does not know how.
    fn start_drag(&self, items: Vec<DragData>, operations: DropOperations) -> bool {
        let _ = (items, operations);
        false
    }
    /// Where the content's top-left corner is on the screen, in points (see [`WindowDesc::position`]);
    /// `None` where the platform does not know.
    fn position(&self) -> Option<Point> {
        None
    }
    /// The id of the [`Screen`] the window is on; `None` where the platform does not know.
    fn screen(&self) -> Option<String> {
        None
    }
    /// Its content's frame on the screen, to open it there again. `None` while it is maximized (where the system keeps
    /// its normal size aside), minimized or in full screen.
    fn normal_frame(&self) -> Option<Rect> {
        let info = self.info();
        if info.fullscreen {
            return None;
        }
        Some(Rect {
            origin: self.position()?,
            size: self.size(),
        })
    }
    /// Moves and sizes the content to `frame`, in points on the screen (see [`WindowDesc::position`]).
    fn set_frame(&self, frame: Rect) {
        let _ = frame;
    }
    /// As [`PlatformWindow::set_frame`], with `frame` in the coordinates of the screen of this id (see
    /// [`Screen`]). On a screen that is gone, as `set_frame`.
    fn set_frame_on(&self, screen: &str, frame: Rect) {
        let _ = screen;
        self.set_frame(frame);
    }
    /// Shows the window, in front of those of its level (and gives it the keyboard, unless it was made
    /// with [`WindowDesc::activates`] off), or hides it without closing it.
    fn set_visible(&self, visible: bool) {
        let _ = visible;
    }
    fn is_visible(&self) -> bool {
        true
    }
    /// The current state (maximized, full screen, active).
    fn info(&self) -> WindowInfo;
    /// Gives the window's tree to the screen reader, if one is listening: `tree` is called only then (it
    /// gives the whole tree: [`Surface::accessibility_update`] in Veka). Call it after each frame.
    ///
    /// [`Surface::accessibility_update`]: https://docs.rs/veka-ui
    fn update_accessibility(&self, _tree: &mut dyn FnMut() -> accesskit::TreeUpdate) {}
    /// Acts on the window. An action that the platform cannot do yet is ignored.
    fn perform(&self, action: WindowAction);
}

/// What the app can ask of the platform during an event.
pub trait PlatformContext {
    fn create_window(&mut self, desc: WindowDesc) -> Result<WindowId>;
    /// The window `id`. Panics if it does not exist (or no longer does).
    fn window(&self, id: WindowId) -> &dyn PlatformWindow;
    fn close_window(&mut self, id: WindowId);
    /// The screens of the computer, the main one first. Empty where the platform does not know.
    fn screens(&self) -> Vec<Screen> {
        Vec::new()
    }
    /// The platform's monotonic clock.
    fn now(&self) -> Instant;
    /// Leaves the loop after the current event.
    fn exit(&mut self);
    /// The light or dark mode and the accent color of the system.
    fn appearance(&self) -> Appearance {
        Appearance::default()
    }
    /// The language and formats of the system, when the platform reads them.
    fn locale(&self) -> Option<LocaleInfo> {
        None
    }
    /// During a [`PlatformEvent::DragOver`] or [`PlatformEvent::Dropped`]: what the drop does there, one of
    /// those [allowed](DropOffer::allowed) (the system shows its cursor). `None`: no view takes the drag.
    fn set_drop_operation(&mut self, operation: Option<DropOperation>) {
        let _ = operation;
    }
    /// What wakes the loop from another thread, if the platform can.
    fn waker(&self) -> Option<Waker> {
        None
    }
    /// Whether the app wants to know that the mouse is pressed out of its windows
    /// ([`PlatformEvent::PressedElsewhere`]): to close a menu of a window that never has the keyboard.
    fn watch_presses(&mut self, watch: bool) {
        let _ = watch;
    }
    /// Puts `event` after the ones waiting, as if the system had sent it: the whole chain of the app sees it.
    /// Used by the test driver of development builds (`cargo xtask drive`).
    fn post_event(&mut self, event: PlatformEvent) {
        let _ = event;
    }
    /// Whether the system has a menu bar of its own for the app (macOS): the app gives it its menus with
    /// [`PlatformContext::set_menu_bar`]. Elsewhere, the app draws them (`MenuBar`).
    fn has_menu_bar(&self) -> bool {
        false
    }
    /// The menu bar of the system, now. A chosen line comes back as [`PlatformEvent::MenuCommand`]; the
    /// lines of a [`menu::StandardCommand`] the system knows (Hide, Quit, Minimize…) it runs itself.
    fn set_menu_bar(&mut self, bar: &menu::MenuBar) {
        let _ = bar;
    }
    /// The icon of the app in the menu bar (macOS) or the notification area (Windows), now; `None`
    /// removes it.
    fn set_status_item(&mut self, item: Option<&StatusItem>) {
        let _ = item;
    }
    /// Asks the user whether the app `app_id` may post notifications; the answer comes back as
    /// [`PlatformEvent::NotificationAuthorization`]. False when this platform cannot post them (an app not
    /// packaged, for example): nothing comes back.
    fn request_notification_authorization(&mut self, app_id: &str) -> bool {
        let _ = app_id;
        false
    }
    /// Shows `notification` of the app `app_id`; a click comes back as
    /// [`PlatformEvent::NotificationResponse`]. False when this platform cannot post it.
    fn post_notification(&mut self, app_id: &str, notification: &Notification) -> bool {
        let _ = (app_id, notification);
        false
    }
    /// Whether the app shows in the Dock (macOS). Elsewhere, nothing to do: a Windows app without a window
    /// has no button in the taskbar.
    fn set_activation_policy(&mut self, policy: ActivationPolicy) {
        let _ = policy;
    }
    /// The name of the app, as the system shows it (`None`: not known).
    fn app_name(&self) -> Option<String> {
        None
    }
}

/// The app, as the platform sees it.
pub trait PlatformApp {
    fn event(&mut self, ctx: &mut dyn PlatformContext, event: PlatformEvent);
}

/// A platform: it owns the event loop.
pub trait Platform {
    /// Starts the loop and returns only at the end of the app.
    fn run(self, app: Box<dyn PlatformApp>) -> Result<()>;
}
