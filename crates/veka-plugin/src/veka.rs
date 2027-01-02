#![doc = r" The types and the table of `veka.h` for a plugin in Rust (`veka_api.h` in C): copied from the"]
#![doc = r" sources of `veka-ffi` by `cargo xtask header`. Do not edit by hand."]
#![allow(missing_docs, non_camel_case_types, clippy::all, rustdoc::all)]
use std::ffi::{c_char, c_void};
#[doc = " A trait of `veka_accessibility_add_traits` (combine them with `|`)."]
pub const VEKA_TRAIT_BUTTON: u32 = 1;
pub const VEKA_TRAIT_HEADER: u32 = 1 << 1;
pub const VEKA_TRAIT_SELECTED: u32 = 1 << 2;
pub const VEKA_TRAIT_LINK: u32 = 1 << 3;
pub const VEKA_TRAIT_IMAGE: u32 = 1 << 4;
pub const VEKA_TRAIT_STATIC_TEXT: u32 = 1 << 5;
pub const VEKA_TRAIT_TOGGLE: u32 = 1 << 6;
pub const VEKA_TRAIT_MODAL: u32 = 1 << 7;
pub const VEKA_TRAIT_SEARCH_FIELD: u32 = 1 << 8;
pub const VEKA_TRAIT_UPDATES_FREQUENTLY: u32 = 1 << 9;
#[doc = " What becomes of the views inside one made an element (`veka_accessibility_element`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAccessibilityChildren {
    #[doc = " They are not read: the element says only its own label."]
    Ignore,
    #[doc = " Their texts make the element's label."]
    Combine,
    #[doc = " They stay elements of their own, inside this one."]
    Contain,
}
#[doc = " A swipe up (`increment` true) or down on an adjustable element."]
pub type VekaAdjustFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, increment: bool, user: *mut c_void)>;
#[doc = " A node of the tree given to screen readers (`veka_host_accessibility_nodes`), for hosts that add it to"]
#[doc = " their own. The texts stay valid until the next call."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaAccessNode {
    pub id: u64,
    #[doc = " The node it is in (0: the root)."]
    pub parent: u64,
    #[doc = " What it is: \"Button\", \"Label\", \"Slider\"… (AccessKit's roles)."]
    pub role: *const c_char,
    pub label: *const c_char,
    pub value: *const c_char,
    #[doc = " Where it is in Veka's area, in points."]
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
#[doc = " What a button does in an alert or a dialog."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaButtonRole {
    #[doc = " An ordinary button (the first one is the default, Enter runs it)."]
    None,
    #[doc = " Closes without doing anything; Escape runs it, and a confirmation dialog shows it last."]
    Cancel,
    #[doc = " Deletes or loses something: drawn in red."]
    Destructive,
    #[doc = " The main action: prominent, the default button, last in a row of actions."]
    Primary,
}
#[doc = " The shape of an animation."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCurve {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CircEaseIn,
    CircEaseOut,
    CircEaseInOut,
    #[doc = " Cubic Bézier: `params` = x1, y1, x2, y2."]
    Bezier,
    #[doc = " Spring: `params` = mass, stiffness, damping; the duration is ignored."]
    Spring,
}
#[doc = " An animation, passed by value. Built with `veka_animation_linear`, `veka_animation_spring`… then"]
#[doc = " `veka_animation_delay`, `veka_animation_repeat`…"]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaAnimation {
    pub curve: VekaCurve,
    pub params: [f32; 4],
    #[doc = " Seconds (ignored by a spring)."]
    pub duration: f32,
    pub delay: f32,
    pub speed: f32,
    #[doc = " Number of times in all; 0 or 1: once; -1: endless."]
    pub repeat: i32,
    #[doc = " Every other iteration backwards."]
    pub autoreverse: bool,
}
#[doc = " Function called by `veka_with_animation`."]
pub type VekaWithFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;
#[doc = " A transition in and out. Opaque, consumed when it is passed to a function."]
pub struct VekaTransition {
    _private: [u8; 0],
}
#[doc = " Un bord."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaEdge {
    Leading,
    Trailing,
    Top,
    Bottom,
}
#[doc = " The description of a timeline: tracks with keyframes and events. Kept by the C side"]
#[doc = " (`veka_timeline_free`); `veka_state_new_timeline` copies it."]
pub struct VekaTimeline {
    _private: [u8; 0],
}
#[doc = " Function called for each event crossed, with its name."]
pub type VekaEventFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, name: *const c_char, user: *mut c_void)>;
#[doc = " Draws the view for a phase of `veka_phase_animator`: `content` is a copy of the view (consumed), `phase`"]
#[doc = " the index of the phase. Returns the view to show (`content` with its modifiers)."]
pub type VekaPhaseContentFn = Option<
    unsafe extern "C" fn(content: *mut VekaElement, phase: usize, user: *mut c_void) -> *mut VekaElement,
>;
#[doc = " Une application. Opaque."]
pub struct VekaApp {
    _private: [u8; 0],
}
#[doc = " Declares the states of the window (called again before each `body`)."]
pub type VekaSetupFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;
#[doc = " Builds the content of the window. The element returned is consumed by Veka."]
pub type VekaBodyFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void) -> *mut VekaElement>;
#[doc = " Decoration of a window."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaChrome {
    #[doc = " Title bar and buttons of the system."]
    System,
    #[doc = " System title bar hidden (macOS keeps its traffic lights)."]
    Hidden,
    #[doc = " No decoration from the system: Veka draws everything."]
    Custom,
}
#[doc = " All the settings of a window."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWindowDesc {
    pub title: *const c_char,
    #[doc = " Size of the content, in points."]
    pub width: f32,
    pub height: f32,
    #[doc = " Taille minimale (0 : aucune)."]
    pub min_width: f32,
    pub min_height: f32,
    pub resizable: bool,
    pub chrome: VekaChrome,
    #[doc = " `VEKA_CHROME_CUSTOM` : fond transparent."]
    pub transparent: bool,
    #[doc = " `VEKA_CHROME_CUSTOM`: shadow of the system."]
    pub shadow: bool,
    #[doc = " `VEKA_CHROME_CUSTOM`: radius of the corners, in points."]
    pub corner_radius: f32,
    #[doc = " Width of the resize borders, in points (0: 6 points)."]
    pub resize_margin: f32,
    #[doc = " System material behind the content (Mica, Acrylic, macOS vibrancy)."]
    pub backdrop: VekaSystemBackdrop,
}
#[doc = " System material behind the content of a window: Windows 11 (Mica, Mica Alt, Acrylic) and macOS (window"]
#[doc = " background, sidebar, HUD). Veka draws over it, on a transparent background."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSystemBackdrop {
    None,
    Mica,
    MicaAlt,
    Acrylic,
}
#[doc = " Where a window stands among the windows of every app."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowLevel {
    #[doc = " Among the other windows: the one used last is in front."]
    Normal,
    #[doc = " In front of the ordinary windows of every app: a dock, a bar, a palette."]
    Floating,
    #[doc = " Behind the windows of every app, over the desktop."]
    Desktop,
}
#[doc = " What makes a window a dock or a bar, next to its [`VekaWindowDesc`]."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaShellWindow {
    pub level: VekaWindowLevel,
    #[doc = " `false`: a click works in the window without taking the keyboard from the app in use."]
    pub activates: bool,
    #[doc = " `false`: not in the taskbar nor in Alt+Tab."]
    pub in_task_switcher: bool,
    #[doc = " `false`: it opens hidden, until `veka_show_window`."]
    pub visible: bool,
    #[doc = " `true`: the content's top-left corner goes to `x`, `y`, in points from the main screen's."]
    pub has_position: bool,
    pub x: f32,
    pub y: f32,
}
#[doc = " A screen of the computer (`veka_screens`). Its rectangles are in points on the desktop, from the top-left"]
#[doc = " corner of the main screen, y down. On Windows, where each screen has its own scale, they are the pixels of"]
#[doc = " the desktop divided by the scale of this screen: place a window with `veka_set_window_frame_on`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaScreen {
    #[doc = " What the system calls it (`\\\\\\\\.\\\\DISPLAY1` on Windows, the number of the display on macOS), UTF-8, ended"]
    #[doc = " by 0."]
    pub id: [c_char; 64],
    #[doc = " Its name for the user, UTF-8, ended by 0, cut if it is longer."]
    pub name: [c_char; 128],
    #[doc = " The whole screen."]
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[doc = " What the system's own bars (taskbar, menu bar, Dock) leave free."]
    pub work_x: f32,
    pub work_y: f32,
    pub work_width: f32,
    pub work_height: f32,
    #[doc = " Pixels per point."]
    pub scale: f32,
    #[doc = " The main screen: the one of the taskbar, or of the menu bar."]
    pub primary: bool,
}
#[doc = " What `veka_app_on_screens_change` calls."]
pub type VekaScreensFn = Option<unsafe extern "C" fn(user: *mut c_void)>;
#[doc = " Whether the app shows in the Dock (macOS)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaActivationPolicy {
    #[doc = " An ordinary app, in the Dock and the app switcher."]
    Regular = 0,
    #[doc = " An app of the menu bar: no icon in the Dock, no menu bar of its own. Its windows still open."]
    Accessory = 1,
}
#[doc = " Where a `veka_async_image_phases` is."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAsyncImagePhase {
    #[doc = " Not loaded yet (or no address)."]
    Empty = 0,
    #[doc = " Loaded: `image` holds it."]
    Success = 1,
    #[doc = " It could not be loaded: `error` says why."]
    Failure = 2,
}
#[doc = " Builds the view of a phase. `image` is the loaded image (consumed: use it in the view or give it to"]
#[doc = " `veka_element_free`), NULL in the other phases; `error` (UTF-8, valid during the call) is NULL unless it"]
#[doc = " failed. Return NULL to show nothing."]
pub type VekaAsyncImageFn = Option<
    unsafe extern "C" fn(
        phase: VekaAsyncImagePhase,
        image: *mut VekaElement,
        error: *const c_char,
        user: *mut c_void,
    ) -> *mut VekaElement,
>;
#[doc = " One image for the host to fetch, given to its `VekaImageFetchFn`. Answer it once, from any thread, with"]
#[doc = " `veka_image_request_finish` or `veka_image_request_fail`."]
#[repr(C)]
pub struct VekaImageRequest {
    _private: [u8; 0],
}
#[doc = " Fetches `url` (UTF-8, valid during the call) for `request`, now or later."]
pub type VekaImageFetchFn =
    Option<unsafe extern "C" fn(url: *const c_char, request: *mut VekaImageRequest, user: *mut c_void)>;
#[doc = " The drawing context of a canvas, given to its `draw` function. Opaque."]
pub struct VekaCanvasCtx {
    _private: [u8; 0],
}
#[doc = " A path: lines, curves and shapes, drawn by `veka_canvas_fill` and `veka_canvas_stroke`. Opaque."]
pub struct VekaPath {
    _private: [u8; 0],
}
#[doc = " Draws a canvas of `width` × `height` points (coordinates from its top left corner)."]
pub type VekaCanvasFn =
    Option<unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, width: f32, height: f32, user: *mut c_void)>;
#[doc = " Which points a fill covers."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFillRule {
    #[doc = " Inside if the path winds around it (the default)."]
    NonZero,
    #[doc = " Inside if a ray from it crosses the path an odd number of times: holes of any direction."]
    EvenOdd,
}
#[doc = " The ends of an open stroke."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLineCap {
    Butt,
    Round,
    Square,
}
#[doc = " The corners of a stroke."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLineJoin {
    Miter,
    Round,
    Bevel,
}
#[doc = " How a path is stroked. `veka_stroke_style(width)` gives the defaults (butt ends, miter corners, no"]
#[doc = " dashes). `dash` (lengths on, off, on…) is read during the call only; NULL or `dash_count` 0 for a"]
#[doc = " solid line."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaStrokeStyle {
    pub width: f32,
    pub cap: VekaLineCap,
    pub join: VekaLineJoin,
    pub miter_limit: f32,
    pub dash: *const f32,
    pub dash_count: usize,
    pub dash_phase: f32,
}
#[doc = " One line of a chart: `count` values, spread evenly across the width (NaN leaves a gap)."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaChartSeries {
    pub values: *const f32,
    pub count: usize,
    pub color: VekaColor,
}
#[doc = " How a chart looks. Start from `veka_chart_style()`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaChartStyle {
    #[doc = " Fills the area under the first series, lighter."]
    pub area: bool,
    #[doc = " A horizontal reference line at `rule` (a budget, a limit), in `rule_color`."]
    pub has_rule: bool,
    pub rule: f32,
    pub rule_color: VekaColor,
    #[doc = " The values at the bottom and the top; otherwise from 0 to a little above the largest value."]
    pub has_range: bool,
    pub min: f32,
    pub max: f32,
    #[doc = " The grid lines of the values (0 for none)."]
    pub grid: u32,
    #[doc = " The grid's values on the left."]
    pub labels: bool,
    pub line_width: f32,
}
#[doc = " The shape of a mark."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMarkKind {
    Line = 0,
    Area = 1,
    Bar = 2,
    Point = 3,
    #[doc = " A cell at a pair of values."]
    Rectangle = 4,
    #[doc = " A horizontal line at `y`."]
    RuleY = 5,
    #[doc = " A vertical line at `x`."]
    RuleX = 6,
    #[doc = " A slice of a pie, `y` large."]
    Sector = 7,
}
#[doc = " One mark. Set the fields you need and leave the others at zero (`VekaMark mark = {0};`). The strings are"]
#[doc = " copied."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaMark {
    pub kind: VekaMarkKind,
    #[doc = " The x category; NULL: the number `x`."]
    pub x_name: *const c_char,
    pub x: f64,
    #[doc = " The y category; NULL: the number `y`."]
    pub y_name: *const c_char,
    pub y: f64,
    #[doc = " Colors the marks by series, listed in the legend; NULL: none."]
    pub series: *const c_char,
    #[doc = " The mark's own color; an alpha of 0: that of its series."]
    pub color: VekaColor,
    #[doc = " A text on the mark; NULL: none."]
    pub annotation: *const c_char,
    #[doc = " Series side by side instead of stacked."]
    pub grouped: bool,
    #[doc = " A point's diameter, a line's width; 0: the default."]
    pub size: f32,
    #[doc = " Sectors: the hole, from 0 (a pie) to 1."]
    pub inner_radius: f32,
}
#[doc = " How a chart of marks looks. Start from `veka_marks_chart_options()`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaMarksChartOptions {
    pub x_axis: bool,
    pub y_axis: bool,
    pub grid: bool,
    pub legend: bool,
    #[doc = " The values at the bottom and the top; otherwise from the marks."]
    pub has_y_range: bool,
    pub y_min: f64,
    pub y_max: f64,
    #[doc = " A string state: the x value under the pointer, \"\" for none; NULL: kept by the chart."]
    pub x_selection: *mut VekaState,
}
#[doc = " A paint: color, theme token or gradient. Opaque."]
pub struct VekaPaint {
    _private: [u8; 0],
}
#[doc = " A Colora theme. Opaque."]
pub struct VekaTheme {
    _private: [u8; 0],
}
#[doc = " A point in the rectangle of a shape: (0, 0) at the top left, (1, 1) at the bottom right."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaUnitPoint {
    pub x: f32,
    pub y: f32,
}
pub const VEKA_UNIT_TOP_LEADING: VekaUnitPoint = VekaUnitPoint { x: 0.0, y: 0.0 };
pub const VEKA_UNIT_TOP: VekaUnitPoint = VekaUnitPoint { x: 0.5, y: 0.0 };
pub const VEKA_UNIT_TOP_TRAILING: VekaUnitPoint = VekaUnitPoint { x: 1.0, y: 0.0 };
pub const VEKA_UNIT_LEADING: VekaUnitPoint = VekaUnitPoint { x: 0.0, y: 0.5 };
pub const VEKA_UNIT_CENTER: VekaUnitPoint = VekaUnitPoint { x: 0.5, y: 0.5 };
pub const VEKA_UNIT_TRAILING: VekaUnitPoint = VekaUnitPoint { x: 1.0, y: 0.5 };
pub const VEKA_UNIT_BOTTOM_LEADING: VekaUnitPoint = VekaUnitPoint { x: 0.0, y: 1.0 };
pub const VEKA_UNIT_BOTTOM: VekaUnitPoint = VekaUnitPoint { x: 0.5, y: 1.0 };
pub const VEKA_UNIT_BOTTOM_TRAILING: VekaUnitPoint = VekaUnitPoint { x: 1.0, y: 1.0 };
#[doc = " Level of a token: 100%, 60%, 30% or 18% opacity."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaHierarchy {
    Primary,
    Secondary,
    Tertiary,
    Quaternary,
}
#[doc = " Space in which a gradient interpolates (Oklab by default)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaColorSpace {
    Oklab,
    OkLch,
    Linear,
    Srgb,
}
#[doc = " Light or dark mode."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaColorScheme {
    Light,
    Dark,
}
#[doc = " A gradient stop: a color, or a token if `token` is not NULL, at the position `location` (0 to 1)."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaStop {
    pub color: VekaColor,
    pub token: *const c_char,
    pub hierarchy: VekaHierarchy,
    pub location: f32,
}
#[doc = " Where a `veka_command_group` goes, from its placement."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCommandGroupPosition {
    #[doc = " Instead of the standard lines."]
    Replacing,
    Before,
    After,
}
#[doc = " A group of the standard menus."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCommandGroupPlacement {
    AppInfo,
    AppSettings,
    SystemServices,
    AppVisibility,
    AppTermination,
    NewItem,
    SaveItem,
    ImportExport,
    Printing,
    Undo,
    Pasteboard,
    TextEditing,
    TextFormatting,
    Toolbar,
    Sidebar,
    WindowSize,
    WindowArrangement,
    WindowList,
    Help,
}
#[doc = " The style of a `veka_picker`."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaPickerStyle {
    #[doc = " Segments side by side."]
    Segmented,
    #[doc = " A button that opens a menu."]
    Menu,
}
#[doc = " A document of `veka_app_document_group`. Opaque: valid while its window is open."]
pub struct VekaDocument {
    _private: [u8; 0],
}
#[doc = " Builds the editor of `doc`, called again when a state or the document changes. The element returned"]
#[doc = " is consumed by Veka."]
pub type VekaDocumentEditorFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, doc: *mut VekaDocument, user: *mut c_void) -> *mut VekaElement,
>;
#[doc = " One dropped item, valid during the callback."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaDragItem {
    #[doc = " The kind, NUL-terminated (`\"text\"`, `\"file\"`, or one of your app's)."]
    pub kind: *const c_char,
    #[doc = " The bytes (a text or a file's path in UTF-8, without NUL), `len` long."]
    pub data: *const u8,
    pub len: usize,
}
#[doc = " Items dropped at (`x`, `y`) in the view."]
pub type VekaDropFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        items: *const VekaDragItem,
        count: usize,
        x: f32,
        y: f32,
        user: *mut c_void,
    ),
>;
#[doc = " A drag the view takes came over it (`targeted` true), or left or dropped."]
pub type VekaTargetedFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, targeted: bool, user: *mut c_void)>;
#[doc = " The rows `ids` (`count`, valid during the call) were dragged onto the row `target`; `after` is true when"]
#[doc = " they go after it."]
pub type VekaMoveFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        ids: *const i64,
        count: usize,
        target: i64,
        after: bool,
        user: *mut c_void,
    ),
>;
#[doc = " Whether a drop destination takes the `count` items (valid during the call) at (`x`, `y`) in the view."]
pub type VekaDropAcceptsFn = Option<
    unsafe extern "C" fn(items: *const VekaDragItem, count: usize, x: f32, y: f32, user: *mut c_void) -> bool,
>;
#[doc = " What a drop does. Add them for a set (`VEKA_DROP_OPERATION_COPY | VEKA_DROP_OPERATION_MOVE`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDropOperation {
    #[doc = " Nothing: cancelled, refused, or no key held."]
    None = 0,
    #[doc = " The item stays where it was."]
    Copy = 1,
    #[doc = " The item leaves where it was."]
    Move = 2,
    #[doc = " A reference to the item (a shortcut, an alias)."]
    Link = 4,
}
#[doc = " A drag of a view is over: what the drop did, or `VEKA_DROP_OPERATION_NONE`."]
pub type VekaDragEndedFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, operation: VekaDropOperation, user: *mut c_void)>;
#[doc = " What a drop does with the `count` items (valid during the call) at (`x`, `y`) in the view: one of `allowed`"]
#[doc = " (a set), or `VEKA_DROP_OPERATION_NONE` to refuse the drag there. `requested` is what the keys held ask for."]
pub type VekaDropOperationFn = Option<
    unsafe extern "C" fn(
        items: *const VekaDragItem,
        count: usize,
        x: f32,
        y: f32,
        requested: VekaDropOperation,
        allowed: u32,
        user: *mut c_void,
    ) -> VekaDropOperation,
>;
#[doc = " What a drag from another app did over the host's view (`veka_host_external_drag`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaExternalDragPhase {
    #[doc = " Came over the view, or moved on it."]
    Over,
    #[doc = " Left the view, or was cancelled."]
    Exited,
    #[doc = " Dropped."]
    Dropped,
}
#[doc = " The label of a drop destination next to the pointer: returns the text (copied at once, NULL or `\"\"`:"]
#[doc = " none) for the `count` items (valid during the call) at (`x`, `y`) in the view, and sets `*refused` to"]
#[doc = " refuse the drag there with that text as the reason."]
pub type VekaDropHintFn = Option<
    unsafe extern "C" fn(
        items: *const VekaDragItem,
        count: usize,
        x: f32,
        y: f32,
        refused: *mut bool,
        user: *mut c_void,
    ) -> *const c_char,
>;
#[doc = " How a number field shows its number."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaNumberStyle {
    #[doc = " `12.5`."]
    Number,
    #[doc = " `50%` for 0.5."]
    Percent,
    #[doc = " A whole number."]
    Integer,
}
#[doc = " The format of a number field. Start from `veka_number_format()`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaNumberFormat {
    pub style: VekaNumberStyle,
    #[doc = " Digits after the decimal point; -1: as many as needed."]
    pub precision: i32,
    #[doc = " The values allowed, from `min` to `max`."]
    pub has_range: bool,
    pub min: f64,
    pub max: f64,
    #[doc = " Dragging the field sideways changes the value by this much per point (a click types in it);"]
    #[doc = " 0: not draggable."]
    pub drag_step: f64,
}
#[doc = " `editing` is `true` when a text field begins editing (takes the focus), `false` when it ends."]
pub type VekaEditingFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, editing: bool, user: *mut c_void)>;
#[doc = " The numbers typed in a color picker."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaChannelRange {
    #[doc = " 0 to 255 (hue in degrees, saturation and brightness in percent)."]
    Byte,
    #[doc = " 0 to 1."]
    Unit,
}
#[doc = " Shape cut out by an effect."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaBackdropShape {
    Rectangle,
    #[doc = " Corners rounded by `corner_radius`."]
    RoundedRectangle,
    Capsule,
    Circle,
    Ellipse,
}
#[doc = " Settings of a backdrop blur. Start from `veka_backdrop_default`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaBackdrop {
    #[doc = " Radius of the blur, in points."]
    pub radius: f32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
    #[doc = " Share of the tint, from 0 to 1."]
    pub tint_amount: f32,
    #[doc = " 1 = unchanged."]
    pub saturation: f32,
    #[doc = " Grain, from 0 to 1."]
    pub noise: f32,
}
#[doc = " A surface that a WGSL function of the app draws from what is behind an element: glass, water. Start from"]
#[doc = " `veka_backdrop_shader_default`. Lengths are in points."]
#[doc = ""]
#[doc = " The function is `fn effect(position: vec2f, ...) -> vec4f`, followed by the arguments of `shader`: the pixel,"]
#[doc = " premultiplied, in linear light. It may call `behind(position, blur) -> vec4f`,"]
#[doc = " `shape_distance(position) -> f32` (negative inside), `pointer() -> vec3f` (z: 1 when it is there),"]
#[doc = " `tint() -> vec4f` (a: its share), `view_size()`, `pixel()` and `reduced()`."]
#[repr(C)]
pub struct VekaBackdropShader {
    pub shader: VekaShader,
    #[doc = " The strongest blur the function asks of `behind`."]
    pub blur: f32,
    #[doc = " How far from a pixel the function reads what is behind."]
    pub reach: f32,
    #[doc = " How far around the shape the function draws (a shadow)."]
    pub margin: f32,
    #[doc = " Share of the tint, from 0 to 1."]
    pub tint_amount: f32,
    #[doc = " Not zero: drawn again when the pointer moves."]
    pub interactive: i32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
}
#[doc = " Quality of the backdrop effects."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaBackdropQuality {
    #[doc = " No effect: a plain tint instead."]
    Off,
    #[doc = " A single level of blur, without grain."]
    Low,
    High,
}
#[doc = " How a view blends with what is drawn behind it (same names as in SwiftUI)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaBlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    #[doc = " The group only draws where the background is drawn already."]
    SourceAtop,
    #[doc = " The group goes behind what is drawn already."]
    DestinationOver,
    #[doc = " The group erases the background (cuts a hole of its shape)."]
    DestinationOut,
    PlusDarker,
    PlusLighter,
    #[doc = " What is drawn already only stays where the group is opaque (a mask)."]
    DestinationIn,
}
#[doc = " Text style."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFont {
    LargeTitle,
    Title,
    Title2,
    Title3,
    Headline,
    Body,
    Callout,
    Subheadline,
    Footnote,
    Caption,
    Caption2,
}
#[doc = " Weight of the text."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWeight {
    Thin,
    UltraLight,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}
#[doc = " The size of symbols next to their text."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaImageScale {
    Small,
    Medium,
    Large,
}
#[doc = " How a variable value shows on symbols."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSymbolVariableValueMode {
    #[doc = " Layers light up one after the other."]
    Color,
    #[doc = " The variable layers (or, without them, the whole outline) draw themselves up to the value."]
    Draw,
}
#[doc = " A window button."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowControl {
    Close,
    Minimize,
    Maximize,
    Fullscreen,
}
#[doc = " How the layers of symbols are colored."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSymbolRenderingMode {
    Monochrome,
    Hierarchical,
    Palette,
    Multicolor,
}
#[doc = " The look of a `veka_control_group`."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaControlGroupStyle {
    #[doc = " Joined buttons in one frame."]
    Automatic = 0,
    #[doc = " Joined, as the back and forward buttons of a toolbar."]
    Navigation = 1,
    #[doc = " Buttons apart, each in its own frame."]
    Palette = 2,
}
#[doc = " The paths chosen in the Open dialog (`count`, UTF-8, valid during the call)."]
pub type VekaFilesFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, paths: *const *const c_char, count: usize, user: *mut c_void),
>;
#[doc = " The path written by the Save dialog (UTF-8, valid during the call), or NULL and `error` on failure."]
pub type VekaSavedFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, path: *const c_char, error: *const c_char, user: *mut c_void),
>;
#[doc = " The bytes to save: write their length in `len` and return them (they must stay valid until the next"]
#[doc = " call); NULL to give up with an error."]
pub type VekaBytesFn = Option<unsafe extern "C" fn(len: *mut usize, user: *mut c_void) -> *const u8>;
#[doc = " The size of text a person chose (SwiftUI's `DynamicTypeSize`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDynamicTypeSize {
    XSmall,
    Small,
    Medium,
    Large,
    XLarge,
    XxLarge,
    XxxLarge,
    Accessibility1,
    Accessibility2,
    Accessibility3,
    Accessibility4,
    Accessibility5,
}
#[doc = " How much color and life the content shows (Veka Guidelines « Color and life »)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVibrance {
    #[doc = " Dense tools: no ambient background, softer matter."]
    Calm,
    #[doc = " The default: a light ambient background, color for the main action and the selection."]
    Balanced,
    #[doc = " Welcome screens, games: a stronger ambient background, controls colored at rest."]
    Vivid,
}
#[doc = " A date and a time of day in local time (no time zone). `month` and `day` start at 1."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VekaDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}
#[doc = " Gives the local time with `now` (a game's own clock), or with the system again when `now` is NULL."]
pub type VekaLocalNowFn = Option<unsafe extern "C" fn(user: *mut c_void) -> VekaDateTime>;
#[doc = " Opens `url` (UTF-8, valid during the call); returns whether it did."]
pub type VekaOpenUrlHostFn = Option<unsafe extern "C" fn(url: *const c_char, user: *mut c_void) -> bool>;
#[doc = " What a `veka_date_picker` shows."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDatePickerComponents {
    Date,
    HourAndMinute,
    DateAndTime,
}
#[doc = " The style of the progress views of a subtree."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaProgressViewStyle {
    Automatic,
    Linear,
    Circular,
}
#[doc = " The style of the gauges of a subtree."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGaugeStyle {
    LinearCapacity,
    AccessoryCircular,
}
#[doc = " What the labels of a subtree show."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLabelStyle {
    Automatic,
    TitleAndIcon,
    TitleOnly,
    IconOnly,
}
#[doc = " The size of the controls of a subtree: 20, 24, 32, 40 or 48 points high."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaControlSize {
    Mini,
    Small,
    Regular,
    Large,
    ExtraLarge,
}
#[doc = " How the forms of a subtree lay out their rows."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFormStyle {
    Columns,
    Grouped,
}
#[doc = " How the date pickers of a subtree look."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDatePickerStyle {
    Field,
    Graphical,
}
#[doc = " How a gesture shares the pointer with the others under it."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGesturePriority {
    #[doc = " The innermost gesture that recognizes first wins (`.gesture`)."]
    Normal,
    #[doc = " Asked before the gestures of the views inside (`.highPriorityGesture`)."]
    High,
    #[doc = " Recognized along with the others (`.simultaneousGesture`)."]
    Simultaneous,
}
#[doc = " A drag, given to `veka_drag_gesture`'s callbacks."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaDragValue {
    pub x: f32,
    pub y: f32,
    pub start_x: f32,
    pub start_y: f32,
    pub translation_x: f32,
    pub translation_y: f32,
    #[doc = " Points per second."]
    pub velocity_x: f32,
    pub velocity_y: f32,
    #[doc = " Where the drag would stop if the view kept its velocity and slowed down."]
    pub predicted_end_x: f32,
    pub predicted_end_y: f32,
    #[doc = " Seconds since the press."]
    pub time: f64,
    #[doc = " The `VEKA_MODIFIER_*` keys held."]
    pub modifiers: u32,
    #[doc = " The mouse button that started the drag: `VEKA_BUTTON_PRIMARY`, `_SECONDARY` or `_MIDDLE`."]
    pub button: u32,
}
#[doc = " A drag moved or ended."]
pub type VekaDragFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, value: *const VekaDragValue, user: *mut c_void)>;
#[doc = " A click (or double click…) at (`x`, `y`)."]
pub type VekaTapFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, count: u32, user: *mut c_void)>;
#[doc = " A pinch: the scale since it started (1 at the start), and where it started."]
pub type VekaMagnifyFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, magnification: f32, x: f32, y: f32, user: *mut c_void)>;
#[doc = " The pointer entered (`inside` true) or left the view."]
pub type VekaHoverFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, inside: bool, user: *mut c_void)>;
#[doc = " The pointer moved over the view (`active` true, at `x`, `y`) or left it (`active` false)."]
pub type VekaContinuousHoverFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, active: bool, x: f32, y: f32, user: *mut c_void)>;
#[doc = " The wheel over the view: `dx`, `dy` in points (positive `dy`: towards the bottom of the content);"]
#[doc = " `phase`: 0 wheel notch, 1 gesture began, 2 changed, 3 ended."]
pub type VekaScrollWheelFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        phase: u32,
        user: *mut c_void,
    ),
>;
#[doc = " The view's rectangle in the window, when it appears and each time it changes."]
pub type VekaGeometryFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, width: f32, height: f32, user: *mut c_void),
>;
#[doc = " The shape of a view's hit area."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaHitShape {
    Rectangle,
    Capsule,
    Circle,
    Ellipse,
}
#[doc = " A click with the mouse button that made it: `VEKA_BUTTON_PRIMARY`, `_SECONDARY` or `_MIDDLE`."]
pub type VekaTapButtonFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, count: u32, button: u32, user: *mut c_void),
>;
#[doc = " The left mouse button, for `veka_spatial_tap_gesture_buttons`."]
pub const VEKA_BUTTON_PRIMARY: u32 = 1;
#[doc = " The right mouse button."]
pub const VEKA_BUTTON_SECONDARY: u32 = 2;
#[doc = " The middle mouse button."]
pub const VEKA_BUTTON_MIDDLE: u32 = 4;
#[doc = " A vertical alignment: the cross axis of a `HStack` or of a grid row, with the text baselines."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVerticalAlignment {
    Top,
    Center,
    Bottom,
    #[doc = " The first line of text of each view is on the same line."]
    FirstTextBaseline,
    #[doc = " The last line of text of each view is on the same line."]
    LastTextBaseline,
}
#[doc = " A size."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaSize {
    pub width: f32,
    pub height: f32,
}
#[doc = " A rectangle: its top leading corner and its size."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
#[doc = " The space proposed to a view. A negative value proposes nothing on that axis (the view takes its"]
#[doc = " ideal size); `INFINITY` asks for its largest size."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaProposal {
    pub width: f32,
    pub height: f32,
}
#[doc = " The size of a view and its text baselines (from its top; its height when it has no text)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaViewDimensions {
    pub width: f32,
    pub height: f32,
    pub first_text_baseline: f32,
    pub last_text_baseline: f32,
}
#[doc = " Where an alignment falls in a view, from its dimensions (from its leading edge or its top)."]
pub type VekaGuideFn = Option<unsafe extern "C" fn(dimensions: VekaViewDimensions, user: *mut c_void) -> f32>;
#[doc = " What a geometry reader tells its content (valid during the call of its function)."]
#[repr(C)]
pub struct VekaGeometryProxy {
    _private: [u8; 0],
}
#[doc = " Builds the content of a geometry reader from what it is given."]
pub type VekaGeometryReaderFn =
    Option<unsafe extern "C" fn(proxy: *const VekaGeometryProxy, user: *mut c_void) -> *mut VekaElement>;
#[doc = " The subviews of a custom layout (valid during the call of its functions)."]
#[repr(C)]
pub struct VekaSubviews {
    _private: [u8; 0],
}
#[doc = " The size of a custom layout for `proposal`."]
pub type VekaLayoutSizeFn = Option<
    unsafe extern "C" fn(proposal: VekaProposal, subviews: *mut VekaSubviews, user: *mut c_void) -> VekaSize,
>;
#[doc = " Places every subview of a custom layout in `bounds` (its frame in the window)."]
pub type VekaLayoutPlaceFn = Option<
    unsafe extern "C" fn(
        bounds: VekaRect,
        proposal: VekaProposal,
        subviews: *mut VekaSubviews,
        user: *mut c_void,
    ),
>;
#[doc = " The kind of a layout chosen at run time."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLayoutKind {
    HStack,
    VStack,
    ZStack,
}
#[doc = " The GPU Veka draws with. Opaque; `veka_gpu_new_default` makes one, the other constructors wrap the"]
#[doc = " host's own GPU."]
pub struct VekaGpu {
    _private: [u8; 0],
}
#[doc = " Veka inside a host. Opaque."]
pub struct VekaHost {
    _private: [u8; 0],
}
#[doc = " The kinds of host events."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaHostEventKind {
    PointerMoved,
    #[doc = " `x`, `y`, `button`."]
    PointerDown,
    PointerUp,
    #[doc = " The pointer left the host window."]
    PointerLeft,
    #[doc = " `x`, `y`, `dx`, `dy` (points, positive `dy` scrolls the content up), `phase`."]
    Scroll,
    #[doc = " `key`, `modifiers`, `repeat`."]
    KeyDown,
    KeyUp,
    #[doc = " `character`: a Unicode code point typed (after dead keys)."]
    Char,
    #[doc = " `modifiers` changed."]
    Modifiers,
    #[doc = " The host window lost the focus."]
    FocusLost,
    #[doc = " The host window gained the focus."]
    FocusGained,
    #[doc = " A pinch: `x`, `y`, `dx` (the change of scale: 0.1 is 10 % bigger), `phase`."]
    Magnify,
}
#[doc = " An event of the host. Fill `kind` and the fields it names; the others are ignored."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaHostEvent {
    pub kind: VekaHostEventKind,
    #[doc = " The pointer, in points from the top-left of the Veka area."]
    pub x: f32,
    pub y: f32,
    #[doc = " 0 primary (left), 1 secondary (right), 2 middle."]
    pub button: u32,
    pub dx: f32,
    pub dy: f32,
    #[doc = " 0 wheel notch, 1 gesture began, 2 changed, 3 ended."]
    pub phase: u32,
    #[doc = " A `VEKA_KEY_*` value, or a Unicode code point for a key that writes a character (lowercase)."]
    pub key: u32,
    #[doc = " `VEKA_MODIFIER_*` bits."]
    pub modifiers: u32,
    pub repeat: bool,
    pub character: u32,
}
pub const VEKA_KEY_ENTER: u32 = 0x11_0000;
pub const VEKA_KEY_TAB: u32 = 0x11_0001;
pub const VEKA_KEY_ESCAPE: u32 = 0x11_0002;
pub const VEKA_KEY_BACKSPACE: u32 = 0x11_0003;
pub const VEKA_KEY_DELETE: u32 = 0x11_0004;
pub const VEKA_KEY_INSERT: u32 = 0x11_0005;
pub const VEKA_KEY_LEFT: u32 = 0x11_0006;
pub const VEKA_KEY_RIGHT: u32 = 0x11_0007;
pub const VEKA_KEY_UP: u32 = 0x11_0008;
pub const VEKA_KEY_DOWN: u32 = 0x11_0009;
pub const VEKA_KEY_HOME: u32 = 0x11_000A;
pub const VEKA_KEY_END: u32 = 0x11_000B;
pub const VEKA_KEY_PAGE_UP: u32 = 0x11_000C;
pub const VEKA_KEY_PAGE_DOWN: u32 = 0x11_000D;
#[doc = " F1 is `VEKA_KEY_F1`, F2 is `VEKA_KEY_F1 + 1`… up to F24."]
pub const VEKA_KEY_F1: u32 = 0x11_0100;
#[doc = " ⌘ or Windows key (`VEKA_MODIFIER_COMMAND` is ⌘ on macOS and Ctrl elsewhere)."]
pub const VEKA_MODIFIER_META: u32 = 8;
#[doc = " What Veka took of an event, or wants now."]
pub const VEKA_TAKEN_POINTER: u32 = 1;
pub const VEKA_TAKEN_KEYBOARD: u32 = 2;
pub const VEKA_TAKEN_TEXT: u32 = 4;
#[doc = " The cursor Veka wants."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCursor {
    Arrow,
    Text,
    PointingHand,
    ResizeHorizontal,
    ResizeVertical,
    OpenHand,
    ClosedHand,
    NotAllowed,
    #[doc = " Four arrows: moves in every direction."]
    ResizeAll,
    #[doc = " The diagonal from the top left to the bottom right."]
    ResizeNwse,
    #[doc = " The diagonal from the top right to the bottom left."]
    ResizeNesw,
    Crosshair,
}
#[doc = " A command on the host's main window, asked by the views (the buttons of `veka_window_controls` or"]
#[doc = " `veka_title_bar`). The host runs it on its own window."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowCommand {
    Minimize,
    #[doc = " Maximizes, or restores when the window is maximized."]
    ToggleMaximize,
    #[doc = " The close button: run the app's usual close flow (it may ask to save, or refuse)."]
    Close,
    ToggleFullscreen,
    #[doc = " Brings the window to the front."]
    Activate,
}
#[doc = " Runs a window command on the host's main window. It may call the host functions."]
pub type VekaWindowCommandFn = Option<unsafe extern "C" fn(command: VekaWindowCommand, user: *mut c_void)>;
#[doc = " What a point of the Veka area is for the host's window (`veka_host_window_region_at`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowRegion {
    #[doc = " Nothing for the window there."]
    None,
    #[doc = " A title bar (`veka_title_bar`, `veka_window_drag_area`…): a press there moves the window, a double"]
    #[doc = " click maximizes it."]
    Drag,
    #[doc = " A window button."]
    Control,
    #[doc = " A view inside a drag area that keeps the pointer (a field, a button)."]
    Client,
}
#[doc = " What a `VekaCursorAtFn` returns for \"no cursor of mine here\": the one the views around ask for."]
pub const VEKA_CURSOR_DEFAULT: u32 = u32::MAX;
#[doc = " Picks the cursor at (`x`, `y`), in the element's own coordinates (0, 0 at its top left): a"]
#[doc = " `VekaCursor` value, or `VEKA_CURSOR_DEFAULT`."]
pub type VekaCursorAtFn = Option<unsafe extern "C" fn(x: f32, y: f32, user: *mut c_void) -> u32>;
#[doc = " The function of `veka_host_passthrough`: the zone's rectangle in points, in the Veka area."]
pub type VekaZoneFn =
    Option<unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32, user: *mut c_void)>;
#[doc = " The pixel format of a host texture."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTextureFormat {
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Bgra8Unorm,
    Bgra8UnormSrgb,
    Rgba16Float,
}
#[doc = " The host's Vulkan objects (see `veka_gpu_from_vulkan`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaVulkanDevice {
    #[doc = " `vkGetInstanceProcAddr` of the host's loader."]
    pub get_instance_proc_addr: *mut c_void,
    #[doc = " `VkInstance`, created with `api_version` and the `instance_extensions` (names, `count` of them)."]
    pub instance: *mut c_void,
    pub api_version: u32,
    pub instance_extensions: *const *const c_char,
    pub instance_extension_count: usize,
    #[doc = " `VkPhysicalDevice` and `VkDevice`, created with the `device_extensions`."]
    pub physical_device: *mut c_void,
    pub device: *mut c_void,
    pub device_extensions: *const *const c_char,
    pub device_extension_count: usize,
    pub queue_family_index: u32,
    pub queue_index: u32,
}
#[doc = " Gives the address of an OpenGL function by its name (`wglGetProcAddress`, `eglGetProcAddress`,"]
#[doc = " `glXGetProcAddress`, SFML's `sf::Context::getFunction`…), NULL if unknown. `user` is the pointer given"]
#[doc = " to `veka_gpu_from_opengl`."]
pub type VekaGlGetProc =
    Option<unsafe extern "C" fn(name: *const c_char, user: *mut c_void) -> *const c_void>;
#[doc = " Where `veka_host_render` draws: a texture of the host, on the GPU the host was made with."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaHostTarget {
    #[doc = " Vulkan: the `VkImage` (in `COLOR_ATTACHMENT_OPTIMAL` layout, left so). D3D12: the NT shared"]
    #[doc = " handle of a texture made with `ALLOW_RENDER_TARGET`. Metal: the `id<MTLTexture>` (usage"]
    #[doc = " `RenderTarget`). OpenGL: the texture name (`GL_TEXTURE_2D`, color-renderable, storage allocated)."]
    pub handle: u64,
    pub width: u32,
    pub height: u32,
    pub format: VekaTextureFormat,
    #[doc = " `true`: Veka draws over what the texture holds (the interface over the game), on every call."]
    #[doc = " `false`: Veka clears it first, and does not draw at all at rest."]
    pub keep: bool,
}
#[doc = " A texture of the host shown by Veka (a game viewport, a sprite atlas). Opaque; free it with"]
#[doc = " `veka_texture_free`, before its host."]
pub struct VekaTexture {
    _private: [u8; 0],
}
#[doc = " How an image's pixels are sampled when it is drawn at another size."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFilter {
    #[doc = " Smoothed (bilinear): the default."]
    Linear,
    #[doc = " Sharp pixels."]
    Nearest,
    #[doc = " Smoothed when the image is drawn smaller than its pixels, sharp at 100 % or more."]
    Auto,
}
#[doc = " What the host does with a floating window."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowChangeKind {
    #[doc = " Open the window `id` at `x`, `y`, `width`, `height` (points, from the top left corner of the"]
    #[doc = " host's Veka area) with `title`; then draw it (`veka_host_window_render…`) and give it its events"]
    #[doc = " (`veka_host_window_event`)."]
    Open,
    #[doc = " The views moved or resized it."]
    Move,
    #[doc = " Its title changed."]
    Title,
    #[doc = " Close it: the view that declared it is gone."]
    Close,
}
#[doc = " A change of a floating window, given to the `VekaWindowFn` of the host. Its strings are valid during"]
#[doc = " the call."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWindowChange {
    pub kind: VekaWindowChangeKind,
    pub id: *const c_char,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[doc = " `Open` and `Title`; NULL otherwise."]
    pub title: *const c_char,
}
#[doc = " Called by Veka, after it drew the main picture (`veka_host_render…`), for each change of the floating"]
#[doc = " windows. It may call the `veka_host_window_…` functions."]
pub type VekaWindowFn = Option<unsafe extern "C" fn(change: *const VekaWindowChange, user: *mut c_void)>;
#[doc = " A function of a floating window: the person moved it (its new frame), or asked to close it."]
pub type VekaWindowMovedFn =
    Option<unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32, user: *mut c_void)>;
#[doc = " Maj."]
pub const VEKA_MODIFIER_SHIFT: u32 = 1;
#[doc = " Ctrl, on every platform."]
pub const VEKA_MODIFIER_CONTROL: u32 = 2;
#[doc = " Alt (⌥ on the Mac)."]
pub const VEKA_MODIFIER_OPTION: u32 = 4;
#[doc = " ⌘ on the Mac, Ctrl elsewhere: a single shortcut for both."]
pub const VEKA_MODIFIER_COMMAND: u32 = 16;
#[doc = " The language of highlighted code (`veka_code_highlighting`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCodeSyntax {
    #[doc = " No highlighting."]
    None,
    #[doc = " Veka's `.vk`."]
    Vk,
}
#[doc = " An alignment on both axes, as SwiftUI's `Alignment`."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAlignment2d {
    TopLeading,
    Top,
    TopTrailing,
    Leading,
    Center,
    Trailing,
    BottomLeading,
    Bottom,
    BottomTrailing,
}
#[doc = " Builds the row `index` of a `veka_for_each`. Returns an element (consumed by Veka)."]
pub type VekaRowFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, index: usize, user: *mut c_void) -> *mut VekaElement>;
#[doc = " The alignment of the children of a stack on the cross axis (for a horizontal stack: `Leading` is the top"]
#[doc = " and `Trailing` the bottom)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAlignment {
    Leading,
    Center,
    Trailing,
}
#[doc = " The look of lists."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaListStyle {
    #[doc = " Rows from edge to edge (by default)."]
    Plain,
    #[doc = " Each section in a group with rounded corners."]
    Inset,
    #[doc = " The rows of a sidebar: no lines between them, the chosen one a capsule."]
    Sidebar,
}
#[doc = " Receives the identities of the rows to delete (`count` integers, valid during the call)."]
pub type VekaDeleteFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, ids: *const i64, count: usize, user: *mut c_void)>;
#[doc = " How a column of a `veka_lazy_vgrid` takes its width."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGridItemKind {
    #[doc = " Always `min` wide."]
    Fixed,
    #[doc = " A share of the width left, between `min` and `max`."]
    Flexible,
    #[doc = " As many columns as fit, each between `min` and `max`."]
    Adaptive,
}
#[doc = " A column of a `veka_lazy_vgrid` (`max` ≤ 0: no limit)."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaGridItem {
    pub kind: VekaGridItemKind,
    pub min: f32,
    pub max: f32,
}
#[doc = " A piece of interface (text, shape, stack…). Opaque."]
pub struct VekaElement {
    _private: [u8; 0],
}
#[doc = " The context passed to callbacks. Opaque; hand it back to Veka as it is."]
pub struct VekaContext {
    _private: [u8; 0],
}
#[doc = " An image whose pixels are in textures that other code fills, as often as it likes (a capture of a window, a"]
#[doc = " video), shown by the windows of an app without copy. Opaque; free it with `veka_live_image_free`."]
pub struct VekaLiveImage {
    _private: [u8; 0],
}
#[doc = " What `veka_run_on_main_thread` calls."]
pub type VekaMainThreadFn = Option<unsafe extern "C" fn(user: *mut c_void)>;
#[doc = " Where the three colors of Abstract Waves come from."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWavesPalette {
    #[doc = " Drawn from the app's accent color."]
    Accent,
    #[doc = " The prototype's palette (pink, purple, blue)."]
    Original,
    Amethyst,
    Ocean,
    Aurora,
    Sunset,
    Silver,
    #[doc = " The gradient of the Veka logo (blue, light blue, cyan), as on the website. The default."]
    Veka,
}
#[doc = " When Abstract Waves shows its colors."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWavesChroma {
    #[doc = " Always colored."]
    Always,
    #[doc = " Colored when the surface holds the keyboard focus or the last press, neutral otherwise."]
    Focus,
    #[doc = " Never colored."]
    Monochrome,
}
#[doc = " The finer constants of Abstract Waves (the Flow studio's). The defaults are Veka's look; the values in"]
#[doc = " parentheses are the Flow 6.0 prototype's."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWavesTuning {
    #[doc = " Frequency of the waves (1)."]
    pub frequency: f32,
    #[doc = " Bending of the waves (1)."]
    pub bend: f32,
    #[doc = " Height of the folds (1.45)."]
    pub fold_height: f32,
    #[doc = " Height of the fine fibers (0.12)."]
    pub fiber_height: f32,
    #[doc = " Frequency of the fibers (3.5)."]
    pub fiber_frequency: f32,
    #[doc = " Height of the rounded edge (4.8)."]
    pub bezel_height: f32,
    #[doc = " Width of the rounded edge, in points (5.8)."]
    pub bezel_width: f32,
    #[doc = " Depth of the dent under a press (1)."]
    pub pressure: f32,
    #[doc = " Strength of the pulse ring (1)."]
    pub pulse: f32,
    #[doc = " Speed of the ring, in points per second (175)."]
    pub pulse_speed: f32,
    #[doc = " Width of the ring, in points (36)."]
    pub pulse_width: f32,
    #[doc = " Decay of the ring, per second (1.95)."]
    pub pulse_decay: f32,
    #[doc = " Strength of the reflection (1)."]
    pub reflection: f32,
    #[doc = " How far the reflection is taken (29)."]
    pub reflection_offset: f32,
    #[doc = " Sharpness of the highlights (29)."]
    pub shininess: f32,
    #[doc = " Strength of the highlights (1)."]
    pub specular: f32,
    #[doc = " Strength of the rim (1)."]
    pub rim: f32,
    #[doc = " Shadow of the relief (0.13)."]
    pub shadow: f32,
    #[doc = " Strength of the spectrum's tint (1)."]
    pub tint: f32,
    #[doc = " Neutral veil over what is seen through (0.10)."]
    pub veil: f32,
    #[doc = " 0 the full matter, 1 only what is seen through, refracted (0)."]
    pub clarity: f32,
    #[doc = " Strength of the lens of a magnifying surface (1)."]
    pub lens: f32,
}
#[doc = " Settings of Abstract Waves, a translucent, refractive, undulating matter. Start from"]
#[doc = " `veka_abstract_waves_default`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaAbstractWaves {
    #[doc = " Height of the waves, from 0 to 1."]
    pub amplitude: f32,
    #[doc = " Size of the waves, in points."]
    pub wave_size: f32,
    #[doc = " Speed of the field: 1 normal, 0 frozen."]
    pub speed: f32,
    #[doc = " Relief of this surface (1: a panel; small controls use less)."]
    pub intensity: f32,
    #[doc = " Displacement of the background by the relief."]
    pub refraction: f32,
    #[doc = " Separation of colors by the relief."]
    pub dispersion: f32,
    #[doc = " Specular highlights and rim, from 0 to 1."]
    pub highlight: f32,
    #[doc = " Magnifying lens, from 0 to 1 (a slider thumb)."]
    pub magnification: f32,
    #[doc = " Slight blur of what is seen through, in points."]
    pub blur: f32,
    #[doc = " Opacity of the matter, from 0 to 1."]
    pub opacity: f32,
    pub palette: VekaWavesPalette,
    pub chroma: VekaWavesChroma,
    #[doc = " Non-zero: a press dents the field and sends a pulse through it."]
    pub interactive: i32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
    #[doc = " The finer constants."]
    pub tuning: VekaWavesTuning,
}
#[doc = " The styles of a material. From `UltraThin` to `UltraThick`: the blurred material of the menus, as"]
#[doc = " SwiftUI's, more and more opaque."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMaterialStyle {
    #[doc = " The translucent, refractive, undulating matter of `veka_abstract_waves`."]
    AbstractWaves,
    #[doc = " The still, neutral matter of sidebars, cards and toolbar capsules."]
    Panel,
    #[doc = " The clearest, for a few words over a picture."]
    UltraThin,
    #[doc = " Mostly clear."]
    Thin,
    #[doc = " The one to start with."]
    Regular,
    #[doc = " Mostly opaque."]
    Thick,
    #[doc = " The most opaque, for longer text."]
    UltraThick,
}
#[doc = " The numbers of a material, for `veka_material_set`. Each style starts from its own values."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMaterialSetting {
    #[doc = " Height of the waves."]
    Amplitude,
    #[doc = " Size of the waves, in points."]
    WaveSize,
    #[doc = " Speed of the field: 1 normal, 0 frozen."]
    Speed,
    #[doc = " Relief of this surface (1: a panel; small controls use less)."]
    Intensity,
    #[doc = " Displacement of the background by the relief."]
    Refraction,
    #[doc = " Separation of colors by the relief."]
    Dispersion,
    #[doc = " Specular highlights and rim, from 0 to 1."]
    Highlight,
    #[doc = " Magnifying lens, from 0 to 1 (a slider thumb)."]
    Magnification,
    #[doc = " Blur of what is seen through, in points."]
    Blur,
    #[doc = " Opacity of the matter, from 0 to 1."]
    Opacity,
    #[doc = " Frequency of the waves."]
    Frequency,
    #[doc = " Bending of the waves."]
    Bend,
    #[doc = " Height of the folds."]
    FoldHeight,
    #[doc = " Height of the fine fibers."]
    FiberHeight,
    #[doc = " Frequency of the fibers."]
    FiberFrequency,
    #[doc = " Height of the rounded edge."]
    BezelHeight,
    #[doc = " Width of the rounded edge, in points."]
    BezelWidth,
    #[doc = " Depth of the dent under a press."]
    Pressure,
    #[doc = " Strength of the pulse ring."]
    Pulse,
    #[doc = " Speed of the ring, in points per second."]
    PulseSpeed,
    #[doc = " Width of the ring, in points."]
    PulseWidth,
    #[doc = " Decay of the ring, per second."]
    PulseDecay,
    #[doc = " Strength of the reflection."]
    Reflection,
    #[doc = " How far the reflection is taken."]
    ReflectionOffset,
    #[doc = " Sharpness of the highlights."]
    Shininess,
    #[doc = " Strength of the highlights."]
    Specular,
    #[doc = " Strength of the rim."]
    Rim,
    #[doc = " Shadow of the relief."]
    Shadow,
    #[doc = " Strength of the spectrum's tint."]
    Tint,
    #[doc = " Neutral veil over what is seen through, from 0 to 1."]
    Veil,
    #[doc = " 0 the full matter, 1 only what is seen through, refracted."]
    Clarity,
    #[doc = " Strength of the lens of a magnifying surface."]
    Lens,
    #[doc = " How far the edge bends what is beside it, in points."]
    EdgeRefraction,
    #[doc = " Width of that lens, in points."]
    EdgeWidth,
    #[doc = " How much the folds are seen by themselves."]
    FoldLight,
    #[doc = " The light on the edge (0: none)."]
    EdgeLight,
}
#[doc = " Experimental: how the shape of a view in a `veka_material_group` enters and leaves it."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMaterialTransition {
    #[doc = " It grows out of a neighbour closer than the group's smoothness, and goes back into it. The default."]
    MatchedGeometry,
    #[doc = " It condenses in place."]
    Materialize,
    #[doc = " No motion of its own."]
    Identity,
}
#[doc = " A material and its settings (`veka_material_new`). Opaque. Like a paint, it is consumed by the function"]
#[doc = " that lays it, even on an error."]
pub struct VekaMaterial {
    _private: [u8; 0],
}
#[doc = " An `veka_overflow_priority` that keeps the item in the row, whatever the room."]
pub const VEKA_OVERFLOW_NEVER: f32 = 1.0e30;
#[doc = " Function called when the cursor of a `TextEditor` moves: `line` and `column` (from 1), `offset` (bytes),"]
#[doc = " and the rectangle of the cursor in the window."]
pub type VekaCursorFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        line: i64,
        column: i64,
        offset: i64,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        user: *mut c_void,
    ),
>;
#[doc = " Where `veka_context_menu_on` opens its menu."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaContextTarget {
    #[doc = " Anywhere in the view."]
    All = 0,
    #[doc = " Only beside the rows of a list in the view."]
    Background = 1,
}
#[doc = " Receives any key: its stable name (`\"a\"`, `\"return\"`, `\"f5\"`, valid during the call), the modifiers"]
#[doc = " held (`VEKA_MODIFIER_SHIFT`, `_CONTROL`, `_OPTION`, `_META`: the keys themselves, never `_COMMAND`) and"]
#[doc = " `user`. Returns true when it takes the key."]
pub type VekaKeyFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, modifiers: u32, user: *mut c_void) -> bool,
>;
#[doc = " A right click in a view, at (`x`, `y`) in the view."]
pub type VekaRightClickFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, x: f32, y: f32, user: *mut c_void)>;
#[doc = " Says whether a right click at (`x`, `y`) in the view opens the context menu."]
pub type VekaContextAcceptsFn = Option<unsafe extern "C" fn(x: f32, y: f32, user: *mut c_void) -> bool>;
#[doc = " Where an item of the toolbar goes."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaToolbarItemPlacement {
    #[doc = " In the middle, after the others; those that do not fit go into the « … » menu."]
    Automatic,
    #[doc = " At the start, before the title."]
    Navigation,
    #[doc = " In the center."]
    Principal,
    #[doc = " At the end: the main action."]
    PrimaryAction,
}
#[doc = " Where `veka_searchable` puts its field."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSearchFieldPlacement {
    #[doc = " In the toolbar."]
    Automatic,
    #[doc = " In the toolbar, at its end."]
    Toolbar,
    #[doc = " At the top of the view (a sidebar)."]
    Sidebar,
}
#[doc = " Builds the page of a value of a stack (`value` is valid during the call). The element returned is"]
#[doc = " consumed by Veka; NULL: not a value of this destination."]
pub type VekaPageFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, value: *const c_char, user: *mut c_void) -> *mut VekaElement,
>;
#[doc = " Told the new shares of a split view's panels (`count`, valid during the call) when the person releases"]
#[doc = " a handle."]
pub type VekaFractionsFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, fractions: *const f32, count: usize, user: *mut c_void),
>;
#[doc = " Scrolls vertically."]
pub const VEKA_SCROLL_VERTICAL: u32 = 1;
#[doc = " Scrolls horizontally."]
pub const VEKA_SCROLL_HORIZONTAL: u32 = 2;
#[doc = " The scroll bars."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaScrollIndicators {
    #[doc = " While scrolling and on hover."]
    Automatic,
    #[doc = " Always, when the content is larger."]
    Visible,
    Hidden,
}
#[doc = " The elastic edges."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaScrollBounce {
    #[doc = " Always (by default)."]
    Always,
    #[doc = " Only when the content is larger."]
    BasedOnSize,
    #[doc = " Never: scrolling stops dead at the edges."]
    Never,
}
#[doc = " Where a scroll view stops after a gesture, the wheel or Page Down."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaScrollTargetBehavior {
    #[doc = " A page (the size of the view) at a time."]
    Paging = 0,
    #[doc = " On the edge of a view of `veka_scroll_target_layout`."]
    ViewAligned = 1,
}
#[doc = " How a view is drawn by `veka_scroll_transition` and `veka_visual_effect`. The callback gets it at"]
#[doc = " its identity (opacity and scale 1, no rotation or offset, anchor at the center) and changes it."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaVisualEffect {
    pub opacity: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    #[doc = " Degrees, clockwise."]
    pub rotation: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    #[doc = " The point the scale and the rotation turn around, 0 to 1 in the view (0.5, 0.5: its center)."]
    pub anchor_x: f32,
    pub anchor_y: f32,
}
#[doc = " The frame of a view for `veka_visual_effect`: in the window, and in its nearest scroll view (the window"]
#[doc = " when there is none)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaViewFrame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
}
#[doc = " The effect for `phase` (-1: out of view at the top or leading edge, 0: entirely in view, 1: out at the"]
#[doc = " bottom or trailing edge). Change `effect`."]
pub type VekaScrollTransitionFn =
    Option<unsafe extern "C" fn(phase: f32, effect: *mut VekaVisualEffect, user: *mut c_void)>;
#[doc = " The effect for a view at `frame`. Change `effect`."]
pub type VekaVisualEffectFn = Option<
    unsafe extern "C" fn(frame: *const VekaViewFrame, effect: *mut VekaVisualEffect, user: *mut c_void),
>;
#[doc = " The view came into its scroll view (`visible` true) or went out."]
pub type VekaVisibilityFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, visible: bool, user: *mut c_void)>;
#[doc = " The type of a shader argument."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaShaderArgKind {
    #[doc = " `f32`: `value[0]`."]
    Float = 0,
    #[doc = " `vec2f`: `value[0]` and `value[1]`."]
    Float2 = 1,
    #[doc = " `vec4f`: the color `value` (sRGB red, green, blue, alpha), received premultiplied, in linear light."]
    Color = 2,
}
#[doc = " One argument of a shader function."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaShaderArg {
    pub kind: VekaShaderArgKind,
    pub value: [f32; 4],
}
#[doc = " A WGSL function and its arguments. Everything is copied."]
#[repr(C)]
pub struct VekaShader {
    #[doc = " The WGSL source (UTF-8)."]
    pub source: *const c_char,
    #[doc = " The function called; NULL: `effect`."]
    pub function: *const c_char,
    #[doc = " The arguments after the fixed parameters, at most 8; may be NULL when `arg_count` is 0."]
    pub args: *const VekaShaderArg,
    pub arg_count: usize,
}
#[doc = " The readers of a model kept by the C (a struct of the game, of the app): the views that read it are"]
#[doc = " evaluated again when the C says it changed, and only them."]
pub struct VekaShared {
    _private: [u8; 0],
}
#[doc = " How the numbers of a subtree are combined into one."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaPreferenceReduce {
    Sum,
    Max,
    Min,
    #[doc = " The first one in the order of the tree."]
    First,
    #[doc = " The last one in the order of the tree."]
    Last,
}
#[doc = " The number of a preference, once it is known and each time it changes."]
pub type VekaPreferenceFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, value: f64, user: *mut c_void)>;
#[doc = " A state. Opaque: it is a handle, not a pointer to free."]
pub struct VekaState {
    _private: [u8; 0],
}
#[doc = " Gives the stored settings (a JSON text) that the host kept last time, or NULL the first time. The text"]
#[doc = " is copied before the function returns."]
pub type VekaStorageLoadFn = Option<unsafe extern "C" fn(user: *mut c_void) -> *const c_char>;
#[doc = " Keeps `contents` (UTF-8 JSON, valid during the call), all the settings, after each change."]
pub type VekaStorageSaveFn = Option<unsafe extern "C" fn(contents: *const c_char, user: *mut c_void)>;
#[doc = " A column of `veka_table`. Widths of 0 take the defaults (120 points, from 40 to 1000); the same `min`,"]
#[doc = " `width` and `max` give a fixed width."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaTableColumn {
    pub title: *const c_char,
    pub min_width: f32,
    pub width: f32,
    pub max_width: f32,
    #[doc = " A click on its header sorts the rows with the `compare` function of the table."]
    pub sortable: bool,
    #[doc = " Above 0, the column stretches: it takes `weight` shares of the width left by the fixed columns"]
    #[doc = " (`min_width` stays its minimum). 0: none (without any weight, the last column stretches)."]
    pub weight: f32,
}
#[doc = " Builds the cell of row `row` in column `column`."]
pub type VekaCellFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        row: usize,
        column: usize,
        user: *mut c_void,
    ) -> *mut VekaElement,
>;
#[doc = " Compares rows `a` and `b` in column `column`: negative, 0 or positive."]
pub type VekaCompareFn =
    Option<unsafe extern "C" fn(a: usize, b: usize, column: usize, user: *mut c_void) -> i32>;
#[doc = " The size of a column after the person resized its table: its `width` in points, and its `weight` when it"]
#[doc = " stretches (0 otherwise). Given back as the `width` and `weight` of its `VekaTableColumn`, they restore it"]
#[doc = " (a stretched one: its `weight`; another one: its `width`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct VekaTableColumnSize {
    pub width: f32,
    pub weight: f32,
}
#[doc = " Receives the sizes of the `count` columns of a table (valid during the call)."]
pub type VekaTableColumnsFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        sizes: *const VekaTableColumnSize,
        count: usize,
        user: *mut c_void,
    ),
>;
#[doc = " What a scroll view shows of its content."]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct VekaScrollGeometry {
    #[doc = " How far the content has moved (positive: up or to the left)."]
    pub offset_x: f32,
    pub offset_y: f32,
    pub content_width: f32,
    pub content_height: f32,
    #[doc = " The size of the view."]
    pub width: f32,
    pub height: f32,
    #[doc = " The bottom of the content is in view."]
    pub at_bottom: bool,
}
#[doc = " Receives the geometry of a scroll view (valid during the call)."]
pub type VekaScrollGeometryFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, geometry: *const VekaScrollGeometry, user: *mut c_void),
>;
#[doc = " A button of a notification."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaNotificationAction {
    #[doc = " Given back to `veka_notifications_on_response`."]
    pub id: *const c_char,
    pub title: *const c_char,
}
#[doc = " A notification (`veka_notification_post_ex`). NULL strings are empty; `id` NULL makes one."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaNotification {
    pub id: *const c_char,
    pub title: *const c_char,
    pub subtitle: *const c_char,
    pub body: *const c_char,
    pub actions: *const VekaNotificationAction,
    pub action_count: usize,
    #[doc = " Without the sound of the system."]
    pub silent: bool,
}
#[doc = " Called with the answer of the user to `veka_notifications_request_authorization`."]
pub type VekaAuthorizationFn = Option<unsafe extern "C" fn(granted: bool, user: *mut c_void)>;
#[doc = " Called when the user clicks a notification (`action` NULL) or one of its buttons. The strings live"]
#[doc = " during the call."]
pub type VekaNotificationResponseFn =
    Option<unsafe extern "C" fn(notification: *const c_char, action: *const c_char, user: *mut c_void)>;
#[doc = " No progress on the icon of the app."]
pub const VEKA_APP_PROGRESS_NONE: u32 = 0;
#[doc = " A value from 0 to 1."]
pub const VEKA_APP_PROGRESS_VALUE: u32 = 1;
#[doc = " Work of an unknown length."]
pub const VEKA_APP_PROGRESS_INDETERMINATE: u32 = 2;
#[doc = " Paused at a value."]
pub const VEKA_APP_PROGRESS_PAUSED: u32 = 3;
#[doc = " Stopped by an error at a value."]
pub const VEKA_APP_PROGRESS_ERROR: u32 = 4;
#[doc = " The app does not open at login."]
pub const VEKA_LOGIN_DISABLED: i32 = 0;
#[doc = " The app opens at login."]
pub const VEKA_LOGIN_ENABLED: i32 = 1;
#[doc = " The app asked for it, and the user turned it off in the settings of the system."]
pub const VEKA_LOGIN_NEEDS_APPROVAL: i32 = 2;
#[doc = " The look of an underline or a strikethrough."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLinePattern {
    Solid,
    Dot,
    Dash,
    DashDot,
    DashDotDot,
}
#[doc = " Where a text too long for its lines loses its characters for \"…\"."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTruncation {
    Head,
    Middle,
    Tail,
}
#[doc = " Why content is hidden (`.redacted(reason:)`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaRedactionReason {
    #[doc = " Nothing hidden."]
    None,
    #[doc = " Every text and image shows a placeholder (`.placeholder`)."]
    Placeholder,
    #[doc = " Only the views marked `veka_privacy_sensitive` show a placeholder (`.privacy`)."]
    Privacy,
}
#[doc = " How the lines of a text are aligned with each other."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTextAlignment {
    Leading,
    Center,
    Trailing,
}
#[doc = " Called with the URL (UTF-8, valid during the call) of a link clicked in a text."]
pub type VekaOpenUrlFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, url: *const c_char, user: *mut c_void)>;
#[doc = " The button of a tip was clicked; `id` is the tip's (UTF-8, valid during the call)."]
pub type VekaTipActionFn = Option<unsafe extern "C" fn(id: *const c_char, user: *mut c_void)>;
#[doc = " A tip: its texts, its button and the rules that decide when it is shown. A field left to 0 or NULL is"]
#[doc = " not used; `id` and `title` are required. The strings are copied."]
#[repr(C)]
pub struct VekaTip {
    #[doc = " Names the tip in the settings."]
    pub id: *const c_char,
    pub title: *const c_char,
    pub message: *const c_char,
    #[doc = " A symbol."]
    pub image: *const c_char,
    #[doc = " A button under the message, with `action`."]
    pub action_title: *const c_char,
    pub action: VekaTipActionFn,
    pub user: *mut c_void,
    #[doc = " Shown once this event was donated `event_count` times (0 means 1)."]
    pub event: *const c_char,
    pub event_count: u32,
    #[doc = " True: a rule of yours does not pass yet."]
    pub hidden: bool,
    #[doc = " Invalidated after this many launches (0: no limit)."]
    pub max_display_count: u32,
    #[doc = " Not held back by `veka_tips_frequency`."]
    pub ignores_frequency: bool,
}
#[doc = " Why a tip is not shown any more."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTipInvalidationReason {
    ActionPerformed = 0,
    Closed = 1,
}
#[doc = " How often a new tip may appear."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTipFrequency {
    Immediate = 0,
    Hourly = 1,
    Daily = 2,
    Weekly = 3,
    Monthly = 4,
}
#[doc = " An sRGB color, components from 0 to 1."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VekaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
#[doc = " Function called by an action (click on a button, tap…)."]
pub type VekaActionFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, user: *mut c_void)>;
#[doc = " An action: the function and its pointer `user`."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaAction {
    pub callback: VekaActionFn,
    pub user: *mut c_void,
}
#[doc = " Type of a [`VekaValue`]."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaValueKind {
    Bool,
    Int,
    Number,
    String,
    Color,
    #[doc = " An enum value by its name (`\"title\"`, `\"leading\"`…), in `string`."]
    Enum,
    Action,
    #[doc = " A paint (`VekaPaint*`, copied: the C side keeps it)."]
    Paint,
    #[doc = " A theme (`VekaTheme*`, shared: the C side keeps it)."]
    Theme,
    #[doc = " An animation spec, by value."]
    Animation,
    #[doc = " A transition (`VekaTransition*`, copied: the C side keeps it)."]
    Transition,
    #[doc = " An action that owns its `user` (`veka_action_owned`): consumed by the element it is given to."]
    OwnedAction,
    #[doc = " A state read and changed by the view (`veka_state_value`), like `$name` in `.vk`."]
    State,
}
#[doc = " Content of a [`VekaValue`], according to its type."]
#[repr(C)]
#[derive(Clone, Copy)]
pub union VekaValueData {
    pub boolean: bool,
    pub integer: i64,
    pub number: f64,
    pub string: *const c_char,
    pub color: VekaColor,
    pub action: VekaAction,
    pub paint: *const VekaPaint,
    pub theme: *const VekaTheme,
    pub animation: VekaAnimation,
    pub transition: *const VekaTransition,
    pub owned_action: *mut VekaOwnedAction,
    pub state: VekaStateValue,
}
#[doc = " The type of a state (`veka_state_value`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaStateKind {
    Int,
    Number,
    Bool,
    Color,
    String,
}
#[doc = " A state as a value (`VekaValue` of kind `State`)."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaStateValue {
    pub state: *mut VekaState,
    pub kind: VekaStateKind,
}
#[doc = " A parameter value. Built with `veka_number`, `veka_string`…"]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VekaValue {
    pub kind: VekaValueKind,
    pub data: VekaValueData,
}
#[doc = " A named parameter, for example `{ \"spacing\", veka_number(16) }`."]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VekaParam {
    pub name: *const c_char,
    pub value: VekaValue,
}
#[doc = " An action that owns `user` (`veka_action_owned`). Opaque."]
pub struct VekaOwnedAction {
    _private: [u8; 0],
}
#[doc = " Frees the `user` of an owned action."]
pub type VekaFreeFn = Option<unsafe extern "C" fn(user: *mut c_void)>;
#[doc = " A video being played. Free it with `veka_video_free`: it closes once no view shows it either."]
pub struct VekaVideo {
    _private: [u8; 0],
}
#[doc = " How the picture of a video is projected."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVideoProjection {
    #[doc = " What the name of the file says (`dive_360_TB.mp4`, `talk_180_SBS.mp4`)."]
    Automatic = 0,
    #[doc = " An ordinary video."]
    Flat = 1,
    #[doc = " Half a sphere in front, equirectangular: the usual VR180."]
    Vr180 = 2,
    #[doc = " The whole sphere, equirectangular."]
    Vr360 = 3,
    #[doc = " A round lens that sees 180 degrees."]
    Fisheye180 = 4,
    Fisheye190 = 5,
    Fisheye200 = 6,
    Fisheye220 = 7,
}
#[doc = " Where the pictures of the two eyes are. On a screen, the left one is shown."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVideoStereo {
    #[doc = " What the name of the file and the shape of its frames say."]
    Automatic = 0,
    #[doc = " One picture."]
    Mono = 1,
    SideBySide = 2,
    TopBottom = 3,
}
#[doc = " Where a video is."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVideoStatus {
    #[doc = " Not shown nor played yet."]
    Idle = 0,
    Loading = 1,
    Ready = 2,
    #[doc = " It cannot be played."]
    Failed = 3,
}
#[doc = " A loaded `.vk` file. Opaque; to free with `veka_vk_free`."]
pub struct VekaVk {
    _private: [u8; 0],
}
#[doc = " A piece of data for (or from) a `.vk` file: number, text, boolean, array, record. Opaque. Those that C"]
#[doc = " creates belong to it until it gives them (`veka_data_push`, `veka_data_set`, `veka_vk_set_model` consume"]
#[doc = " them)."]
#[doc = ""]
#[doc = " (On the Rust side, a `VekaData` pointer is a pointer to a `Val`.)"]
pub struct VekaData {
    _private: [u8; 0],
}
#[doc = " The kind of a `VekaData`."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDataKind {
    None,
    Bool,
    Int,
    Float,
    String,
    Array,
    Record,
    #[doc = " Color, symbol, paint…: only readable as text."]
    Other,
}
#[doc = " Receives an `emit` that no view of the file listens to. `value` is only valid during the call (NULL for an"]
#[doc = " event without a value)."]
pub type VekaVkEventFn = Option<
    unsafe extern "C" fn(
        view: *const c_char,
        event: *const c_char,
        value: *const VekaData,
        user: *mut c_void,
    ),
>;
#[doc = " A web page: what it shows, where it goes. Opaque; freed with `veka_web_page_free`. The views that show it"]
#[doc = " keep it."]
pub struct VekaWebPage {
    _private: [u8; 0],
}
#[doc = " What `veka_web_page_text` gives."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWebText {
    #[doc = " The address shown."]
    Url = 0,
    Title = 1,
    #[doc = " Why the last page did not open; `\"\"` if it did."]
    Error = 2,
}
#[doc = " What `veka_web_page_go` does."]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWebAction {
    Reload = 0,
    Stop = 1,
    Back = 2,
    Forward = 3,
}
#[doc = " An extension of a profile. The texts are valid during the call."]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWebExtension {
    #[doc = " For `veka_web_extension_enable` and `veka_web_extension_remove`."]
    pub id: *const c_char,
    pub name: *const c_char,
    pub version: *const c_char,
    #[doc = " Why the engine refused it; NULL if it did not."]
    pub error: *const c_char,
    pub enabled: bool,
}
#[doc = " Gets the value of a script in JSON, or NULL and why it failed. The texts are valid during the call."]
pub type VekaWebScriptFn =
    Option<unsafe extern "C" fn(json: *const c_char, error: *const c_char, user: *mut c_void)>;
#[doc = " Gets one extension."]
pub type VekaWebExtensionFn =
    Option<unsafe extern "C" fn(extension: *const VekaWebExtension, user: *mut c_void)>;
#[doc = " Whether a page may go to `url` (valid during the call)."]
pub type VekaWebNavigateFn = Option<unsafe extern "C" fn(url: *const c_char, user: *mut c_void) -> bool>;
#[doc = r" Every function of `veka.h` (`veka_vstack` is `vstack`). The table only grows: a function is"]
#[doc = r" there when `size` covers its field ([`VekaApi::has`])."]
#[repr(C)]
pub struct VekaApi {
    #[doc = r" `size_of::<VekaApi>()` for this Veka."]
    pub size: usize,
    pub animation_linear: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    pub animation_ease_in: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    pub animation_ease_out: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    pub animation_ease_in_out: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    pub animation_circ_ease_in: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    pub animation_circ_ease_out: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    pub animation_circ_ease_in_out: unsafe extern "C" fn(duration: f32) -> VekaAnimation,
    #[doc = " Cubic Bézier, as `cubic-bezier(x1, y1, x2, y2)` in CSS."]
    pub animation_timing_curve:
        unsafe extern "C" fn(x1: f32, y1: f32, x2: f32, y2: f32, duration: f32) -> VekaAnimation,
    #[doc = " Spring: `response` = period (s), `damping_fraction` = 1 without a bounce."]
    pub animation_spring: unsafe extern "C" fn(response: f32, damping_fraction: f32) -> VekaAnimation,
    #[doc = " Spring with physical parameters."]
    pub animation_interpolating_spring:
        unsafe extern "C" fn(mass: f32, stiffness: f32, damping: f32) -> VekaAnimation,
    #[doc = " The spring without a bounce (the default animation)."]
    pub animation_smooth: unsafe extern "C" fn() -> VekaAnimation,
    #[doc = " A spring with a slight bounce."]
    pub animation_snappy: unsafe extern "C" fn() -> VekaAnimation,
    #[doc = " A spring with a visible bounce."]
    pub animation_bouncy: unsafe extern "C" fn() -> VekaAnimation,
    #[doc = " Starts after `seconds`."]
    pub animation_delay: unsafe extern "C" fn(animation: VekaAnimation, seconds: f32) -> VekaAnimation,
    #[doc = " Multiplies the speed."]
    pub animation_speed: unsafe extern "C" fn(animation: VekaAnimation, speed: f32) -> VekaAnimation,
    #[doc = " Plays `count` times in all."]
    pub animation_repeat:
        unsafe extern "C" fn(animation: VekaAnimation, count: u32, autoreverse: bool) -> VekaAnimation,
    #[doc = " Plays endlessly."]
    pub animation_repeat_forever:
        unsafe extern "C" fn(animation: VekaAnimation, autoreverse: bool) -> VekaAnimation,
    #[doc = " Calls `f`: what the states changed inside change animates with `animation` (layout, colors, opacity,"]
    #[doc = " entrances and exits). As SwiftUI's `withAnimation`."]
    pub with_animation: unsafe extern "C" fn(
        cx: *mut VekaContext,
        animation: VekaAnimation,
        f: VekaWithFn,
        user: *mut c_void,
    ),
    #[doc = " Aucun effet."]
    pub transition_identity: unsafe extern "C" fn() -> *mut VekaTransition,
    #[doc = " The fade (the default transition)."]
    pub transition_opacity: unsafe extern "C" fn() -> *mut VekaTransition,
    #[doc = " Grows from the scale `from` (0: from nothing)."]
    pub transition_scale: unsafe extern "C" fn(from: f32) -> *mut VekaTransition,
    #[doc = " Comes in by the leading edge, goes out by the trailing one."]
    pub transition_slide: unsafe extern "C" fn() -> *mut VekaTransition,
    #[doc = " Comes in and goes out by `edge`."]
    pub transition_move: unsafe extern "C" fn(edge: VekaEdge) -> *mut VekaTransition,
    #[doc = " Comes in by `from`, goes out by the opposite edge, fading."]
    pub transition_push: unsafe extern "C" fn(from: VekaEdge) -> *mut VekaTransition,
    #[doc = " Moved by (x, y) points when it is absent."]
    pub transition_offset: unsafe extern "C" fn(x: f32, y: f32) -> *mut VekaTransition,
    #[doc = " Blurred when it is absent (rendered as a fade for now)."]
    pub transition_blur: unsafe extern "C" fn(radius: f32) -> *mut VekaTransition,
    #[doc = " Both at once (both are consumed)."]
    pub transition_combined:
        unsafe extern "C" fn(a: *mut VekaTransition, b: *mut VekaTransition) -> *mut VekaTransition,
    #[doc = " One transition for the entrance, another one for the exit (both are consumed)."]
    pub transition_asymmetric: unsafe extern "C" fn(
        insertion: *mut VekaTransition,
        removal: *mut VekaTransition,
    ) -> *mut VekaTransition,
    #[doc = " Frees a transition given to nobody."]
    pub transition_free: unsafe extern "C" fn(t: *mut VekaTransition),
    #[doc = " Opacity (0 to 1), animatable."]
    pub opacity: unsafe extern "C" fn(element: *mut VekaElement, opacity: f32) -> *mut VekaElement,
    #[doc = " Moves the drawing without changing the layout, animatable."]
    pub offset: unsafe extern "C" fn(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement,
    #[doc = " Scales the drawing around its center, animatable."]
    pub scale_effect: unsafe extern "C" fn(element: *mut VekaElement, scale: f32) -> *mut VekaElement,
    #[doc = " As `veka_scale_effect`, with one factor per axis."]
    pub scale_effect_xy: unsafe extern "C" fn(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement,
    #[doc = " Turns the drawing around its center (degrees, clockwise), animatable."]
    pub rotation_effect: unsafe extern "C" fn(element: *mut VekaElement, degrees: f32) -> *mut VekaElement,
    #[doc = " Animates the content with `*animation` each time `value` changes. `animation` NULL: do not animate, even"]
    #[doc = " in a `veka_with_animation`."]
    pub animation: unsafe extern "C" fn(
        element: *mut VekaElement,
        animation: *const VekaAnimation,
        value: i64,
    ) -> *mut VekaElement,
    #[doc = " How the content comes in and goes out during an animation. The transition is consumed."]
    pub transition:
        unsafe extern "C" fn(element: *mut VekaElement, transition: *mut VekaTransition) -> *mut VekaElement,
    #[doc = " Links the content to the views with the same `id`: when one disappears and the other appears in the same"]
    #[doc = " animation, the new one starts from the place of the old one."]
    pub matched_geometry_effect:
        unsafe extern "C" fn(element: *mut VekaElement, id: *const c_char) -> *mut VekaElement,
    #[doc = " The identity of the element among its siblings (as `.id()` in Rust): a row keeps its state and animations"]
    #[doc = " when the list changes, and comes in or goes out alone with its transition."]
    pub id: unsafe extern "C" fn(element: *mut VekaElement, id: i64) -> *mut VekaElement,
    #[doc = " Animates the content even when the system asks to reduce motion."]
    pub ignore_reduce_motion: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Calls `callback` when the animations of the content are over."]
    pub on_animation_end: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " An empty timeline (speed 1, no loop)."]
    pub timeline_new: unsafe extern "C" fn() -> *mut VekaTimeline,
    #[doc = " Adds a keyframe to the track `track` (created if needed): `value` at `time` seconds, `curve` easing the"]
    #[doc = " segment that starts from this key."]
    pub timeline_key: unsafe extern "C" fn(
        t: *mut VekaTimeline,
        track: *const c_char,
        time: f32,
        value: f32,
        curve: VekaCurve,
    ),
    #[doc = " A named event at `time` seconds (see `veka_timeline_on_event`)."]
    pub timeline_event: unsafe extern "C" fn(t: *mut VekaTimeline, time: f32, name: *const c_char),
    #[doc = " The duration in seconds (0: up to the last key or the last event)."]
    pub timeline_length: unsafe extern "C" fn(t: *mut VekaTimeline, seconds: f32),
    #[doc = " Starts again from the beginning once at the end."]
    pub timeline_looping: unsafe extern "C" fn(t: *mut VekaTimeline, looping: bool),
    #[doc = " Multiplies the playback speed."]
    pub timeline_speed: unsafe extern "C" fn(t: *mut VekaTimeline, speed: f32),
    pub timeline_free: unsafe extern "C" fn(t: *mut VekaTimeline),
    #[doc = " A timeline state (created the first time with a copy of `*timeline`, found again afterwards), as the other"]
    #[doc = " `veka_state_new_*`. `autoplay`: started as soon as it is created."]
    pub state_new_timeline: unsafe extern "C" fn(
        cx: *mut VekaContext,
        timeline: *const VekaTimeline,
        autoplay: bool,
    ) -> *mut VekaState,
    #[doc = " Starts (or resumes) the playback; at the end, it starts again from the beginning."]
    pub timeline_play: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState),
    pub timeline_pause: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState),
    #[doc = " Pauses and goes back to the beginning."]
    pub timeline_stop: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState),
    #[doc = " Goes to `time` seconds."]
    pub timeline_seek: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, time: f32),
    #[doc = " Changes direction from the present moment."]
    pub timeline_reverse: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState),
    #[doc = " The value of the track `track` at the present moment (0 if it does not exist)."]
    pub timeline_value:
        unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, track: *const c_char) -> f32,
    #[doc = " The present moment, in seconds."]
    pub timeline_time: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> f32,
    pub timeline_is_playing: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> bool,
    #[doc = " Calls `callback` for each event crossed during playback. May be called again at each `body` (the last"]
    #[doc = " function given is kept)."]
    pub timeline_on_event: unsafe extern "C" fn(
        cx: *mut VekaContext,
        s: *mut VekaState,
        callback: VekaEventFn,
        user: *mut c_void,
    ),
    #[doc = " Creates an empty application."]
    pub app_new: unsafe extern "C" fn() -> *mut VekaApp,
    #[doc = " Adds a window of `width` × `height` points. Returns 0, or -1 on error."]
    pub app_add_window: unsafe extern "C" fn(
        app: *mut VekaApp,
        title: *const c_char,
        width: f32,
        height: f32,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " Default settings: 480 × 320, resizable, decoration of the system."]
    pub window_desc_default: unsafe extern "C" fn(title: *const c_char) -> VekaWindowDesc,
    #[doc = " Adds a window with all its settings. Returns 0, or -1 on error."]
    pub app_add_window_ex: unsafe extern "C" fn(
        app: *mut VekaApp,
        desc: *const VekaWindowDesc,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " Declares a window without opening it, under the name `id` (as SwiftUI's `Window(id:)`). It opens with"]
    #[doc = " `veka_open_window(id)`, and comes to the front if it is open already. Returns 0, or -1 on error."]
    pub app_window_group: unsafe extern "C" fn(
        app: *mut VekaApp,
        id: *const c_char,
        desc: *const VekaWindowDesc,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " Opens the window declared under the name `id` (`veka_app_window_group`, or `window` of a `.vk`), or brings"]
    #[doc = " it to the front if it is open already. To call in an action. Returns 0, or -1 on error."]
    pub open_window: unsafe extern "C" fn(id: *const c_char) -> i32,
    #[doc = " Closes the window of the current view (SwiftUI's `dismissWindow()`). To call in an action."]
    pub dismiss_window: unsafe extern "C" fn(),
    #[doc = " Closes the window declared under the name `id`, if it is open. Returns 0, or -1 on error."]
    pub dismiss_window_id: unsafe extern "C" fn(id: *const c_char) -> i32,
    #[doc = " Opens the windows and blocks until the last one closes. Frees `app`. Returns 0, or 1 on error (see"]
    #[doc = " `veka_last_error`)."]
    pub app_run: unsafe extern "C" fn(app: *mut VekaApp) -> i32,
    #[doc = " Frees an application that was not run."]
    pub app_free: unsafe extern "C" fn(app: *mut VekaApp),
    #[doc = " A solid stroke `width` points wide, with butt ends and miter corners."]
    pub stroke_style: unsafe extern "C" fn(width: f32) -> VekaStrokeStyle,
    #[doc = " An empty path, to build with `veka_path_move_to`, `veka_path_line_to`… Free it with `veka_path_free`."]
    pub path_new: unsafe extern "C" fn() -> *mut VekaPath,
    #[doc = " Starts a new figure at (`x`, `y`)."]
    pub path_move_to: unsafe extern "C" fn(path: *mut VekaPath, x: f32, y: f32),
    #[doc = " A straight line to (`x`, `y`)."]
    pub path_line_to: unsafe extern "C" fn(path: *mut VekaPath, x: f32, y: f32),
    #[doc = " A quadratic curve to (`x`, `y`), pulled towards (`cx`, `cy`)."]
    pub path_quad_to: unsafe extern "C" fn(path: *mut VekaPath, cx: f32, cy: f32, x: f32, y: f32),
    #[doc = " A cubic curve to (`x`, `y`), with the controls (`c1x`, `c1y`) and (`c2x`, `c2y`)."]
    pub path_cubic_to:
        unsafe extern "C" fn(path: *mut VekaPath, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32),
    #[doc = " An arc of the circle of center (`x`, `y`), from `start` to `end` degrees (0 to the right, clockwise"]
    #[doc = " on screen), joined by a line to where the path was."]
    pub path_arc:
        unsafe extern "C" fn(path: *mut VekaPath, x: f32, y: f32, radius: f32, start: f32, end: f32),
    #[doc = " Closes the current figure with a line to its start."]
    pub path_close: unsafe extern "C" fn(path: *mut VekaPath),
    #[doc = " Adds the figures of `other` (not freed) to `path`: holes with `VEKA_FILL_RULE_EVEN_ODD`."]
    pub path_append: unsafe extern "C" fn(path: *mut VekaPath, other: *const VekaPath),
    #[doc = " A rectangle."]
    pub path_rect: unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32) -> *mut VekaPath,
    #[doc = " A rectangle with round corners of `radius`."]
    pub path_rounded_rect:
        unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32, radius: f32) -> *mut VekaPath,
    #[doc = " The ellipse inside a rectangle."]
    pub path_ellipse: unsafe extern "C" fn(x: f32, y: f32, width: f32, height: f32) -> *mut VekaPath,
    #[doc = " A circle of center (`x`, `y`)."]
    pub path_circle: unsafe extern "C" fn(x: f32, y: f32, radius: f32) -> *mut VekaPath,
    #[doc = " Frees a path (NULL does nothing). What was drawn with it stays."]
    pub path_free: unsafe extern "C" fn(path: *mut VekaPath),
    #[doc = " A view that draws with `draw(ctx, width, height, user)` each time it is laid out (its size changed,"]
    #[doc = " a state changed). It takes the space it is offered. `user` must stay valid while the view exists."]
    pub canvas: unsafe extern "C" fn(draw: VekaCanvasFn, user: *mut c_void) -> *mut VekaElement,
    #[doc = " Fills the inside of `path` with `color`."]
    pub canvas_fill: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        path: *const VekaPath,
        color: VekaColor,
        rule: VekaFillRule,
    ),
    #[doc = " Fills the inside of `path` with `paint` (a token or a gradient; consumed)."]
    pub canvas_fill_paint: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        path: *const VekaPath,
        paint: *mut VekaPaint,
        rule: VekaFillRule,
    ),
    #[doc = " Strokes `path` with `color` (`style` NULL: a solid line of 1 point)."]
    pub canvas_stroke: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        path: *const VekaPath,
        color: VekaColor,
        style: *const VekaStrokeStyle,
    ),
    #[doc = " Strokes `path` with `paint` (a token or a gradient; consumed)."]
    pub canvas_stroke_paint: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        path: *const VekaPath,
        paint: *mut VekaPaint,
        style: *const VekaStrokeStyle,
    ),
    #[doc = " Draws `text` in the canvas's font and color, its top left corner at (`x`, `y`)."]
    pub canvas_text: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, text: *const c_char, x: f32, y: f32),
    #[doc = " Draws `text` `size` points high (0: the canvas's size) in `color`."]
    pub canvas_text_styled: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        text: *const c_char,
        x: f32,
        y: f32,
        size: f32,
        color: VekaColor,
    ),
    #[doc = " The width and height `text` takes in the canvas's font, in `width` and `height` (either may be NULL)."]
    pub canvas_measure_text:
        unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, text: *const c_char, width: *mut f32, height: *mut f32),
    #[doc = " Draws the part (`u0`, `v0`)–(`u1`, `v1`) (0 to 1) of a host texture in the rectangle, sampled with"]
    #[doc = " `filter`."]
    pub canvas_texture: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        texture: *const VekaTexture,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        u0: f32,
        v0: f32,
        u1: f32,
        v1: f32,
        filter: VekaFilter,
    ),
    #[doc = " As `veka_canvas_texture`, its colors multiplied by `tint` (a white sprite takes the tint's color;"]
    #[doc = " white leaves it as it is)."]
    pub canvas_texture_tinted: unsafe extern "C" fn(
        ctx: *mut VekaCanvasCtx,
        texture: *const VekaTexture,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        u0: f32,
        v0: f32,
        u1: f32,
        v1: f32,
        filter: VekaFilter,
        tint: VekaColor,
    ),
    #[doc = " Only what falls inside the rectangle is drawn after this (until the end of the layer)."]
    pub canvas_clip: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, x: f32, y: f32, width: f32, height: f32),
    #[doc = " Moves what is drawn after this."]
    pub canvas_translate: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, x: f32, y: f32),
    #[doc = " Scales what is drawn after this, from the origin."]
    pub canvas_scale: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, x: f32, y: f32),
    #[doc = " Rotates what is drawn after this around the origin, by `degrees` clockwise on screen."]
    pub canvas_rotate: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, degrees: f32),
    #[doc = " Multiplies the opacity of what is drawn after this."]
    pub canvas_opacity: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, opacity: f32),
    #[doc = " Opens a layer: the transforms, clips and opacity set until `veka_canvas_end_layer` stop there, and"]
    #[doc = " what is drawn in it is composited once with `opacity` (1: no group, only the scope)."]
    pub canvas_begin_layer: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx, opacity: f32),
    #[doc = " Closes the layer of the last `veka_canvas_begin_layer`."]
    pub canvas_end_layer: unsafe extern "C" fn(ctx: *mut VekaCanvasCtx),
    #[doc = " The default style: no area, no rule, automatic range, a grid with labels, lines of 2."]
    pub chart_style: unsafe extern "C" fn() -> VekaChartStyle,
    #[doc = " A line chart of `count` series (copied; at least one), drawn with `style` (NULL: the default)."]
    #[doc = ""]
    #[doc = " # Safety"]
    #[doc = " `series` points to `count` series whose `values` point to `count` floats each; `style` is NULL or"]
    #[doc = " valid."]
    pub chart: unsafe extern "C" fn(
        series: *const VekaChartSeries,
        count: usize,
        style: *const VekaChartStyle,
    ) -> *mut VekaElement,
    #[doc = " As `veka_chart`, with the sample under the pointer in `selection` (an int state, -1 for none; NULL:"]
    #[doc = " kept by the chart), and `tooltip` to mark it with its values (`veka_chart` does)."]
    #[doc = ""]
    #[doc = " # Safety"]
    #[doc = " As `veka_chart`; `selection` is NULL or an int state."]
    pub chart_ex: unsafe extern "C" fn(
        series: *const VekaChartSeries,
        count: usize,
        style: *const VekaChartStyle,
        selection: *mut VekaState,
        tooltip: bool,
    ) -> *mut VekaElement,
    #[doc = " The text of the clipboard (`\"\"` when it has none). Valid until the next call."]
    pub clipboard_text: unsafe extern "C" fn() -> *const c_char,
    #[doc = " Puts `text` on the clipboard."]
    pub clipboard_set_text: unsafe extern "C" fn(text: *const c_char),
    #[doc = " Puts `text` (may be NULL) and `len` bytes of `data` of `kind` on the clipboard. Other apps see the text;"]
    #[doc = " those that know `kind` read the data with `veka_clipboard_data`."]
    pub clipboard_set:
        unsafe extern "C" fn(text: *const c_char, kind: *const c_char, data: *const u8, len: usize),
    #[doc = " The data of `kind` on the clipboard and its length in `len`, or NULL when there is none. Valid until"]
    #[doc = " the next call."]
    pub clipboard_data: unsafe extern "C" fn(kind: *const c_char, len: *mut usize) -> *const u8,
    #[doc = " Any point (`VEKA_UNIT_CENTER`… for the usual ones)."]
    pub unit_point: unsafe extern "C" fn(x: f32, y: f32) -> VekaUnitPoint,
    #[doc = " Une couleur unie."]
    pub solid: unsafe extern "C" fn(color: VekaColor) -> *mut VekaPaint,
    #[doc = " A theme token by its name (`\"Accent\"`, `\"Foreground\"`, `\"Brand.Background\"`…). An unknown token shows in"]
    #[doc = " magenta."]
    pub token: unsafe extern "C" fn(name: *const c_char, hierarchy: VekaHierarchy) -> *mut VekaPaint,
    #[doc = " Linear gradient from `from` to `to`, colors spread evenly."]
    pub linear_gradient: unsafe extern "C" fn(
        colors: *const VekaColor,
        count: usize,
        from: VekaUnitPoint,
        to: VekaUnitPoint,
    ) -> *mut VekaPaint,
    #[doc = " Radial gradient around `center`, radii in points."]
    pub radial_gradient: unsafe extern "C" fn(
        colors: *const VekaColor,
        count: usize,
        center: VekaUnitPoint,
        start_radius: f32,
        end_radius: f32,
    ) -> *mut VekaPaint,
    #[doc = " Elliptical gradient: radii as a fraction of half the size of the shape (0 to 1)."]
    pub elliptical_gradient: unsafe extern "C" fn(
        colors: *const VekaColor,
        count: usize,
        center: VekaUnitPoint,
        start_fraction: f32,
        end_fraction: f32,
    ) -> *mut VekaPaint,
    #[doc = " Angular gradient around `center`: angles in degrees, clockwise from the right."]
    pub angular_gradient: unsafe extern "C" fn(
        colors: *const VekaColor,
        count: usize,
        center: VekaUnitPoint,
        start_angle: f32,
        end_angle: f32,
    ) -> *mut VekaPaint,
    #[doc = " Mesh gradient of `width` × `height` points (at least 2 × 2), colors row by row. `positions` may be NULL:"]
    #[doc = " regular grid."]
    pub mesh_gradient: unsafe extern "C" fn(
        width: usize,
        height: usize,
        positions: *const VekaUnitPoint,
        colors: *const VekaColor,
    ) -> *mut VekaPaint,
    #[doc = " Replaces the stops of a gradient (to put tokens or free positions in it). For a mesh gradient, the colors"]
    #[doc = " of the points in order (the positions of the stops are ignored). `paint` is consumed; returns the changed"]
    #[doc = " paint, or NULL."]
    pub paint_stops:
        unsafe extern "C" fn(paint: *mut VekaPaint, stops: *const VekaStop, count: usize) -> *mut VekaPaint,
    #[doc = " Chooses the interpolation space of a gradient. `paint` is consumed; returns the changed paint (unchanged"]
    #[doc = " if it is not a gradient)."]
    pub paint_space: unsafe extern "C" fn(paint: *mut VekaPaint, space: VekaColorSpace) -> *mut VekaPaint,
    #[doc = " A copy of the paint (which is not consumed)."]
    pub paint_copy: unsafe extern "C" fn(paint: *const VekaPaint) -> *mut VekaPaint,
    #[doc = " Frees a paint that was given to nobody."]
    pub paint_free: unsafe extern "C" fn(paint: *mut VekaPaint),
    #[doc = " Fills a shape with a paint (consumed)."]
    pub fill_paint:
        unsafe extern "C" fn(element: *mut VekaElement, paint: *mut VekaPaint) -> *mut VekaElement,
    #[doc = " Outline of a shape with a paint (consumed)."]
    pub stroke_paint: unsafe extern "C" fn(
        element: *mut VekaElement,
        paint: *mut VekaPaint,
        line_width: f32,
    ) -> *mut VekaElement,
    #[doc = " Color of the text and of the unfilled shapes of the content (paint consumed)."]
    pub foreground_paint:
        unsafe extern "C" fn(element: *mut VekaElement, paint: *mut VekaPaint) -> *mut VekaElement,
    #[doc = " Accent color of the content (paint consumed)."]
    pub tint_paint:
        unsafe extern "C" fn(element: *mut VekaElement, paint: *mut VekaPaint) -> *mut VekaElement,
    #[doc = " Background behind the content (paint consumed)."]
    pub background_paint:
        unsafe extern "C" fn(element: *mut VekaElement, paint: *mut VekaPaint) -> *mut VekaElement,
    #[doc = " Applies a theme to the content. The theme is not consumed."]
    pub theme: unsafe extern "C" fn(element: *mut VekaElement, theme: *const VekaTheme) -> *mut VekaElement,
    #[doc = " Forces the light or dark mode of the content (otherwise: the one of the system)."]
    pub color_scheme:
        unsafe extern "C" fn(element: *mut VekaElement, scheme: VekaColorScheme) -> *mut VekaElement,
    #[doc = " Adds `amount` (-1 to 1) to each component of the colors of the content."]
    pub brightness: unsafe extern "C" fn(element: *mut VekaElement, amount: f32) -> *mut VekaElement,
    #[doc = " Contrast of the content (1 = unchanged)."]
    pub contrast: unsafe extern "C" fn(element: *mut VekaElement, amount: f32) -> *mut VekaElement,
    #[doc = " Saturation of the content (0 = gray, 1 = unchanged)."]
    pub saturation: unsafe extern "C" fn(element: *mut VekaElement, amount: f32) -> *mut VekaElement,
    #[doc = " Hue rotation of the content, in degrees."]
    pub hue_rotation: unsafe extern "C" fn(element: *mut VekaElement, amount: f32) -> *mut VekaElement,
    #[doc = " Grayscale (0 = unchanged, 1 = entirely gray)."]
    pub grayscale: unsafe extern "C" fn(element: *mut VekaElement, amount: f32) -> *mut VekaElement,
    #[doc = " An empty theme: any missing token comes from `parent` (which may be NULL), then from Veka. The parent is"]
    #[doc = " copied: changing it afterwards does not change this theme."]
    pub theme_new: unsafe extern "C" fn(name: *const c_char, parent: *const VekaTheme) -> *mut VekaTheme,
    #[doc = " Value of a token in light mode and in dark mode (`dark` NULL: the same). The paints are consumed. Returns"]
    #[doc = " 0, or -1 on error."]
    pub theme_set_color: unsafe extern "C" fn(
        theme: *mut VekaTheme,
        token: *const c_char,
        light: *mut VekaPaint,
        dark: *mut VekaPaint,
    ) -> i32,
    #[doc = " A design measure of the theme (`\"CornerRadius.Card\"`…). Returns 0, or -1 on error."]
    pub theme_set_metric: unsafe extern "C" fn(theme: *mut VekaTheme, name: *const c_char, value: f32) -> i32,
    #[doc = " Frees a theme. The elements that use it keep their copy."]
    pub theme_free: unsafe extern "C" fn(theme: *mut VekaTheme),
    #[doc = " A switch with a label (NULL: none), bound to a boolean state."]
    pub toggle: unsafe extern "C" fn(title: *const c_char, is_on: *mut VekaState) -> *mut VekaElement,
    #[doc = " A slider bound to a number state, from `min` to `max`; `step` > 0 makes it go step by step."]
    pub slider:
        unsafe extern "C" fn(value: *mut VekaState, min: f64, max: f64, step: f64) -> *mut VekaElement,
    #[doc = " The slider `element` (from `veka_slider`) also lets its value be typed (`on`): a click that does not move"]
    #[doc = " opens a number field in its place (Enter or a click elsewhere keeps the value typed, Escape goes back);"]
    #[doc = " dragging still moves the knob."]
    pub slider_exact_entry: unsafe extern "C" fn(element: *mut VekaElement, on: bool) -> *mut VekaElement,
    #[doc = " Two buttons − and + with a label, bound to an integer state, from `min` to `max` by steps of `step`."]
    pub stepper: unsafe extern "C" fn(
        title: *const c_char,
        value: *mut VekaState,
        min: i64,
        max: i64,
        step: i64,
    ) -> *mut VekaElement,
    #[doc = " A choice among `count` labels, bound to an integer state: the place of the choice (0, 1…)."]
    pub picker: unsafe extern "C" fn(
        title: *const c_char,
        selection: *mut VekaState,
        labels: *const *const c_char,
        count: usize,
        style: VekaPickerStyle,
    ) -> *mut VekaElement,
    #[doc = " A thin line: horizontal in a `veka_vstack`, vertical in a `veka_hstack`."]
    pub divider: unsafe extern "C" fn() -> *mut VekaElement,
    #[doc = " `element` can be dragged with one item of `kind` (NULL: `\"text\"`) and the `len` bytes at `data`"]
    #[doc = " (copied). The view follows the pointer in transparency; a text or file goes out to other apps."]
    pub draggable: unsafe extern "C" fn(
        element: *mut VekaElement,
        kind: *const c_char,
        data: *const u8,
        len: usize,
    ) -> *mut VekaElement,
    #[doc = " `drop(cx, items, count, x, y, user)` when items of one of the `kind_count` `kinds` are dropped on"]
    #[doc = " `element` (only those items; `kind_count` 0: any). `targeted` (may be NULL) is told when a drag it"]
    #[doc = " takes is over the view, to highlight it."]
    pub drop_destination: unsafe extern "C" fn(
        element: *mut VekaElement,
        kinds: *const *const c_char,
        kind_count: usize,
        drop: VekaDropFn,
        targeted: VekaTargetedFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A tooltip: `text` shows after the pointer rests on `element` a moment."]
    pub help: unsafe extern "C" fn(element: *mut VekaElement, text: *const c_char) -> *mut VekaElement,
    #[doc = " The rows of the lists in `element` can be dragged to another place: `callback` gets their identities"]
    #[doc = " (rows identified by a text in `.vk` are not passed)."]
    pub on_move: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaMoveFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The drop destinations of `element` look at a drag before taking it: `accepts` gets the items of their"]
    #[doc = " kinds and the location, while the drag is over the view, and returns `false` to refuse it there (no"]
    #[doc = " highlight, no drop). Put it after `veka_drop_destination`."]
    pub drop_accepts: unsafe extern "C" fn(
        element: *mut VekaElement,
        accepts: VekaDropAcceptsFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A tooltip that shows the view `tip` (consumed: an image, a text with its shortcut…) at its ideal size."]
    pub help_view: unsafe extern "C" fn(element: *mut VekaElement, tip: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Host mode: a drag from another app (the engine's content browser, the system) over the view, at"]
    #[doc = " (`x`, `y`) in points, with `count` items (copied). Returns 1 if a view takes it there (show a copy"]
    #[doc = " cursor), 0 if not, -1 on error."]
    pub host_external_drag: unsafe extern "C" fn(
        host: *mut VekaHost,
        phase: VekaExternalDragPhase,
        x: f32,
        y: f32,
        items: *const VekaDragItem,
        count: usize,
    ) -> i32,
    #[doc = " Host mode: a drag of a view that left the host's view, for the host to carry on (to the engine or"]
    #[doc = " the system). Calls `out(cx, items, count, 0, 0, user)` with its text and file items and returns 1,"]
    #[doc = " or returns 0 when there is none. Ask after each event."]
    pub host_take_drag: unsafe extern "C" fn(host: *mut VekaHost, out: VekaDropFn, user: *mut c_void) -> i32,
    #[doc = " A label next to the pointer while a drag is over the drop destinations of `element` (\"Attach Lamp to"]
    #[doc = " Room\"), or the reason they refuse it. Put it after `veka_drop_destination`."]
    pub drop_hint: unsafe extern "C" fn(
        element: *mut VekaElement,
        hint: VekaDropHintFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Calls `moved(cx, items, count, x, y, user)` each time a drag that the drop destinations of `element` take"]
    #[doc = " moves over them (`x`, `y` in the destination), to draw a preview of the drop (an asset placed in a"]
    #[doc = " viewport). The items are valid during the call. The drag left, dropped or was cancelled when their"]
    #[doc = " `targeted` callback gets `false`. Put it after `veka_drop_destination`."]
    pub on_drop_move: unsafe extern "C" fn(
        element: *mut VekaElement,
        moved: VekaDropFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Cancels the drag in progress started in a window of the app, as Escape does: nothing is dropped and the"]
    #[doc = " destination under the pointer gets `targeted` false. Call it from a callback (a drop move, a key); it"]
    #[doc = " takes effect at the end of the current event."]
    pub drag_cancel: unsafe extern "C" fn(),
    #[doc = " The views inside `element` take no clicks, keys, focus, drops or shortcuts, and are drawn lighter"]
    #[doc = " (`true`). Their tooltips still show."]
    pub disabled: unsafe extern "C" fn(element: *mut VekaElement, disabled: bool) -> *mut VekaElement,
    #[doc = " A plain number, no fixed precision, no range."]
    pub number_format: unsafe extern "C" fn() -> VekaNumberFormat,
    #[doc = " A field that edits a number state (`veka_state_new_number`), like SwiftUI's"]
    #[doc = " `TextField(value:format:)`: the value is written at the end of editing (Enter, another click, Tab);"]
    #[doc = " text that is not a number, or Escape, gives the last value back. `format` NULL: a plain number."]
    pub number_field: unsafe extern "C" fn(
        placeholder: *const c_char,
        value: *mut VekaState,
        format: *const VekaNumberFormat,
    ) -> *mut VekaElement,
    #[doc = " As `veka_number_field`, for a whole-number state (`veka_state_new_int`)."]
    pub int_field: unsafe extern "C" fn(
        placeholder: *const c_char,
        value: *mut VekaState,
        format: *const VekaNumberFormat,
    ) -> *mut VekaElement,
    #[doc = " Calls `changed` when a text field of `element` begins or ends editing (one undo step per edit)."]
    pub on_editing_changed: unsafe extern "C" fn(
        element: *mut VekaElement,
        changed: VekaEditingFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The selection of the text fields of `element`, both ways, in two whole-number states: its start and"]
    #[doc = " end in bytes of the text (equal: the cursor; -1 while nothing is known). Set both to select by code."]
    pub text_selection: unsafe extern "C" fn(
        element: *mut VekaElement,
        start: *mut VekaState,
        end: *mut VekaState,
    ) -> *mut VekaElement,
    #[doc = " As `veka_color_picker`, with the numbers of its fields in `range`."]
    pub color_picker_range: unsafe extern "C" fn(
        title: *const c_char,
        selection: *mut VekaState,
        with_opacity: bool,
        range: VekaChannelRange,
    ) -> *mut VekaElement,
    #[doc = " As `veka_color_picker_range`, with the channels' number fields in the row beside the swatch (for an"]
    #[doc = " inspector); a click on the swatch opens the panel."]
    pub color_picker_inline: unsafe extern "C" fn(
        title: *const c_char,
        selection: *mut VekaState,
        with_opacity: bool,
        range: VekaChannelRange,
    ) -> *mut VekaElement,
    #[doc = " Put on the content of a sheet or popover: Escape and a click beside it no longer close it (`true`),"]
    #[doc = " only its state."]
    pub interactive_dismiss_disabled:
        unsafe extern "C" fn(element: *mut VekaElement, disabled: bool) -> *mut VekaElement,
    #[doc = " Backdrop blur: radius 20, rectangle, tint of the window background at 15%, saturation 1.4."]
    pub backdrop_default: unsafe extern "C" fn() -> VekaBackdrop,
    #[doc = " `veka_frosted_glass_default`, removed: an empty slot."]
    pub removed_160: Option<unsafe extern "C" fn()>,
    #[doc = " Blurs what is drawn behind `element` (consumed). `tint` (consumed) may be NULL: tint of the window"]
    #[doc = " background."]
    pub backdrop: unsafe extern "C" fn(
        element: *mut VekaElement,
        blur: *const VekaBackdrop,
        tint: *mut VekaPaint,
    ) -> *mut VekaElement,
    #[doc = " Backdrop blur of radius `radius` (rectangle, default settings)."]
    pub backdrop_blur: unsafe extern "C" fn(element: *mut VekaElement, radius: f32) -> *mut VekaElement,
    #[doc = " `veka_frosted_glass`, removed: an empty slot."]
    pub removed_163: Option<unsafe extern "C" fn()>,
    #[doc = " `veka_glass_regular`, removed: an empty slot."]
    pub removed_164: Option<unsafe extern "C" fn()>,
    #[doc = " `veka_glass_clear`, removed: an empty slot."]
    pub removed_165: Option<unsafe extern "C" fn()>,
    #[doc = " `veka_glass`, removed: an empty slot."]
    pub removed_166: Option<unsafe extern "C" fn()>,
    #[doc = " `veka_glass_group`, removed: an empty slot."]
    pub removed_167: Option<unsafe extern "C" fn()>,
    #[doc = " `veka_liquid_distortion`, removed: an empty slot."]
    pub removed_168: Option<unsafe extern "C" fn()>,
    #[doc = " Sets the quality of the backdrop effects of all windows (by default: `HIGH`)."]
    pub app_set_backdrop_quality:
        unsafe extern "C" fn(app: *mut VekaApp, quality: VekaBackdropQuality) -> i32,
    #[doc = " Blends `element` with what is drawn behind it, as a whole (the subtree is first drawn apart). Takes"]
    #[doc = " `element` back."]
    pub blend_mode: unsafe extern "C" fn(element: *mut VekaElement, mode: VekaBlendMode) -> *mut VekaElement,
    #[doc = " Draws `element` apart before compositing it: an opacity applied afterwards makes it transparent as a"]
    #[doc = " whole. Takes `element` back."]
    pub compositing_group: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Builds any component of the schema by its name (`\"VStack\"`, `\"Text\"`…). The children are consumed."]
    pub element: unsafe extern "C" fn(
        name: *const c_char,
        params_ptr: *const VekaParam,
        params_count: usize,
        children: *const *mut VekaElement,
        children_count: usize,
    ) -> *mut VekaElement,
    #[doc = " Applies any modifier of the schema by its name (`\"padding\"`, `\"fill\"`…). `element` is consumed."]
    pub modifier: unsafe extern "C" fn(
        element: *mut VekaElement,
        name: *const c_char,
        params_ptr: *const VekaParam,
        params_count: usize,
    ) -> *mut VekaElement,
    #[doc = " Frees an element that was given to nobody."]
    pub element_free: unsafe extern "C" fn(element: *mut VekaElement),
    #[doc = " Text (UTF-8, copied), translated by the loaded catalogs (`veka_strings_load`) when they have it;"]
    #[doc = " `veka_text_verbatim` never is."]
    pub text: unsafe extern "C" fn(content: *const c_char) -> *mut VekaElement,
    pub rectangle: unsafe extern "C" fn() -> *mut VekaElement,
    pub rounded_rect: unsafe extern "C" fn(corner_radius: f32) -> *mut VekaElement,
    pub capsule: unsafe extern "C" fn() -> *mut VekaElement,
    pub circle: unsafe extern "C" fn() -> *mut VekaElement,
    pub ellipse: unsafe extern "C" fn() -> *mut VekaElement,
    #[doc = " Flexible space in a stack."]
    pub spacer: unsafe extern "C" fn() -> *mut VekaElement,
    #[doc = " Button: `action` is called at each click with `user`. NULL: the button does nothing (the \"Cancel\" button"]
    #[doc = " of a `veka_alert`, for instance)."]
    pub button: unsafe extern "C" fn(
        title: *const c_char,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Vertical stack. The `count` elements are consumed."]
    pub vstack:
        unsafe extern "C" fn(spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " Horizontal stack. The `count` elements are consumed."]
    pub hstack:
        unsafe extern "C" fn(spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " Stack in depth (the first element is at the back). The `count` elements are consumed."]
    pub zstack: unsafe extern "C" fn(items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " Same margin on the four sides."]
    pub padding: unsafe extern "C" fn(element: *mut VekaElement, all: f32) -> *mut VekaElement,
    #[doc = " Imposed size. A negative value leaves this dimension free."]
    pub frame: unsafe extern "C" fn(element: *mut VekaElement, width: f32, height: f32) -> *mut VekaElement,
    #[doc = " Fills a shape."]
    pub fill: unsafe extern "C" fn(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement,
    #[doc = " Strokes the outline of a shape."]
    pub stroke:
        unsafe extern "C" fn(element: *mut VekaElement, c: VekaColor, line_width: f32) -> *mut VekaElement,
    #[doc = " Color of the text and of the unfilled shapes of the content."]
    pub foreground: unsafe extern "C" fn(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement,
    #[doc = " Accent color (buttons…)."]
    pub tint: unsafe extern "C" fn(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement,
    #[doc = " Colored background behind the content."]
    pub background: unsafe extern "C" fn(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement,
    #[doc = " Style of the text of the content."]
    pub font: unsafe extern "C" fn(element: *mut VekaElement, font: VekaFont) -> *mut VekaElement,
    #[doc = " Weight of the text of the content."]
    pub font_weight: unsafe extern "C" fn(element: *mut VekaElement, weight: VekaWeight) -> *mut VekaElement,
    #[doc = " Calls `callback` when the content is tapped (clicked)."]
    pub on_tap: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The view moves the window when it is dragged (double-click: zoom)."]
    pub window_drag_area: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " The view becomes the button `control` of the window."]
    pub window_control:
        unsafe extern "C" fn(element: *mut VekaElement, control: VekaWindowControl) -> *mut VekaElement,
    #[doc = " A window button drawn by Veka, in the style of the system."]
    pub window_button: unsafe extern "C" fn(control: VekaWindowControl) -> *mut VekaElement,
    #[doc = " A ready-made title bar (title and buttons placed as on the system)."]
    pub title_bar: unsafe extern "C" fn(title: *const c_char) -> *mut VekaElement,
    #[doc = " Registers the font file at `path` (TTF, OTF or a collection). Returns its first family, for"]
    #[doc = " `veka_font_custom`, or `\"\"` when the file can't be read or isn't a font. Valid until the next call."]
    pub font_register_file: unsafe extern "C" fn(path: *const c_char) -> *const c_char,
    #[doc = " Registers a font from `len` bytes of `data` (copied). Returns its first family, or `\"\"`."]
    pub font_register: unsafe extern "C" fn(data: *const u8, len: usize) -> *const c_char,
    #[doc = " Merges `family` into every font: its glyphs (emoji, symbols, another script) fill their gaps."]
    pub font_merge: unsafe extern "C" fn(family: *const c_char),
    #[doc = " The text of the content in `family` (registered with `veka_font_register*`) at `size` points; it grows"]
    #[doc = " with the size of text like the styles."]
    pub font_custom:
        unsafe extern "C" fn(element: *mut VekaElement, family: *const c_char, size: f32) -> *mut VekaElement,
    #[doc = " The size of text of the content: its text styles and custom fonts follow it."]
    pub dynamic_type_size:
        unsafe extern "C" fn(element: *mut VekaElement, size: VekaDynamicTypeSize) -> *mut VekaElement,
    #[doc = " A drag on `element`: `changed` while it moves (once past `minimum_distance` points; 0 from the press),"]
    #[doc = " `ended` at the release. Either may be NULL."]
    pub drag_gesture: unsafe extern "C" fn(
        element: *mut VekaElement,
        minimum_distance: f32,
        changed: VekaDragFn,
        ended: VekaDragFn,
        priority: VekaGesturePriority,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `count` clicks in a row on `element` (2: a double click): `tapped(cx, x, y, count, user)`."]
    pub spatial_tap_gesture: unsafe extern "C" fn(
        element: *mut VekaElement,
        count: u32,
        tapped: VekaTapFn,
        priority: VekaGesturePriority,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " As `veka_spatial_tap_gesture`, for the mouse buttons of `buttons` (`VEKA_BUTTON_*` bits):"]
    #[doc = " `VEKA_BUTTON_SECONDARY` for an action on a right click, without the context menu."]
    pub spatial_tap_gesture_buttons: unsafe extern "C" fn(
        element: *mut VekaElement,
        count: u32,
        buttons: u32,
        tapped: VekaTapButtonFn,
        priority: VekaGesturePriority,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A pinch on `element` (trackpad; ⌃ + wheel on Windows): `changed` while the fingers move, `ended`"]
    #[doc = " when they lift. Either may be NULL."]
    pub magnify_gesture: unsafe extern "C" fn(
        element: *mut VekaElement,
        changed: VekaMagnifyFn,
        ended: VekaMagnifyFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `hover(cx, true, user)` when the pointer enters `element`, `hover(cx, false, user)` when it leaves."]
    pub on_hover: unsafe extern "C" fn(
        element: *mut VekaElement,
        hover: VekaHoverFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `hover(cx, true, x, y, user)` each time the pointer moves over `element`, then `hover(cx, false, 0, 0,"]
    #[doc = " user)` when it leaves."]
    pub on_continuous_hover: unsafe extern "C" fn(
        element: *mut VekaElement,
        hover: VekaContinuousHoverFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `wheel(…)` for each turn of the wheel or move on the trackpad over `element`, which takes it (a scroll"]
    #[doc = " view around does not scroll)."]
    pub on_scroll_wheel: unsafe extern "C" fn(
        element: *mut VekaElement,
        wheel: VekaScrollWheelFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `changed(…)` with `element`'s rectangle in the window when it appears and each time it changes."]
    pub on_geometry_change: unsafe extern "C" fn(
        element: *mut VekaElement,
        changed: VekaGeometryFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The pointer is taken over all of `shape` (in `element`'s rectangle), its gaps included."]
    pub content_shape:
        unsafe extern "C" fn(element: *mut VekaElement, shape: VekaHitShape) -> *mut VekaElement,
    #[doc = " `false`: `element` and what it holds let the pointer through to the views behind."]
    pub allows_hit_testing: unsafe extern "C" fn(element: *mut VekaElement, allows: bool) -> *mut VekaElement,
    #[doc = " Opens the system's default GPU (a software one if there is none). Free it with `veka_gpu_free`, or"]
    #[doc = " give it to `veka_host_new`, which takes it."]
    pub gpu_new_default: unsafe extern "C" fn() -> *mut VekaGpu,
    #[doc = " Frees a GPU nobody took."]
    pub gpu_free: unsafe extern "C" fn(gpu: *mut VekaGpu),
    #[doc = " Creates a host with a view built like a window's (`setup` then `body`, called again when a state"]
    #[doc = " changes). `gpu` is taken (NULL: Veka opens its own). NULL on error (see `veka_last_error`)."]
    pub host_new: unsafe extern "C" fn(
        gpu: *mut VekaGpu,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> *mut VekaHost,
    #[doc = " Creates a host that shows the view `view_name` of a `.vk` file (hot reload with `veka_vk_reload`)."]
    #[doc = " The file must stay alive as long as the host."]
    pub host_new_vk:
        unsafe extern "C" fn(gpu: *mut VekaGpu, vk: *mut VekaVk, view_name: *const c_char) -> *mut VekaHost,
    #[doc = " The size of the Veka area in points, and the display scale (2.0 on a Retina screen, 1.5 at 150 %)."]
    pub host_resize: unsafe extern "C" fn(host: *mut VekaHost, width: f32, height: f32, scale: f32) -> i32,
    #[doc = " Gives Veka an event. Returns what it took, as `VEKA_TAKEN_*` bits: do not act on it yourself."]
    pub host_event: unsafe extern "C" fn(host: *mut VekaHost, event: *const VekaHostEvent) -> u32,
    #[doc = " What Veka wants right now (`VEKA_TAKEN_*` bits), like ImGui's `WantCaptureMouse`,"]
    #[doc = " `WantCaptureKeyboard` and `WantTextInput`."]
    pub host_wants: unsafe extern "C" fn(host: *mut VekaHost) -> u32,
    #[doc = " The cursor the views under the pointer ask for."]
    pub host_cursor: unsafe extern "C" fn(host: *mut VekaHost) -> VekaCursor,
    #[doc = " 1 if something changed or animates (draw), 0 at rest (Veka does no work), -1 on error."]
    pub host_needs_frame: unsafe extern "C" fn(host: *mut VekaHost) -> i32,
    #[doc = " The size of the picture in pixels, `width * scale` by `height * scale`."]
    pub host_pixel_size: unsafe extern "C" fn(host: *mut VekaHost, width: *mut u32, height: *mut u32) -> i32,
    #[doc = " The universal fallback: advances the animations to `now` (the host's time, in seconds) and, if"]
    #[doc = " something changed, draws and writes the picture as RGBA (8 bits, sRGB, rows from the top) into"]
    #[doc = " `pixels`, which holds `capacity` bytes. Returns 1 if it drew, 0 if nothing changed (`pixels` is left"]
    #[doc = " as it was), -1 on error (`veka_last_error`; a buffer too small is an error). `width` and `height`"]
    #[doc = " (each may be NULL) get the size in pixels."]
    pub host_render_rgba: unsafe extern "C" fn(
        host: *mut VekaHost,
        now: f64,
        pixels: *mut u8,
        capacity: usize,
        width: *mut u32,
        height: *mut u32,
    ) -> i32,
    #[doc = " Frees the host. Synchronous: when it returns, no callback of yours runs again and the GPU"]
    #[doc = " resources of this host are released, so a new host can be made at once on the same window."]
    pub host_free: unsafe extern "C" fn(host: *mut VekaHost),
    #[doc = " A zone of the host: `element` (consumed) keeps its place in the layout, but the pointer that falls on"]
    #[doc = " it goes to the host (a game viewport). `callback` gets the rectangle on the first layout and each time"]
    #[doc = " it changes, to convert coordinates. `user` must stay valid as long as the view exists."]
    pub host_passthrough: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaZoneFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Veka on the host's Vulkan device: it submits to the host's queue and never destroys these objects,"]
    #[doc = " which must outlive the GPU and every host made with it. NULL on error (`veka_last_error`). Give it to"]
    #[doc = " `veka_host_new`, or free it with `veka_gpu_free`. Not available on macOS."]
    pub gpu_from_vulkan: unsafe extern "C" fn(device: *const VekaVulkanDevice) -> *mut VekaGpu,
    #[doc = " Veka on the host's Metal device and command queue (`id<MTLDevice>`, `id<MTLCommandQueue>`), which it"]
    #[doc = " retains. NULL on error (`veka_last_error`). macOS only."]
    pub gpu_from_metal: unsafe extern "C" fn(device: *mut c_void, queue: *mut c_void) -> *mut VekaGpu,
    #[doc = " Veka on the same GPU as the host's `ID3D12Device` (Windows). wgpu cannot take over a D3D12 device:"]
    #[doc = " Veka opens its own on the host's adapter, and textures go between the two by NT shared handles"]
    #[doc = " (`CreateSharedHandle` on resources made with `D3D12_HEAP_FLAG_SHARED`), without copy. The host"]
    #[doc = " finishes its GPU work on a shared texture before `veka_host_render`; Veka finishes its own before"]
    #[doc = " returning. NULL on error."]
    pub gpu_from_d3d12: unsafe extern "C" fn(device: *mut c_void) -> *mut VekaGpu,
    #[doc = " Calls `body` again although no Veka state changed: data of the host that `body` reads changed (a"]
    #[doc = " texture made after the host, a list of the game). Returns 0, or -1 on error."]
    pub host_refresh: unsafe extern "C" fn(host: *mut VekaHost) -> i32,
    #[doc = " Veka in the host's OpenGL context (OpenGL 3.3 or OpenGL ES 3.0), which is current on this thread now"]
    #[doc = " and at each Veka call, and outlives the `VekaGpu`. Windows and Linux, in the library of the `veka/opengl`"]
    #[doc = " plugin only (`plugins/opengl`); on macOS use Metal, or the pixel"]
    #[doc = " fallback (`veka_host_render_rgba`). Veka changes the OpenGL state: the host restores its own after"]
    #[doc = " each call (SFML: `resetGLStates()`). Textures are OpenGL texture names (`GL_TEXTURE_2D`); rows go from"]
    #[doc = " the top of the picture. NULL on error."]
    pub gpu_from_opengl:
        unsafe extern "C" fn(get_proc_address: VekaGlGetProc, user: *mut c_void) -> *mut VekaGpu,
    #[doc = " Advances the animations to `now` (the host's time, in seconds) and draws into the host's texture."]
    #[doc = " Returns 1 if Veka drew, 0 if not (`keep` false and nothing changed), -1 on error."]
    pub host_render:
        unsafe extern "C" fn(host: *mut VekaHost, now: f64, target: *const VekaHostTarget) -> i32,
    #[doc = " Makes a texture of the host (Vulkan: a `VkImage` in `SHADER_READ_ONLY_OPTIMAL` layout, made with"]
    #[doc = " `SAMPLED`; D3D12: the NT shared handle of a texture; Metal: an `id<MTLTexture>` with `ShaderRead`;"]
    #[doc = " OpenGL: a texture name, `GL_TEXTURE_2D`) known to `host`, without copy. The host keeps"]
    #[doc = " it alive until `veka_texture_free`. NULL on error."]
    pub texture_from_native: unsafe extern "C" fn(
        host: *mut VekaHost,
        handle: u64,
        width: u32,
        height: u32,
        format: VekaTextureFormat,
    ) -> *mut VekaTexture,
    #[doc = " An image view that shows the host's texture. Same modifiers as other images (`\"resizable\"`,"]
    #[doc = " `\"aspectRatio\"`…)."]
    pub image_texture: unsafe extern "C" fn(texture: *const VekaTexture) -> *mut VekaElement,
    #[doc = " A part of the host's texture, in texture coordinates from 0 to 1 (a sprite of an atlas). `u0 > u1`"]
    #[doc = " or `v0 > v1` flips it (OpenGL renders are upside down)."]
    pub image_texture_region: unsafe extern "C" fn(
        texture: *const VekaTexture,
        u0: f32,
        v0: f32,
        u1: f32,
        v1: f32,
    ) -> *mut VekaElement,
    #[doc = " Sets how `element` (an image: `veka_image_texture`, `veka_image_texture_region` or any other) samples"]
    #[doc = " its pixels, like `sf::Texture::setSmooth`: `VEKA_FILTER_NEAREST` for sharp pixels, `VEKA_FILTER_AUTO`"]
    #[doc = " for smooth when reduced and sharp at 100 % or more. Takes `element` and gives it back (`\"interpolation\"`"]
    #[doc = " with `veka_modifier` does the same)."]
    pub image_texture_filter:
        unsafe extern "C" fn(element: *mut VekaElement, filter: VekaFilter) -> *mut VekaElement,
    #[doc = " The host changed what the texture holds (a game viewport, each frame): Veka draws again."]
    pub texture_changed: unsafe extern "C" fn(texture: *const VekaTexture),
    #[doc = " Forgets the host's texture (the views showing it draw nothing). Only Veka's handle is freed: the"]
    #[doc = " texture stays the host's. Call it before `veka_host_free`."]
    pub texture_free: unsafe extern "C" fn(texture: *mut VekaTexture),
    #[doc = " Creates a text state (the first time) or finds the same one again (the next times)."]
    pub state_new_string:
        unsafe extern "C" fn(cx: *mut VekaContext, initial: *const c_char) -> *mut VekaState,
    #[doc = " The text of the state, in UTF-8. Valid until the next call of `veka_state_get_string`."]
    pub state_get_string: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> *const c_char,
    #[doc = " Changes the text: the view will be rebuilt before the next frame."]
    pub state_set_string: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, value: *const c_char),
    #[doc = " A single-line text field, bound to a text state. `placeholder` may be NULL."]
    pub text_field:
        unsafe extern "C" fn(placeholder: *const c_char, text: *mut VekaState) -> *mut VekaElement,
    #[doc = " A password field: dots instead of the characters, without copying."]
    pub secure_field:
        unsafe extern "C" fn(placeholder: *const c_char, text: *mut VekaState) -> *mut VekaElement,
    #[doc = " A text over several lines, bound to a text state: Return goes to the next line, lines wrap at the width,"]
    #[doc = " and the view scrolls to follow the cursor. It takes the room proposed: `veka_frame` sets its size."]
    pub text_editor: unsafe extern "C" fn(text: *mut VekaState) -> *mut VekaElement,
    #[doc = " Action when Return is pressed in a field of the subtree."]
    pub on_submit: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Fields of the subtree without a frame (`true`), or with the rounded frame (`false`, by default)."]
    pub text_field_plain: unsafe extern "C" fn(element: *mut VekaElement, plain: bool) -> *mut VekaElement,
    #[doc = " The code of the `TextEditor`s of the subtree is highlighted in the given language."]
    pub code_highlighting:
        unsafe extern "C" fn(element: *mut VekaElement, syntax: VekaCodeSyntax) -> *mut VekaElement,
    #[doc = " The fields of the subtree are read-only (`true`): the text can be selected and copied, not changed."]
    pub read_only: unsafe extern "C" fn(element: *mut VekaElement, read_only: bool) -> *mut VekaElement,
    #[doc = " The view takes the keyboard focus (click, Tab)."]
    pub focusable: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Binds the focus to an integer state: the state is `value` when this subtree has the focus, and 0 when"]
    #[doc = " nothing has it any more. Changing the state from the code gives the focus (as `@FocusState`)."]
    pub focused: unsafe extern "C" fn(
        element: *mut VekaElement,
        focus: *mut VekaState,
        value: i64,
    ) -> *mut VekaElement,
    #[doc = " Action when a key is pressed (`\"return\"`, `\"escape\"`, `\"r\"`…), when this subtree has the focus or nothing"]
    #[doc = " has it. The key is taken: it does not go further up."]
    pub on_key_press: unsafe extern "C" fn(
        element: *mut VekaElement,
        key: *const c_char,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Triggers the button of the subtree from anywhere in the window: `\"escape\"` and 0 to cancel, `\"s\"` and"]
    #[doc = " `VEKA_MODIFIER_COMMAND` for ⌘S / Ctrl+S…"]
    pub keyboard_shortcut: unsafe extern "C" fn(
        element: *mut VekaElement,
        key: *const c_char,
        modifiers: u32,
    ) -> *mut VekaElement,
    #[doc = " `count` rows built on demand by `row(cx, i, user)`, to put in `veka_lazy_vstack` or `veka_lazy_hstack`:"]
    #[doc = " only the rows near the visible area are built, when they are about to show. `user` must stay valid as long"]
    #[doc = " as the view exists."]
    pub for_each: unsafe extern "C" fn(count: usize, row: VekaRowFn, user: *mut c_void) -> *mut VekaElement,
    #[doc = " Lazy vertical stack: in a `veka_scroll_view`, only the rows near the visible area are built. The `count`"]
    #[doc = " elements (views or `veka_for_each`) are consumed."]
    pub lazy_vstack:
        unsafe extern "C" fn(spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " Lazy horizontal stack. The `count` elements are consumed."]
    pub lazy_hstack:
        unsafe extern "C" fn(spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " Vertical stack whose children are aligned to the left, the center or the right. The `count` elements are"]
    #[doc = " consumed."]
    pub vstack_aligned: unsafe extern "C" fn(
        spacing: f32,
        alignment: VekaAlignment,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " Horizontal stack whose children are aligned to the top, the center or the bottom. The `count` elements are"]
    #[doc = " consumed."]
    pub hstack_aligned: unsafe extern "C" fn(
        spacing: f32,
        alignment: VekaAlignment,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A list that scrolls and only builds the visible rows, with thin lines between the rows. `selection` is an"]
    #[doc = " integer state (or NULL: no selection) equal to the identity of the chosen row (its `veka_id`, otherwise"]
    #[doc = " its place), or -1 when nothing is chosen. The `count` elements (`veka_for_each`, `veka_section` or views)"]
    #[doc = " are consumed."]
    pub list: unsafe extern "C" fn(
        selection: *mut VekaState,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A section of `veka_list`: a title above the rows and a text below (NULL: none). The `count` elements are"]
    #[doc = " consumed."]
    pub section: unsafe extern "C" fn(
        header: *const c_char,
        footer: *const c_char,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " The style of the lists of the subtree."]
    pub list_style: unsafe extern "C" fn(element: *mut VekaElement, style: VekaListStyle) -> *mut VekaElement,
    #[doc = " Delete (or ⌫) in a list of the subtree calls `callback` with the identities of the chosen rows, in order."]
    #[doc = " Rows identified by a text (in `.vk`) are not passed."]
    pub on_delete: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaDeleteFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A lazy vertical grid: the `count` elements (views or `veka_for_each`, consumed) fill rows of the"]
    #[doc = " `column_count` columns; in a `veka_scroll_view`, only the rows near the visible part are built."]
    #[doc = " `spacing` is between rows, `column_spacing` between columns."]
    pub lazy_vgrid: unsafe extern "C" fn(
        columns: *const VekaGridItem,
        column_count: usize,
        spacing: f32,
        column_spacing: f32,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " The message of the last error on this thread, or NULL. Valid until the next error."]
    pub last_error: unsafe extern "C" fn() -> *const c_char,
    #[doc = " Clears the last error."]
    pub clear_error: unsafe extern "C" fn(),
    #[doc = " Veka's version (\"0.1.0\")."]
    pub version: unsafe extern "C" fn() -> *const c_char,
    #[doc = " Abstract Waves with Veka's settings: amplitude 2, waves of 81 points, refraction 26.7, dispersion 8,"]
    #[doc = " the Veka palette, always colored, interactive, corners of 16 (the Flow 6.0 prototype had amplitude 0.65,"]
    #[doc = " refraction 26, dispersion 1.9 and the `VekaWavesTuning` values in parentheses)."]
    pub abstract_waves_default: unsafe extern "C" fn() -> VekaAbstractWaves,
    #[doc = " Places Abstract Waves behind `element` (consumed). `waves` (NULL: the defaults) sets the matter;"]
    #[doc = " `spectrum` (consumed, NULL: from the palette or the accent) gives its colors: a gradient (its start,"]
    #[doc = " middle and end) or one color (with two neighbours drawn from it)."]
    pub abstract_waves: unsafe extern "C" fn(
        element: *mut VekaElement,
        waves: *const VekaAbstractWaves,
        spectrum: *mut VekaPaint,
    ) -> *mut VekaElement,
    #[doc = " One surface of Abstract Waves for every `veka_abstract_waves` (and `veka_backdrop_effect`) of `element`"]
    #[doc = " (consumed): their shapes fuse like drops closer than `smoothness` points, with one continuous matter."]
    #[doc = " A material inside a member (a slider over a panel) stays a surface of its own, drawn over the group."]
    pub abstract_waves_group: unsafe extern "C" fn(
        element: *mut VekaElement,
        smoothness: f32,
        waves: *const VekaAbstractWaves,
        spectrum: *mut VekaPaint,
    ) -> *mut VekaElement,
    #[doc = " A button that opens a menu. The `count` elements are consumed: `veka_button`s are the rows (with their"]
    #[doc = " `veka_keyboard_shortcut` shown on the right), `veka_divider`s thin lines, a `veka_menu` a submenu, a"]
    #[doc = " `veka_toggle` a checked row, a `veka_picker` a submenu of choices, a `veka_section` a titled group, the"]
    #[doc = " rest text that cannot be chosen."]
    pub menu: unsafe extern "C" fn(
        title: *const c_char,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " Gives `element` (consumed) a menu that opens with a right click. The `count` elements are consumed."]
    pub context_menu: unsafe extern "C" fn(
        element: *mut VekaElement,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " Adds a toolbar above `element` (consumed). The `count` elements are placed from left to right; a"]
    #[doc = " `veka_spacer` pushes the next ones to the right. Consumed too. Those that do not fit go into a \"…\" menu at"]
    #[doc = " the end of the bar (see `veka_overflow_stack`)."]
    pub toolbar: unsafe extern "C" fn(
        element: *mut VekaElement,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " Tabs: `titles[i]` is the title of the tab whose view is `contents[i]` (consumed). `selection` is an"]
    #[doc = " integer state: the number of the chosen tab."]
    pub tab_view: unsafe extern "C" fn(
        selection: *mut VekaState,
        titles: *const *const c_char,
        contents: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A modal sheet in the center of the window as long as `is_presented` (a boolean state) is true. `element`"]
    #[doc = " and `content` are consumed. Escape closes it (the state becomes false)."]
    pub sheet: unsafe extern "C" fn(
        element: *mut VekaElement,
        is_presented: *mut VekaState,
        content: *mut VekaElement,
    ) -> *mut VekaElement,
    #[doc = " A bubble under `element` as long as `is_presented` is true; a click outside or Escape closes it. `element`"]
    #[doc = " and `content` are consumed."]
    pub popover: unsafe extern "C" fn(
        element: *mut VekaElement,
        is_presented: *mut VekaState,
        content: *mut VekaElement,
    ) -> *mut VekaElement,
    #[doc = " Calls `callback` when the cursor of a `TextEditor` of `element` (consumed) moves. `user` must stay valid"]
    #[doc = " as long as the view exists."]
    pub on_cursor_change: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaCursorFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A color picker: a label and a swatch that opens ready-made colors and the R, G, B sliders. `selection` is"]
    #[doc = " a color state (`veka_state_new_color`); `with_opacity` adds the opacity slider."]
    pub color_picker: unsafe extern "C" fn(
        title: *const c_char,
        selection: *mut VekaState,
        with_opacity: bool,
    ) -> *mut VekaElement,
    #[doc = " An image from 8-bit RGBA pixels (`width × height × 4` bytes, alpha not premultiplied): copied, the C side"]
    #[doc = " keeps its own. Without `veka_modifier(…, \"resizable\")` it keeps its size (one pixel, one point)."]
    pub image_rgba: unsafe extern "C" fn(width: u32, height: u32, pixels: *const u8) -> *mut VekaElement,
    #[doc = " An image from the bytes of a PNG or JPEG file (copied). NULL (and `veka_last_error`) if the format is not"]
    #[doc = " recognized or if the file is damaged."]
    pub image_decode: unsafe extern "C" fn(data: *const u8, len: usize) -> *mut VekaElement,
    #[doc = " `veka_context_menu` that opens only on `target`. A right click on a list row chooses it first."]
    pub context_menu_on: unsafe extern "C" fn(
        element: *mut VekaElement,
        target: VekaContextTarget,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " Every key pressed while this subtree has the focus (or nothing has it) goes to `callback`."]
    pub on_any_key: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaKeyFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " How a shortcut shows in a menu (`\"⇧⌘S\"` on the Mac, `\"Ctrl+Shift+S\"` elsewhere when `mac` is false),"]
    #[doc = " from a key name (`\"s\"`, `\"f5\"`, `\"return\"`) and modifiers. Valid until the next call; NULL for an"]
    #[doc = " unknown key."]
    pub key_label: unsafe extern "C" fn(key: *const c_char, modifiers: u32, mac: bool) -> *const c_char,
    #[doc = " A field that records a shortcut into `shortcut`, a text state (`\"ctrl+shift+s\"`, `\"\"`: none): a click,"]
    #[doc = " then the keys (with Ctrl, ⌘ or Alt, or F1 to F24); Escape gives up, Backspace clears."]
    pub shortcut_recorder: unsafe extern "C" fn(shortcut: *mut VekaState) -> *mut VekaElement,
    #[doc = " Calls `f(cx, x, y, user)` on a right click in `element`, before the context menu around it opens: a"]
    #[doc = " viewport selects the object under the pointer, and the menu shows for it. Put it inside"]
    #[doc = " `veka_context_menu`: `veka_context_menu(veka_on_right_click(viewport, f, user), items, n)`."]
    pub on_right_click: unsafe extern "C" fn(
        element: *mut VekaElement,
        f: VekaRightClickFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The context menus of `element` open on the release of the right button, and only if the pointer did"]
    #[doc = " not move (`on`): a drag with the right button (an orbit in a viewport) opens none, even when a gesture"]
    #[doc = " takes the button (`veka_spatial_tap_gesture_buttons`)."]
    pub context_menu_on_release:
        unsafe extern "C" fn(element: *mut VekaElement, on: bool) -> *mut VekaElement,
    #[doc = " `accepts(x, y, user)` says whether a right click there opens the context menu around `element`: `false`"]
    #[doc = " opens none (nothing to select under the pointer). Put it inside `veka_context_menu`, with"]
    #[doc = " `veka_on_right_click` to select."]
    pub context_menu_accepts: unsafe extern "C" fn(
        element: *mut VekaElement,
        accepts: VekaContextAcceptsFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Opens the context menu of the view at (`x`, `y`) in the window, as a right click there would. Call it"]
    #[doc = " from a callback; it takes effect at the end of the current event."]
    pub context_menu_open: unsafe extern "C" fn(x: f32, y: f32),
    #[doc = " Opens the context menu of the view under the pointer (a menu key, Shift+F10)."]
    pub context_menu_open_at_pointer: unsafe extern "C" fn(),
    #[doc = " Panels side by side, separated by handles that can be dragged. The `count` elements are consumed."]
    #[doc = " `.frame(minWidth:…)` (through `veka_modifier`) sets each panel."]
    pub hsplit_view: unsafe extern "C" fn(items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " Panels one under the other, separated by handles. The `count` elements are consumed."]
    pub vsplit_view: unsafe extern "C" fn(items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " A title that shows or hides `content` (consumed). `is_expanded`: a boolean state that keeps the opening;"]
    #[doc = " NULL: the group keeps it itself, folded at the start."]
    pub disclosure_group: unsafe extern "C" fn(
        title: *const c_char,
        is_expanded: *mut VekaState,
        content: *mut VekaElement,
    ) -> *mut VekaElement,
    #[doc = " A tree whose every node unfolds. `parents` gives, for each of the `count` nodes, the number of its parent,"]
    #[doc = " or -1 for a node of the first level. `row(cx, i, user)` builds the row of the node `i` (only unfolded"]
    #[doc = " nodes are built). `user` must stay valid as long as the view exists."]
    pub outline_group: unsafe extern "C" fn(
        parents: *const i32,
        count: usize,
        row: VekaRowFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `veka_outline_group` with more: `selection`, an integer state holding the chosen node (its number, -1:"]
    #[doc = " none), shows the tree in a list whose rows are chosen with a click or the arrows; `expanded`, `count`"]
    #[doc = " booleans that say which nodes are open, read and written by the view (`NULL`: the view keeps them,"]
    #[doc = " closed at first); `reveal`, an integer state: when the code puts a node's number in it, its parents"]
    #[doc = " open and the list scrolls to it, then it goes back to -1. Each may be NULL. `expanded` and `user`"]
    #[doc = " must stay valid as long as the view exists; a change made to `expanded` by the C code shows at the next"]
    #[doc = " change of a state."]
    pub outline_group_ex: unsafe extern "C" fn(
        parents: *const i32,
        count: usize,
        row: VekaRowFn,
        user: *mut c_void,
        selection: *mut VekaState,
        expanded: *mut bool,
        reveal: *mut VekaState,
    ) -> *mut VekaElement,
    #[doc = " A view that scrolls: `axes` is `VEKA_SCROLL_VERTICAL`, `VEKA_SCROLL_HORIZONTAL` or both. `content` is"]
    #[doc = " consumed."]
    pub scroll_view: unsafe extern "C" fn(axes: u32, content: *mut VekaElement) -> *mut VekaElement,
    #[doc = " The bars of the views that scroll in the subtree."]
    pub scroll_indicators:
        unsafe extern "C" fn(element: *mut VekaElement, visibility: VekaScrollIndicators) -> *mut VekaElement,
    #[doc = " The views that scroll in the subtree no longer move (`true`)."]
    pub scroll_disabled: unsafe extern "C" fn(element: *mut VekaElement, disabled: bool) -> *mut VekaElement,
    #[doc = " The elastic edges of the views that scroll in the subtree."]
    pub scroll_bounce:
        unsafe extern "C" fn(element: *mut VekaElement, bounce: VekaScrollBounce) -> *mut VekaElement,
    #[doc = " Scrolls to the view that has `veka_id(…, id)`, its point `anchor` aligned with the same point of the view"]
    #[doc = " that scrolls. Animated in `veka_with_animation`. To call in an action."]
    pub scroll_to: unsafe extern "C" fn(id: i64, anchor: VekaUnitPoint),
    #[doc = " As `veka_scroll_to`, with a text identifier (`.id(\"top\")` in `.vk`)."]
    pub scroll_to_named: unsafe extern "C" fn(id: *const c_char, anchor: VekaUnitPoint),
    #[doc = " Creates an integer state (the first time) or finds the same one again (the next times)."]
    pub state_new_int: unsafe extern "C" fn(cx: *mut VekaContext, initial: i64) -> *mut VekaState,
    pub state_get_int: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> i64,
    #[doc = " Changes the value: the view will be rebuilt before the next frame."]
    pub state_set_int: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, value: i64),
    pub state_new_number: unsafe extern "C" fn(cx: *mut VekaContext, initial: f64) -> *mut VekaState,
    pub state_get_number: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> f64,
    pub state_set_number: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, value: f64),
    pub state_new_bool: unsafe extern "C" fn(cx: *mut VekaContext, initial: bool) -> *mut VekaState,
    pub state_get_bool: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> bool,
    pub state_set_bool: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, value: bool),
    #[doc = " Creates a color state (the first time) or finds the same one again (the next times)."]
    pub state_new_color: unsafe extern "C" fn(cx: *mut VekaContext, initial: VekaColor) -> *mut VekaState,
    pub state_get_color: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> VekaColor,
    pub state_set_color: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, value: VekaColor),
    #[doc = " A table of `rows` rows in `count` columns, like SwiftUI's `Table`: a fixed header, columns resized by"]
    #[doc = " dragging their edge, a sort by a click on a sortable header, alternating rows. `cell(cx, row, column,"]
    #[doc = " user)` builds a cell (only the visible rows are built); `compare` (NULL: no sort) orders two rows in a"]
    #[doc = " column. `selection`: an integer state holding the chosen row (-1: none), or NULL. A row is known by its"]
    #[doc = " number. `user` must stay valid as long as the view exists."]
    pub table: unsafe extern "C" fn(
        rows: usize,
        columns: *const VekaTableColumn,
        count: usize,
        cell: VekaCellFn,
        compare: VekaCompareFn,
        user: *mut c_void,
        selection: *mut VekaState,
    ) -> *mut VekaElement,
    #[doc = " Every other row of the lists in the subtree is shaded (`on`), or none (a table has it by default)."]
    pub alternating_row_backgrounds:
        unsafe extern "C" fn(element: *mut VekaElement, on: bool) -> *mut VekaElement,
    #[doc = " Lines between the cells of the tables in `element`: `vertical` between the columns, `horizontal` under"]
    #[doc = " each row, independent of the alternating rows (`veka_alternating_row_backgrounds`)."]
    pub table_grid_lines:
        unsafe extern "C" fn(element: *mut VekaElement, vertical: bool, horizontal: bool) -> *mut VekaElement,
    #[doc = " The scroll views of the subtree start at the point (`x`, `y`) of their content, from (0, 0) at the top"]
    #[doc = " left to (1, 1) at the bottom right; at the bottom (`y` = 1), a view at the end stays there when its"]
    #[doc = " content grows, like a console."]
    pub default_scroll_anchor:
        unsafe extern "C" fn(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement,
    #[doc = " `callback` is called when the offset of a scroll view or a list (`element`), the size of its content or"]
    #[doc = " its own size change. `user` must stay valid as long as the view exists."]
    pub on_scroll_geometry: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaScrollGeometryFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Couleur opaque."]
    pub rgb: unsafe extern "C" fn(r: f32, g: f32, b: f32) -> VekaColor,
    #[doc = " Color with an opacity."]
    pub rgba: unsafe extern "C" fn(r: f32, g: f32, b: f32, a: f32) -> VekaColor,
    #[doc = " Color from an integer `0xRRGGBB`."]
    pub hex: unsafe extern "C" fn(rgb: u32) -> VekaColor,
    pub bool_: unsafe extern "C" fn(value: bool) -> VekaValue,
    pub int_: unsafe extern "C" fn(value: i64) -> VekaValue,
    pub number: unsafe extern "C" fn(value: f64) -> VekaValue,
    #[doc = " UTF-8 string, copied when the element is built."]
    pub string: unsafe extern "C" fn(value: *const c_char) -> VekaValue,
    pub color: unsafe extern "C" fn(value: VekaColor) -> VekaValue,
    #[doc = " Enum value by its name: `veka_enum(\"title\")`."]
    pub enum_: unsafe extern "C" fn(name: *const c_char) -> VekaValue,
    pub action: unsafe extern "C" fn(callback: VekaActionFn, user: *mut c_void) -> VekaValue,
    #[doc = " A paint as a parameter value (`fill`, `foregroundStyle`…). It is copied when the element is built: the C"]
    #[doc = " side keeps it and frees it."]
    pub paint_value: unsafe extern "C" fn(paint: *const VekaPaint) -> VekaValue,
    #[doc = " A theme as a parameter value (`theme` modifier). The C side keeps it."]
    pub theme_value: unsafe extern "C" fn(theme: *const VekaTheme) -> VekaValue,
    #[doc = " An animation spec as a parameter value."]
    pub animation_value: unsafe extern "C" fn(animation: VekaAnimation) -> VekaValue,
    #[doc = " A transition as a parameter value (copied when used: the C side keeps it)."]
    pub transition_value: unsafe extern "C" fn(transition: *const VekaTransition) -> VekaValue,
    #[doc = " Loads a `.vk` file from its text. NULL if the text has errors (`veka_last_error` gives them, one per line,"]
    #[doc = " with their position)."]
    pub vk_load: unsafe extern "C" fn(source: *const c_char) -> *mut VekaVk,
    #[doc = " Loads a `.vk` file from the disk; its `import`s are relative to its folder."]
    pub vk_load_file: unsafe extern "C" fn(path: *const c_char) -> *mut VekaVk,
    #[doc = " Replaces the text of the file; the states of the views shown keep their values. Returns 0, or -1 if the"]
    #[doc = " new text has errors (the old one then stays in place)."]
    pub vk_reload: unsafe extern "C" fn(vk: *mut VekaVk, source: *const c_char) -> i32,
    #[doc = " The view `name` of the file, as an element (to give to a stack or to return from `body`)."]
    pub vk_view: unsafe extern "C" fn(vk: *mut VekaVk, name: *const c_char) -> *mut VekaElement,
    #[doc = " Gives its data to the file (`model` in the `.vk`); consumes `model`. The views shown are evaluated again."]
    pub vk_set_model: unsafe extern "C" fn(vk: *mut VekaVk, model: *mut VekaData) -> i32,
    #[doc = " Installs the event callback of the file (replaces the previous one)."]
    pub vk_on_event: unsafe extern "C" fn(vk: *mut VekaVk, f: VekaVkEventFn, user: *mut c_void) -> i32,
    #[doc = " Frees a `.vk` file (the views built already stay valid)."]
    pub vk_free: unsafe extern "C" fn(vk: *mut VekaVk),
    #[doc = " Adds a window that shows the view `view` of the file `path`, hot reloaded in debug. Returns the loaded"]
    #[doc = " file (for `veka_vk_set_model` and `veka_vk_on_event`), to free with `veka_vk_free`; NULL on error."]
    pub app_add_window_vk: unsafe extern "C" fn(
        app: *mut VekaApp,
        desc: *const VekaWindowDesc,
        path: *const c_char,
        view: *const c_char,
    ) -> *mut VekaVk,
    pub data_int: unsafe extern "C" fn(v: i64) -> *mut VekaData,
    pub data_float: unsafe extern "C" fn(v: f64) -> *mut VekaData,
    pub data_bool: unsafe extern "C" fn(v: bool) -> *mut VekaData,
    #[doc = " A text (copied). NULL if `s` is not a UTF-8 string."]
    pub data_string: unsafe extern "C" fn(s: *const c_char) -> *mut VekaData,
    #[doc = " An empty array (`veka_data_push` fills it)."]
    pub data_array: unsafe extern "C" fn() -> *mut VekaData,
    #[doc = " An empty record (`veka_data_set` fills it)."]
    pub data_record: unsafe extern "C" fn() -> *mut VekaData,
    #[doc = " Adds `item` at the end of the array `array`; consumes `item`. Returns 0, or -1."]
    pub data_push: unsafe extern "C" fn(array: *mut VekaData, item: *mut VekaData) -> i32,
    #[doc = " Gives the value `value` to the field `key` of the record `record`; consumes `value`."]
    pub data_set:
        unsafe extern "C" fn(record: *mut VekaData, key: *const c_char, value: *mut VekaData) -> i32,
    #[doc = " Frees data that C gave to nobody."]
    pub data_free: unsafe extern "C" fn(d: *mut VekaData),
    #[doc = " The kind of `d` (`VEKA_DATA_KIND_NONE` for NULL)."]
    pub data_kind: unsafe extern "C" fn(d: *const VekaData) -> VekaDataKind,
    #[doc = " A number (integer or not); 0 otherwise."]
    pub data_as_float: unsafe extern "C" fn(d: *const VekaData) -> f64,
    #[doc = " An integer (a number is rounded towards zero); 0 otherwise."]
    pub data_as_int: unsafe extern "C" fn(d: *const VekaData) -> i64,
    pub data_as_bool: unsafe extern "C" fn(d: *const VekaData) -> bool,
    #[doc = " The data as text, copied into `buffer` (`size` bytes, final zero included). Returns the full length in"]
    #[doc = " bytes (without the zero), even if it does not fit."]
    pub data_text: unsafe extern "C" fn(d: *const VekaData, buffer: *mut c_char, size: usize) -> usize,
    #[doc = " The number of elements of an array (or of fields of a record); 0 otherwise."]
    pub data_len: unsafe extern "C" fn(d: *const VekaData) -> usize,
    #[doc = " The element `i` of an array, borrowed (valid as long as `d` is); NULL out of the array."]
    pub data_at: unsafe extern "C" fn(d: *const VekaData, i: usize) -> *const VekaData,
    #[doc = " The field `key` of a record, borrowed (valid as long as `d` is); NULL if it is missing."]
    pub data_get: unsafe extern "C" fn(d: *const VekaData, key: *const c_char) -> *const VekaData,
    #[doc = " Like `veka_action`, but the action owns `user`: `free(user)` is called when Veka no longer needs the"]
    #[doc = " action (the view that holds it is gone), never before. For views built again and again (a plugin's"]
    #[doc = " views): each build gives its own `user`. The value is consumed by the element it is given to: give it"]
    #[doc = " once. With a NULL `callback`, `free(user)` is called at once and the value is invalid."]
    pub action_owned:
        unsafe extern "C" fn(callback: VekaActionFn, user: *mut c_void, free: VekaFreeFn) -> VekaValue,
    #[doc = " Loads the plugin whose package is the folder `dir` (its `plugin.vk` and its library), with the checks of"]
    #[doc = " Veka's own apps: its interface (`abi`), the version of Veka it needs, and the safe mode (a plugin that"]
    #[doc = " crashed Veka while loading is skipped once; `VEKA_SAFE_MODE=1` loads none). Its `.vk` functions and views"]
    #[doc = " work in the `.vk` files loaded **after** it. A plugin already loaded is not loaded again."]
    #[doc = ""]
    #[doc = " Call it on the UI thread, before `veka_app_run` or `veka_host_new`. Returns 0, or -1 with the reason in"]
    #[doc = " `veka_last_error`."]
    pub plugin_load: unsafe extern "C" fn(dir: *const c_char) -> i32,
    #[doc = " Loads every plugin of the folder `dir` (each package in its own folder, `dir/veka/dock/plugin.vk` or"]
    #[doc = " `dir/dock/plugin.vk`), like `veka_plugin_load`; when two have the same id, the newest version. Returns 0"]
    #[doc = " when all loaded, -1 otherwise: `veka_last_error` gives one reason per line, and the others are loaded."]
    pub plugins_load: unsafe extern "C" fn(dir: *const c_char) -> i32,
    #[doc = " A view of a loaded plugin from C: `name` is `\"prefix.Name\"` (`\"dock.Space\"`), `params` its labelled"]
    #[doc = " arguments (`veka_string`, `veka_number`, a state with `veka_state_value`…), `children` the views of its"]
    #[doc = " block (consumed). NULL with the reason in `veka_last_error` when the view is unknown; an error of the"]
    #[doc = " plugin while building is shown in red in place of the view."]
    pub plugin_view: unsafe extern "C" fn(
        name: *const c_char,
        params_ptr: *const VekaParam,
        params_count: usize,
        children: *const *mut VekaElement,
        children_count: usize,
    ) -> *mut VekaElement,
    #[doc = " A state as a parameter (`veka_state_new_…` of the same `kind`), read and changed by the view: like"]
    #[doc = " `$name` in `.vk`, for a view of a plugin (`veka_plugin_view`) or a parameter that takes a state."]
    pub state_value: unsafe extern "C" fn(state: *mut VekaState, kind: VekaStateKind) -> VekaValue,
    #[doc = " Says how the host opens, moves and closes the floating windows the views declare"]
    #[doc = " (`veka_floating_window`). Without it, they are not shown. `user` is given back to `callback`."]
    pub host_set_window_callback:
        unsafe extern "C" fn(host: *mut VekaHost, callback: VekaWindowFn, user: *mut c_void) -> i32,
    #[doc = " A floating window: a real window next to the host's, that shows `content` (consumed) while `element`"]
    #[doc = " (consumed, returned) is shown. `id` names it; `x`, `y`, `width`, `height` are its frame in points from"]
    #[doc = " the top left corner of the Veka area. `on_move` (may be NULL) gets the frame the person gave it (keep it"]
    #[doc = " in a state); `on_close` (may be NULL) is called when the person asks to close it. `user` must stay valid"]
    #[doc = " as long as the view exists. In an app (`veka_app_run`), Veka opens it as a window of the system, owned by"]
    #[doc = " the app's window; in host mode, the host opens it (`veka_host_set_window_callback`)."]
    pub floating_window: unsafe extern "C" fn(
        element: *mut VekaElement,
        id: *const c_char,
        title: *const c_char,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        content: *mut VekaElement,
        on_move: VekaWindowMovedFn,
        on_close: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The size of the floating window `id` in points and its display scale (at first, its frame and the"]
    #[doc = " scale of the main window). Returns 0, -1 on error."]
    pub host_window_resize: unsafe extern "C" fn(
        host: *mut VekaHost,
        id: *const c_char,
        width: f32,
        height: f32,
        scale: f32,
    ) -> i32,
    #[doc = " The person moved or resized the floating window `id` (its new frame, like in `Open`): the view is told"]
    #[doc = " (`on_move`). Returns 0, -1 on error."]
    pub host_window_moved: unsafe extern "C" fn(
        host: *mut VekaHost,
        id: *const c_char,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32,
    #[doc = " The person asked to close the floating window `id`: the view decides (`on_close`); a `Close` follows"]
    #[doc = " when it removes the window. Returns 0, -1 on error."]
    pub host_window_close: unsafe extern "C" fn(host: *mut VekaHost, id: *const c_char) -> i32,
    #[doc = " Gives Veka an event of the floating window `id` (positions in points of that window). Returns what"]
    #[doc = " Veka took (`VEKA_TAKEN_*`)."]
    pub host_window_event:
        unsafe extern "C" fn(host: *mut VekaHost, id: *const c_char, event: *const VekaHostEvent) -> u32,
    #[doc = " The cursor the views of the floating window `id` ask for."]
    pub host_window_cursor: unsafe extern "C" fn(host: *mut VekaHost, id: *const c_char) -> VekaCursor,
    #[doc = " 1 if the floating window `id` must be drawn, 0 at rest, -1 on error (an unknown window is at rest)."]
    pub host_window_needs_frame: unsafe extern "C" fn(host: *mut VekaHost, id: *const c_char) -> i32,
    #[doc = " The size of the picture of the floating window `id` in pixels. Returns 0, -1 for an unknown window."]
    pub host_window_pixel_size: unsafe extern "C" fn(
        host: *mut VekaHost,
        id: *const c_char,
        width: *mut u32,
        height: *mut u32,
    ) -> i32,
    #[doc = " Like `veka_host_render_rgba`, for the floating window `id`."]
    pub host_window_render_rgba: unsafe extern "C" fn(
        host: *mut VekaHost,
        id: *const c_char,
        now: f64,
        pixels: *mut u8,
        capacity: usize,
        width: *mut u32,
        height: *mut u32,
    ) -> i32,
    #[doc = " Like `veka_host_render`, for the floating window `id`, into its own texture of the host."]
    pub host_window_render: unsafe extern "C" fn(
        host: *mut VekaHost,
        id: *const c_char,
        now: f64,
        target: *const VekaHostTarget,
    ) -> i32,
    #[doc = " A split view whose shares are kept by the app (to save a layout): side by side, or one under the other"]
    #[doc = " when `vertical`. `fractions` (NULL: their ideal sizes) gives the share of each of the `count` panels"]
    #[doc = " (consumed), applied each time it changes; `changed` (may be NULL) gets the new shares when the person"]
    #[doc = " releases a handle."]
    pub split_view_fractions: unsafe extern "C" fn(
        vertical: bool,
        items: *const *mut VekaElement,
        count: usize,
        fractions: *const f32,
        changed: VekaFractionsFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " `callback` gets the size of every column of the tables in `element` when the person has resized one (at"]
    #[doc = " the release), so that the host keeps them (in its settings) and gives them back to `veka_table` at the"]
    #[doc = " next start. `user` must stay valid as long as the view exists."]
    pub table_on_column_resize: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaTableColumnsFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Calls the function `name` of a loaded plugin (`\"prefix.name\"`, `\"dock.activate\"`) with `count` arguments"]
    #[doc = " (`veka_string`, `veka_number`, `veka_int`, `veka_bool`…) and gives its result as text: a text as it is,"]
    #[doc = " a list one item per line, a number or a boolean written out. The text stays valid until the next call"]
    #[doc = " (copy it to keep it). NULL with the reason in `veka_last_error` when the function is unknown or fails."]
    pub plugin_call_text:
        unsafe extern "C" fn(name: *const c_char, args: *const VekaValue, count: usize) -> *const c_char,
    #[doc = " As `veka_drag_gesture`, with the mouse buttons of `buttons` (`VEKA_BUTTON_*` bits):"]
    #[doc = " `VEKA_BUTTON_SECONDARY | VEKA_BUTTON_MIDDLE` for a camera panned with the right or the middle button. The"]
    #[doc = " value tells the button that started the drag (`button`). A right click that does not move still opens"]
    #[doc = " the context menu of `veka_context_menu_on_release`; a right drag does not."]
    pub drag_gesture_buttons: unsafe extern "C" fn(
        element: *mut VekaElement,
        minimum_distance: f32,
        buttons: u32,
        changed: VekaDragFn,
        ended: VekaDragFn,
        priority: VekaGesturePriority,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The toggle `element` (from `veka_toggle`) is neither on nor off (`mixed`): the knob in the middle with a"]
    #[doc = " dash. A click still sets the opposite of the bound value; clear the mixed state when there is one value again."]
    pub toggle_mixed: unsafe extern "C" fn(element: *mut VekaElement, mixed: bool) -> *mut VekaElement,
    #[doc = " The cursor while the pointer is over `element`: `callback` gets the pointer in the element's own"]
    #[doc = " coordinates (as in a canvas) and returns a `VekaCursor` value, or `VEKA_CURSOR_DEFAULT` for the cursor"]
    #[doc = " the views around ask for (a gizmo: a hand over the rotation ring, left-right arrows over the X"]
    #[doc = " handle…). It is called each time the pointer moves; `user` must live as long as the element."]
    pub cursor_at: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaCursorAtFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A row that moves the items that do not fit into a « … » menu at its end. A `veka_button` becomes a line"]
    #[doc = " of the menu, a `veka_toggle` a checked line, a `veka_picker` or a `veka_menu` a submenu, a `veka_divider`"]
    #[doc = " a separator; the other views stay in the row. The `count` items are consumed."]
    pub overflow_stack:
        unsafe extern "C" fn(spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " How long `element` (consumed) stays in the row of a `veka_overflow_stack` or a `veka_toolbar`: the lowest"]
    #[doc = " priority goes into the « … » menu first (0 by default). `VEKA_OVERFLOW_NEVER` keeps it in the row."]
    pub overflow_priority: unsafe extern "C" fn(element: *mut VekaElement, priority: f32) -> *mut VekaElement,
    #[doc = " The first of the `count` variants (consumed) that fits the room at its ideal size on `axes`"]
    #[doc = " (`VEKA_SCROLL_HORIZONTAL`, `VEKA_SCROLL_VERTICAL` or both), otherwise the last one. The largest first."]
    pub view_that_fits:
        unsafe extern "C" fn(axes: u32, variants: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " A symbol by its name (UTF-8, copied), as `Image(systemName:)`: `\"star.fill\"`, `\"wifi\"`,"]
    #[doc = " `\"brand.github\"`. An unknown name draws nothing."]
    pub image_system: unsafe extern "C" fn(name: *const c_char) -> *mut VekaElement,
    #[doc = " A symbol and a title side by side (UTF-8, copied), as `Label(_:systemImage:)`."]
    pub label: unsafe extern "C" fn(title: *const c_char, system_image: *const c_char) -> *mut VekaElement,
    #[doc = " How much of a symbol's variable layers show, from 0 to 1 (`element` from `veka_image_system`,"]
    #[doc = " consumed). Another element is given back as it is."]
    pub variable_value: unsafe extern "C" fn(element: *mut VekaElement, value: f32) -> *mut VekaElement,
    #[doc = " How the layers of the symbols of `element` (consumed) are colored. For `Palette`, give the colors"]
    #[doc = " with `veka_foreground_style`."]
    pub symbol_rendering_mode:
        unsafe extern "C" fn(element: *mut VekaElement, mode: VekaSymbolRenderingMode) -> *mut VekaElement,
    #[doc = " Variants added to the symbols of `element` (consumed), by name: `\"fill\"`, `\"circle.fill\"`,"]
    #[doc = " `\"slash\"`, `\"none\"`."]
    pub symbol_variant:
        unsafe extern "C" fn(element: *mut VekaElement, variant: *const c_char) -> *mut VekaElement,
    #[doc = " The three styles of palette symbols: primary (also the foreground of the rest), secondary and"]
    #[doc = " tertiary. `element` is consumed."]
    pub foreground_style: unsafe extern "C" fn(
        element: *mut VekaElement,
        primary: VekaColor,
        secondary: VekaColor,
        tertiary: VekaColor,
    ) -> *mut VekaElement,
    #[doc = " The buttons of the window together, in the style of the system: the traffic lights of macOS (close,"]
    #[doc = " minimize, zoom: full screen, maximize with ⌥) or the buttons of Windows. For a custom title bar."]
    pub window_controls: unsafe extern "C" fn() -> *mut VekaElement,
    #[doc = " An effect on the symbols of `element` (consumed), by its name as in SwiftUI (`\"bounce\"`,"]
    #[doc = " `\"variableColor.iterative.reversing\"`, `\"wiggle.clockwise\"`, `\"rotate.byLayer\"`, `\"drawOn\"`…), while"]
    #[doc = " `is_active` is true (a state effect such as `\"disappear\"` stays applied)."]
    pub symbol_effect: unsafe extern "C" fn(
        element: *mut VekaElement,
        effect: *const c_char,
        is_active: bool,
    ) -> *mut VekaElement,
    #[doc = " An effect that plays once each time `value` changes (a counter, a hash of what changed)."]
    pub symbol_effect_value: unsafe extern "C" fn(
        element: *mut VekaElement,
        effect: *const c_char,
        value: u64,
    ) -> *mut VekaElement,
    #[doc = " An effect while `is_active`, with its options: `speed` (1), `repeat_count` (0: the effect's own, -1:"]
    #[doc = " again and again, n: n times) and `delay`, seconds between two plays."]
    pub symbol_effect_with: unsafe extern "C" fn(
        element: *mut VekaElement,
        effect: *const c_char,
        is_active: bool,
        speed: f32,
        repeat_count: i32,
        delay: f32,
    ) -> *mut VekaElement,
    #[doc = " How a symbol of `element` (consumed) whose name changes replaces the old one: `\"replace\"`,"]
    #[doc = " `\"replace.upUp\"`, `\"replace.offUp\"`, `\"replace.magic\"`, or `\"identity\"` (at once)."]
    pub content_transition_symbol:
        unsafe extern "C" fn(element: *mut VekaElement, transition: *const c_char) -> *mut VekaElement,
    #[doc = " Says how the host runs the window commands of the views on its main window (minimize, maximize,"]
    #[doc = " close…), for a host that lets Veka draw its title bar. Without it, those buttons do nothing. The"]
    #[doc = " callback is called after `veka_host_event` and after drawing; `user` is given back to it."]
    pub host_set_window_command_callback:
        unsafe extern "C" fn(host: *mut VekaHost, callback: VekaWindowCommandFn, user: *mut c_void) -> i32,
    #[doc = " Tells the views whether the host's main window is maximized, so the zoom button shows the right icon"]
    #[doc = " and label. Call it when the window changes (and once at the start)."]
    pub host_set_window_maximized: unsafe extern "C" fn(host: *mut VekaHost, maximized: bool) -> i32,
    #[doc = " What the point (`x`, `y`) of the Veka area is for the host's window, as of the last drawing. On a"]
    #[doc = " press over `Drag`, the host starts moving its window (and toggles maximize on a double click)."]
    pub host_window_region_at: unsafe extern "C" fn(host: *mut VekaHost, x: f32, y: f32) -> VekaWindowRegion,
    #[doc = " `view` in front of `element`, at its size and aligned in it (a badge: `VEKA_ALIGNMENT2D_TOP_TRAILING`)."]
    #[doc = " Both are consumed."]
    pub overlay: unsafe extern "C" fn(
        element: *mut VekaElement,
        view: *mut VekaElement,
        alignment_: VekaAlignment2d,
    ) -> *mut VekaElement,
    #[doc = " `view` behind `element`, at its size and aligned in it (`veka_background` fills a color). Both are"]
    #[doc = " consumed."]
    pub background_view: unsafe extern "C" fn(
        element: *mut VekaElement,
        view: *mut VekaElement,
        alignment_: VekaAlignment2d,
    ) -> *mut VekaElement,
    #[doc = " `element` shows only where `mask` is opaque; `mask` is proposed the size of `element`. Both are"]
    #[doc = " consumed."]
    pub mask: unsafe extern "C" fn(
        element: *mut VekaElement,
        mask: *mut VekaElement,
        alignment_: VekaAlignment2d,
    ) -> *mut VekaElement,
    #[doc = " `element` takes its ideal size on the chosen axes, whatever is proposed (a text that does not wrap)."]
    pub fixed_size:
        unsafe extern "C" fn(element: *mut VekaElement, horizontal: bool, vertical: bool) -> *mut VekaElement,
    #[doc = " In a stack, the views of higher priority get their space first (0 by default)."]
    pub layout_priority: unsafe extern "C" fn(element: *mut VekaElement, priority: f32) -> *mut VekaElement,
    #[doc = " Puts the center of `element` at (`x`, `y`) of the space proposed, which it all takes."]
    pub position: unsafe extern "C" fn(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement,
    #[doc = " Among its siblings, a view of higher index is drawn above and takes the pointer first (0 by default)."]
    pub z_index: unsafe extern "C" fn(element: *mut VekaElement, index: f32) -> *mut VekaElement,
    #[doc = " How the content is aligned in the last `veka_frame` of `element` (centered by default)."]
    pub frame_alignment:
        unsafe extern "C" fn(element: *mut VekaElement, alignment_: VekaAlignment2d) -> *mut VekaElement,
    #[doc = " Any weight of the content, from 1 to 1000 (400 regular, 700 bold): symbols follow it continuously."]
    pub font_weight_value: unsafe extern "C" fn(element: *mut VekaElement, weight: f32) -> *mut VekaElement,
    #[doc = " The size of the symbols of `element` (consumed) next to their text."]
    pub image_scale:
        unsafe extern "C" fn(element: *mut VekaElement, scale: VekaImageScale) -> *mut VekaElement,
    #[doc = " How a variable value shows on the symbols of `element` (consumed)."]
    pub symbol_variable_value_mode: unsafe extern "C" fn(
        element: *mut VekaElement,
        mode: VekaSymbolVariableValueMode,
    ) -> *mut VekaElement,
    #[doc = " A text read as Markdown: `**bold**`, `*italic*`, `~~struck~~`, `` `code` ``, `[link](url)`."]
    pub text_markdown: unsafe extern "C" fn(markdown: *const c_char) -> *mut VekaElement,
    #[doc = " A view inside a text (a symbol), to join to other texts with `veka_text_concat`. `view` is consumed."]
    pub text_view: unsafe extern "C" fn(view: *mut VekaElement) -> *mut VekaElement,
    #[doc = " `a + b`: one text whose pieces keep their attributes (texts and text modifiers); other views are put"]
    #[doc = " side by side. Both are consumed."]
    pub text_concat: unsafe extern "C" fn(a: *mut VekaElement, b: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Bold text."]
    pub bold: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Italic text (the family's italic, or slanted glyphs when it has none)."]
    pub italic: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Text in the monospaced family."]
    pub monospaced: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Underlined text; `color` may be `NULL` (the text's color)."]
    pub underline: unsafe extern "C" fn(
        element: *mut VekaElement,
        pattern: VekaLinePattern,
        color: *const VekaColor,
    ) -> *mut VekaElement,
    #[doc = " Struck-through text; `color` may be `NULL` (the text's color)."]
    pub strikethrough: unsafe extern "C" fn(
        element: *mut VekaElement,
        pattern: VekaLinePattern,
        color: *const VekaColor,
    ) -> *mut VekaElement,
    #[doc = " Extra space after each character, in points (also `kerning`)."]
    pub tracking: unsafe extern "C" fn(element: *mut VekaElement, points: f32) -> *mut VekaElement,
    #[doc = " Raises the text (lowers it when negative), in points."]
    pub baseline_offset: unsafe extern "C" fn(element: *mut VekaElement, points: f32) -> *mut VekaElement,
    #[doc = " At most `max_lines` lines (0: no limit), taking at least the height of `min_lines` lines."]
    pub line_limit:
        unsafe extern "C" fn(element: *mut VekaElement, max_lines: u32, min_lines: u32) -> *mut VekaElement,
    #[doc = " Where a text too long for its lines loses its characters."]
    pub truncation_mode:
        unsafe extern "C" fn(element: *mut VekaElement, mode: VekaTruncation) -> *mut VekaElement,
    #[doc = " How the lines of a text are aligned with each other."]
    pub multiline_text_alignment:
        unsafe extern "C" fn(element: *mut VekaElement, alignment: VekaTextAlignment) -> *mut VekaElement,
    #[doc = " Extra space between the lines of a text, in points."]
    pub line_spacing: unsafe extern "C" fn(element: *mut VekaElement, points: f32) -> *mut VekaElement,
    #[doc = " The text may shrink down to `scale` (0 to 1) to fit before it is shortened."]
    pub minimum_scale_factor: unsafe extern "C" fn(element: *mut VekaElement, scale: f32) -> *mut VekaElement,
    #[doc = " What a click on a link of the texts of `element` does."]
    pub on_open_url: unsafe extern "C" fn(
        element: *mut VekaElement,
        open: VekaOpenUrlFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A horizontal stack whose children are aligned vertically: top, center, bottom or on their first or"]
    #[doc = " last text baseline. A negative `spacing` takes the default one. The `count` elements are consumed."]
    pub hstack_vertical: unsafe extern "C" fn(
        spacing: f32,
        alignment: VekaVerticalAlignment,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A grid: each element is a row (`veka_grid_row`) or a view across all the columns (a divider). The"]
    #[doc = " columns take the width of their widest cell. A negative spacing takes the default one. The `count`"]
    #[doc = " elements are consumed."]
    pub grid: unsafe extern "C" fn(
        alignment: VekaAlignment2d,
        horizontal_spacing: f32,
        vertical_spacing: f32,
        rows: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A row of a grid: one element per cell, aligned as the grid says. The `count` elements are consumed."]
    pub grid_row: unsafe extern "C" fn(cells: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " A row of a grid whose cells are aligned vertically as `alignment` says. The `count` elements are"]
    #[doc = " consumed."]
    pub grid_row_aligned: unsafe extern "C" fn(
        alignment: VekaVerticalAlignment,
        cells: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " The cell spans `columns` columns."]
    pub grid_cell_columns: unsafe extern "C" fn(element: *mut VekaElement, columns: u32) -> *mut VekaElement,
    #[doc = " The horizontal alignment of the whole column of the cell."]
    pub grid_column_alignment:
        unsafe extern "C" fn(element: *mut VekaElement, alignment: VekaAlignment) -> *mut VekaElement,
    #[doc = " Where the view goes in its cell, instead of the grid's or the row's alignment."]
    pub grid_cell_anchor:
        unsafe extern "C" fn(element: *mut VekaElement, anchor: VekaAlignment2d) -> *mut VekaElement,
    #[doc = " The view does not size its column (`horizontal`) or its row (`vertical`): it takes what the others"]
    #[doc = " give (a divider)."]
    pub grid_cell_unsized_axes:
        unsafe extern "C" fn(element: *mut VekaElement, horizontal: bool, vertical: bool) -> *mut VekaElement,
    #[doc = " Moves the x point by which the view is aligned in a vertical stack for `alignment`: `f` gives it"]
    #[doc = " from the view's dimensions, from its leading edge. `user` must stay valid while the view exists."]
    pub horizontal_alignment_guide: unsafe extern "C" fn(
        element: *mut VekaElement,
        alignment: VekaAlignment,
        f: VekaGuideFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Moves the y point by which the view is aligned in a horizontal stack for `alignment` (a baseline"]
    #[doc = " too): `f` gives it from the view's dimensions, from its top. `user` must stay valid while the view"]
    #[doc = " exists."]
    pub vertical_alignment_guide: unsafe extern "C" fn(
        element: *mut VekaElement,
        alignment: VekaVerticalAlignment,
        f: VekaGuideFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " A view that takes the space it is offered and builds its content from it with `build`, during the"]
    #[doc = " layout, each time its size or place changes. The content is put at its top leading corner. `user`"]
    #[doc = " must stay valid while the view exists."]
    pub geometry_reader:
        unsafe extern "C" fn(build: VekaGeometryReaderFn, user: *mut c_void) -> *mut VekaElement,
    #[doc = " The size the reader is given."]
    pub geometry_size: unsafe extern "C" fn(proxy: *const VekaGeometryProxy) -> VekaSize,
    #[doc = " The reader's frame in the window (`space` NULL), in its own space (`space` \"\"), or in the nearest"]
    #[doc = " view around it marked with `veka_coordinate_space(space)`."]
    pub geometry_frame:
        unsafe extern "C" fn(proxy: *const VekaGeometryProxy, space: *const c_char) -> VekaRect,
    #[doc = " Names the space of `element` for the geometry readers inside it (`veka_geometry_frame`)."]
    pub coordinate_space:
        unsafe extern "C" fn(element: *mut VekaElement, name: *const c_char) -> *mut VekaElement,
    #[doc = " A container that measures and places its subviews with `size` and `place`, as SwiftUI's `Layout`."]
    #[doc = " What they keep between calls (a cache) goes behind `user`, which must stay valid while the view"]
    #[doc = " exists. The `count` elements are consumed."]
    pub custom_layout: unsafe extern "C" fn(
        size: VekaLayoutSizeFn,
        place: VekaLayoutPlaceFn,
        user: *mut c_void,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A stack whose kind is chosen at run time, as SwiftUI's `AnyLayout`: going from one kind to another"]
    #[doc = " (in `veka_with_animation`) keeps the subviews and their state and moves them to their new place."]
    #[doc = " `alignment` is on the cross axis (both for a `ZStack`); a negative `spacing` takes the default one."]
    #[doc = " The `count` elements are consumed."]
    pub any_layout: unsafe extern "C" fn(
        kind: VekaLayoutKind,
        alignment: VekaAlignment,
        spacing: f32,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " The number of subviews."]
    pub subviews_count: unsafe extern "C" fn(subviews: *mut VekaSubviews) -> usize,
    #[doc = " Measures subview `index` for `proposal`."]
    pub subview_size_that_fits:
        unsafe extern "C" fn(subviews: *mut VekaSubviews, index: usize, proposal: VekaProposal) -> VekaSize,
    #[doc = " The size and text baselines of subview `index` for `proposal`."]
    pub subview_dimensions: unsafe extern "C" fn(
        subviews: *mut VekaSubviews,
        index: usize,
        proposal: VekaProposal,
    ) -> VekaViewDimensions,
    #[doc = " Places subview `index`: its `anchor` point goes to (`x`, `y`) in the window, at its size for"]
    #[doc = " `proposal`."]
    pub subview_place: unsafe extern "C" fn(
        subviews: *mut VekaSubviews,
        index: usize,
        x: f32,
        y: f32,
        anchor: VekaAlignment2d,
        proposal: VekaProposal,
    ),
    #[doc = " The layout priority of subview `index` (0 by default)."]
    pub subview_priority: unsafe extern "C" fn(subviews: *mut VekaSubviews, index: usize) -> f32,
    #[doc = " The value subview `index` gives for `key` (`veka_layout_value`), or `fallback`."]
    pub subview_value: unsafe extern "C" fn(
        subviews: *mut VekaSubviews,
        index: usize,
        key: *const c_char,
        fallback: f32,
    ) -> f32,
    #[doc = " A value the view gives to the custom layout around it, read with `veka_subview_value(key)`."]
    pub layout_value:
        unsafe extern "C" fn(element: *mut VekaElement, key: *const c_char, value: f32) -> *mut VekaElement,
    #[doc = " A new model handle. The C keeps its data; free it with `veka_shared_free` once no view uses it."]
    pub shared_new: unsafe extern "C" fn() -> *mut VekaShared,
    pub shared_free: unsafe extern "C" fn(shared: *mut VekaShared),
    #[doc = " A view evaluated on its own: `setup` (its states) then `body`, called again when one of its states or"]
    #[doc = " a model it read (`veka_shared_read`) changes, without evaluating the view around it. Two views at the"]
    #[doc = " same place with the same `body` are the same view (they keep their states). `user` must stay valid"]
    #[doc = " while the view exists."]
    pub view:
        unsafe extern "C" fn(setup: VekaSetupFn, body: VekaBodyFn, user: *mut c_void) -> *mut VekaElement,
    #[doc = " The view being evaluated reads the whole model: call it in a body (it does nothing elsewhere)."]
    pub shared_read: unsafe extern "C" fn(shared: *const VekaShared),
    #[doc = " The view being evaluated reads the field `field` of the model (a number the C chooses): it is"]
    #[doc = " evaluated again only when that field (or the whole model) changes."]
    pub shared_read_key: unsafe extern "C" fn(shared: *const VekaShared, field: u32),
    #[doc = " The model changed: every view that read it is evaluated again before the next frame."]
    pub shared_changed: unsafe extern "C" fn(shared: *const VekaShared),
    #[doc = " The field `field` of the model changed: the views that read it (or the whole model) are evaluated"]
    #[doc = " again before the next frame."]
    pub shared_changed_key: unsafe extern "C" fn(shared: *const VekaShared, field: u32),
    #[doc = " Puts `value` under `name` in the environment of `element` and of the views inside it, read with"]
    #[doc = " `veka_environment_get_pointer`. Veka does not own it: it must stay valid while the view exists."]
    pub environment_pointer: unsafe extern "C" fn(
        element: *mut VekaElement,
        name: *const c_char,
        value: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The pointer put under `name` above the view being evaluated, or NULL."]
    pub environment_get_pointer: unsafe extern "C" fn(name: *const c_char) -> *mut c_void,
    #[doc = " Puts the number `value` under `name` in the environment of `element` and of the views inside it."]
    pub environment_number:
        unsafe extern "C" fn(element: *mut VekaElement, name: *const c_char, value: f64) -> *mut VekaElement,
    #[doc = " The number put under `name` above the view being evaluated, or `fallback`."]
    pub environment_get_number: unsafe extern "C" fn(name: *const c_char, fallback: f64) -> f64,
    #[doc = " `element` gives the number `value` for the preference `name` to its ancestors (instead of the values"]
    #[doc = " of the views inside it)."]
    pub preference:
        unsafe extern "C" fn(element: *mut VekaElement, name: *const c_char, value: f64) -> *mut VekaElement,
    #[doc = " Calls `changed` with the number of the preference `name` in `element` (the values of the views inside"]
    #[doc = " it combined with `reduce`, `fallback` when none gives one), once it is known and each time it"]
    #[doc = " changes, after the frame is laid out. `user` must stay valid while the view exists."]
    pub on_preference_change: unsafe extern "C" fn(
        element: *mut VekaElement,
        name: *const c_char,
        reduce: VekaPreferenceReduce,
        fallback: f64,
        changed: VekaPreferenceFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Now, in local time (the host's time when it set one with `veka_set_local_now`)."]
    pub date_time_now: unsafe extern "C" fn() -> VekaDateTime,
    pub set_local_now: unsafe extern "C" fn(now: VekaLocalNowFn, user: *mut c_void),
    #[doc = " Creates a date state (the first time) or finds the same one (the next times)."]
    pub state_new_date_time:
        unsafe extern "C" fn(cx: *mut VekaContext, initial: VekaDateTime) -> *mut VekaState,
    pub state_get_date_time: unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState) -> VekaDateTime,
    pub state_set_date_time:
        unsafe extern "C" fn(cx: *mut VekaContext, s: *mut VekaState, value: VekaDateTime),
    #[doc = " The function that opens the addresses of `veka_link` and of the links of texts, for a host (Unreal,"]
    #[doc = " Unity) that opens them itself. NULL: the system's browser again."]
    pub set_open_url: unsafe extern "C" fn(open: VekaOpenUrlHostFn, user: *mut c_void),
    #[doc = " A progress view: `title` may be NULL; `value` < 0 means the progress is unknown (a spinning wheel),"]
    #[doc = " otherwise a bar of `value` out of `total`."]
    pub progress_view: unsafe extern "C" fn(title: *const c_char, value: f64, total: f64) -> *mut VekaElement,
    #[doc = " A gauge of `value` from `min` to `max`, with its texts (each may be NULL)."]
    pub gauge: unsafe extern "C" fn(
        value: f64,
        min: f64,
        max: f64,
        label: *const c_char,
        current_value_label: *const c_char,
        minimum_value_label: *const c_char,
        maximum_value_label: *const c_char,
    ) -> *mut VekaElement,
    #[doc = " A link: `title` in the accent color, a click opens `url` (with `veka_on_open_url` around it, or the"]
    #[doc = " function of `veka_set_open_url`, or the system's browser)."]
    pub link: unsafe extern "C" fn(title: *const c_char, url: *const c_char) -> *mut VekaElement,
    #[doc = " A label whose title and icon are any elements (both consumed)."]
    pub label_with: unsafe extern "C" fn(title: *mut VekaElement, icon: *mut VekaElement) -> *mut VekaElement,
    #[doc = " A form: `count` rows (consumed), some of them sections (`veka_form_section`)."]
    pub form: unsafe extern "C" fn(rows: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " A section of a form with its header (NULL: none) and `count` rows (consumed)."]
    pub form_section: unsafe extern "C" fn(
        header: *const c_char,
        rows: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A value with its label (`content` consumed); in a form, the label goes in the column of labels."]
    pub labeled_content:
        unsafe extern "C" fn(title: *const c_char, content: *mut VekaElement) -> *mut VekaElement,
    #[doc = " A date picker (`title` may be NULL) bound to a date state (`veka_state_new_date_time`). `min` and `max`"]
    #[doc = " may be NULL (no bound)."]
    pub date_picker: unsafe extern "C" fn(
        title: *const c_char,
        selection: *mut VekaState,
        components: VekaDatePickerComponents,
        min: *const VekaDateTime,
        max: *const VekaDateTime,
    ) -> *mut VekaElement,
    pub progress_view_style:
        unsafe extern "C" fn(element: *mut VekaElement, style: VekaProgressViewStyle) -> *mut VekaElement,
    pub gauge_style:
        unsafe extern "C" fn(element: *mut VekaElement, style: VekaGaugeStyle) -> *mut VekaElement,
    pub label_style:
        unsafe extern "C" fn(element: *mut VekaElement, style: VekaLabelStyle) -> *mut VekaElement,
    pub form_style: unsafe extern "C" fn(element: *mut VekaElement, style: VekaFormStyle) -> *mut VekaElement,
    pub date_picker_style:
        unsafe extern "C" fn(element: *mut VekaElement, style: VekaDatePickerStyle) -> *mut VekaElement,
    #[doc = " A custom symbol by its name (UTF-8, copied), as `Image(symbol:)` in `.vk`: one of a `.vkglyph` file"]
    #[doc = " added with `veka_symbols_register_file` or `veka_symbols_register_dir`. An unknown name draws nothing."]
    pub image_symbol: unsafe extern "C" fn(name: *const c_char) -> *mut VekaElement,
    #[doc = " Adds the custom symbols of a `.vkglyph` file (path in UTF-8). Returns how many, or -1 if the file"]
    #[doc = " cannot be read or is wrong (`veka_last_error` says why)."]
    pub symbols_register_file: unsafe extern "C" fn(path: *const c_char) -> i32,
    #[doc = " Adds the custom symbols of every `.vkglyph` file of a folder (path in UTF-8). Returns how many; if a"]
    #[doc = " file could not be read, the others are still added and `veka_last_error` names it."]
    pub symbols_register_dir: unsafe extern "C" fn(path: *const c_char) -> i32,
    #[doc = " Gives a role to `element` (consumed), usually a `veka_button` for `veka_alert`: a destructive button"]
    #[doc = " is drawn in red."]
    pub button_role:
        unsafe extern "C" fn(element: *mut VekaElement, role: VekaButtonRole) -> *mut VekaElement,
    #[doc = " An alert over the window while `is_presented` (a boolean state) is true: `title`, an optional"]
    #[doc = " `message` (NULL for none) and the `count` `buttons` (consumed; an « OK » when there are none)."]
    #[doc = " A click on a button closes the alert, then runs the button; Enter runs the default button and Escape"]
    #[doc = " the `Cancel` one. `element` is consumed."]
    pub alert: unsafe extern "C" fn(
        element: *mut VekaElement,
        title: *const c_char,
        is_presented: *mut VekaState,
        buttons: *const *mut VekaElement,
        count: usize,
        message: *const c_char,
    ) -> *mut VekaElement,
    #[doc = " A dialog that asks to confirm an action, as `veka_alert` but with the buttons one under the other"]
    #[doc = " and the `Cancel` one last. `title_visible` false hides the title."]
    pub confirmation_dialog: unsafe extern "C" fn(
        element: *mut VekaElement,
        title: *const c_char,
        title_visible: bool,
        is_presented: *mut VekaState,
        buttons: *const *mut VekaElement,
        count: usize,
        message: *const c_char,
    ) -> *mut VekaElement,
    #[doc = " Puts `element` (consumed) at its place in the `veka_toolbar` (or the bar of the stack) around."]
    pub toolbar_item: unsafe extern "C" fn(
        element: *mut VekaElement,
        placement: VekaToolbarItemPlacement,
    ) -> *mut VekaElement,
    #[doc = " The title of `element` (consumed) in the toolbar around it; in a stack, the title of the page on top."]
    pub navigation_title:
        unsafe extern "C" fn(element: *mut VekaElement, title: *const c_char) -> *mut VekaElement,
    #[doc = " A stack of pages over `root` (consumed): a `veka_navigation_link` shows the page of its value, built by"]
    #[doc = " a `veka_navigation_destination` inside the stack; the back button of the toolbar, ⌘[ or Alt+← goes"]
    #[doc = " back. `path`: a text state that keeps the values of the pages, one per line (NULL: the stack keeps it)."]
    pub navigation_stack:
        unsafe extern "C" fn(root: *mut VekaElement, path: *mut VekaState) -> *mut VekaElement,
    #[doc = " A row that shows the page of `value` in the stack around."]
    pub navigation_link: unsafe extern "C" fn(title: *const c_char, value: *const c_char) -> *mut VekaElement,
    #[doc = " The pages of the values of the stack around: `page(cx, value, user)` builds the page of `value` (NULL:"]
    #[doc = " another destination builds it). `element` is consumed."]
    pub navigation_destination: unsafe extern "C" fn(
        element: *mut VekaElement,
        page: VekaPageFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Columns side by side: `sidebar`, an optional `content` (NULL: two columns) and `detail`, all consumed;"]
    #[doc = " a button of the toolbar hides the sidebar. `visibility`: a text state (`\"all\"`, `\"doubleColumn\"`,"]
    #[doc = " `\"detailOnly\"`) that keeps which columns are shown, or NULL."]
    pub navigation_split_view: unsafe extern "C" fn(
        sidebar: *mut VekaElement,
        content: *mut VekaElement,
        detail: *mut VekaElement,
        visibility: *mut VekaState,
    ) -> *mut VekaElement,
    #[doc = " The width of a column of a `veka_navigation_split_view` (put on the column, consumed)."]
    pub navigation_split_view_column_width:
        unsafe extern "C" fn(element: *mut VekaElement, min: f32, ideal: f32, max: f32) -> *mut VekaElement,
    #[doc = " A search field for the text state `text`, in the toolbar around `element` (consumed), or at its top"]
    #[doc = " (`VEKA_SEARCH_FIELD_PLACEMENT_SIDEBAR`). `prompt` is shown while it is empty (NULL: « Search »). ⌘F"]
    #[doc = " goes to it."]
    pub searchable: unsafe extern "C" fn(
        element: *mut VekaElement,
        text: *mut VekaState,
        placement: VekaSearchFieldPlacement,
        prompt: *const c_char,
    ) -> *mut VekaElement,
    #[doc = " Suggestions (the `count` elements, consumed) under the search field of the `veka_searchable` around"]
    #[doc = " `element` (consumed) while one types."]
    pub search_suggestions: unsafe extern "C" fn(
        element: *mut VekaElement,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " The text a search suggestion (`element`, consumed) puts in the field when it is chosen."]
    pub search_completion:
        unsafe extern "C" fn(element: *mut VekaElement, text: *const c_char) -> *mut VekaElement,
    #[doc = " The menus of the app on `element` (consumed), its root view: the `count` items (consumed) are"]
    #[doc = " `veka_command_menu` and `veka_command_group`. The menu bar of macOS shows them, `veka_title_bar` draws"]
    #[doc = " them on Windows, `veka_menu_bar` anywhere."]
    pub commands: unsafe extern "C" fn(
        element: *mut VekaElement,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " A menu of the app, after the View menu. Its `count` lines (consumed) are made as those of `veka_menu`:"]
    #[doc = " `veka_button` (with `veka_keyboard_shortcut`), `veka_toggle`, `veka_menu`, `veka_picker`, `veka_divider`."]
    pub command_menu: unsafe extern "C" fn(
        title: *const c_char,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " Lines (`count`, consumed) put in a standard menu: instead of the group `placement`, before or after it."]
    pub command_group: unsafe extern "C" fn(
        position: VekaCommandGroupPosition,
        placement_: VekaCommandGroupPlacement,
        items: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " The menus of the `veka_commands` around, drawn by Veka as a bar of titles: a click opens a menu, Alt +"]
    #[doc = " its first letter or F10 too."]
    pub menu_bar: unsafe extern "C" fn() -> *mut VekaElement,
    #[doc = " The name of the app in its menus (« About Notes », « Quit Notes »). By default, the name of the program."]
    pub set_app_name: unsafe extern "C" fn(name: *const c_char),
    #[doc = " The menu bar of the host's view, as JSON, for a host that shows it itself (the menu bar of its own"]
    #[doc = " window, or of macOS): `{\"menus\":[{\"title\":\"File\",\"role\":\"file\",\"items\":[…]}]}`, each line"]
    #[doc = " `{\"type\":\"action\",\"id\":3,\"title\":\"Open…\",\"shortcut\":\"ctrl+o\",\"enabled\":true,\"checked\":null,\"standard\":null}`,"]
    #[doc = " `\"submenu\"` (with `items`), `\"header\"` or `\"separator\"`. `mac`: the menus of macOS (the menu of the app,"]
    #[doc = " Window), else those of Windows. Ask again before showing it: checks and disabled lines are those of"]
    #[doc = " now. Valid until the next call; NULL on error."]
    pub host_menu_bar: unsafe extern "C" fn(host: *mut VekaHost, mac: bool) -> *const c_char,
    #[doc = " Runs the line `id` of the last `veka_host_menu_bar`. Returns 0, 1 when the line asks the app to quit"]
    #[doc = " (« Exit »: the host closes), or -1 on error. A line of a window command (« Minimize ») goes to the"]
    #[doc = " callback of `veka_host_set_window_command_callback`."]
    pub host_perform_menu_item: unsafe extern "C" fn(host: *mut VekaHost, id: u32) -> i32,
    #[doc = " The vibrance of the content."]
    pub vibrance: unsafe extern "C" fn(element: *mut VekaElement, vibrance: VekaVibrance) -> *mut VekaElement,
    #[doc = " A slow, soft background of the app's spectrum behind the content (nothing when calm)."]
    pub ambient_background: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " A white symbol on a rounded tile of a color, as the icons of a settings list or a sidebar."]
    pub symbol_tile: unsafe extern "C" fn(system_image: *const c_char, c: VekaColor) -> *mut VekaElement,
    #[doc = " A task runs in the content while `working` is true: its Abstract Waves surfaces flow and take their color."]
    pub working: unsafe extern "C" fn(element: *mut VekaElement, working: bool) -> *mut VekaElement,
    #[doc = " The Abstract Waves surfaces of the content bloom once each time `value` changes (pass a counter of"]
    #[doc = " finished actions, for example)."]
    pub celebrate: unsafe extern "C" fn(element: *mut VekaElement, value: i64) -> *mut VekaElement,
    #[doc = " The buttons of a sheet or a form, trailing and in the Veka order: cancel on the left, the primary"]
    #[doc = " action on the right (`veka_button_role`). The `count` elements are consumed."]
    pub action_row: unsafe extern "C" fn(items: *const *mut VekaElement, count: usize) -> *mut VekaElement,
    #[doc = " An empty state (UTF-8, copied): a large symbol, a title, a description (may be NULL) and the `count`"]
    #[doc = " buttons under it, which are consumed. As `ContentUnavailableView` of SwiftUI."]
    pub content_unavailable: unsafe extern "C" fn(
        title: *const c_char,
        system_image: *const c_char,
        description: *const c_char,
        actions: *const *mut VekaElement,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " No results for `text` (UTF-8, copied; may be empty), as `ContentUnavailableView.search(text:)`."]
    pub content_unavailable_search: unsafe extern "C" fn(text: *const c_char) -> *mut VekaElement,
    #[doc = " A panel on the trailing side of `element` while `is_presented` (a boolean state) is true, as"]
    #[doc = " `.inspector` of SwiftUI. `element` and `content` are consumed."]
    pub inspector: unsafe extern "C" fn(
        element: *mut VekaElement,
        is_presented: *mut VekaState,
        content: *mut VekaElement,
    ) -> *mut VekaElement,
    #[doc = " Declares the settings window of the app, as SwiftUI's `Settings` scene: the « Settings… » command"]
    #[doc = " (Command or Ctrl + comma) opens it, and `veka_open_window(\"settings\")` too. Returns 0, or -1 on error."]
    pub app_settings: unsafe extern "C" fn(
        app: *mut VekaApp,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " Skips a rule of the Veka Guidelines (`\"VG-SPACING-01\"`, UTF-8, copied) in Veka Design Check, which"]
    #[doc = " runs in debug builds of Veka and prints its warnings in the console. Returns 0, or -1 on error."]
    pub app_design_allow: unsafe extern "C" fn(app: *mut VekaApp, rule: *const c_char) -> i32,
    #[doc = " Goes through `phase_count` phases, as `.phaseAnimator(_:trigger:)`: `content` draws `element` (consumed)"]
    #[doc = " for each phase, and Veka animates from one to the next with `animation` (NULL: `smooth`). With"]
    #[doc = " `has_trigger`, each change of `trigger` plays the phases once, from the first back to it; without, they"]
    #[doc = " loop as long as the view is shown. `user` must stay valid while the view exists."]
    pub phase_animator: unsafe extern "C" fn(
        element: *mut VekaElement,
        phase_count: usize,
        has_trigger: bool,
        trigger: i64,
        animation: *const VekaAnimation,
        content: VekaPhaseContentFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " How the content of `element` (consumed) shows a change, as `.contentTransition(_:)`: `\"numericText\"`,"]
    #[doc = " `\"numericText.countsDown\"`, `\"opacity\"`, `\"interpolate\"`, `\"identity\"`, or a symbol replacement"]
    #[doc = " (`\"replace.magic\"`…). For `.numericText(value:)`, see [`veka_content_transition_numeric_value`]."]
    pub content_transition:
        unsafe extern "C" fn(element: *mut VekaElement, transition: *const c_char) -> *mut VekaElement,
    #[doc = " Digits of `element` (consumed) that roll up when `value` grows and down when it shrinks, as"]
    #[doc = " `.contentTransition(.numericText(value:))`: pass the number the text shows."]
    pub content_transition_numeric_value:
        unsafe extern "C" fn(element: *mut VekaElement, value: f64) -> *mut VekaElement,
    #[doc = " A button that opens the system's share sheet (`ShareLink`) for `count` items: an address"]
    #[doc = " (`https://…`) is shared as a link, `file:///…` as a file, anything else as text. `title` (NULL: « Share »),"]
    #[doc = " `subject` and `message` (NULL: none) are optional."]
    pub share_link: unsafe extern "C" fn(
        items: *const *const c_char,
        count: usize,
        title: *const c_char,
        subject: *const c_char,
        message: *const c_char,
    ) -> *mut VekaElement,
    #[doc = " Shows the texts and images of `element` as placeholders (`.redacted(reason:)`); the views keep their"]
    #[doc = " size and still react."]
    pub redacted:
        unsafe extern "C" fn(element: *mut VekaElement, reason: VekaRedactionReason) -> *mut VekaElement,
    #[doc = " Shows `element` as it is, even inside `veka_redacted` (`.unredacted()`)."]
    pub unredacted: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Hides `element` when the reason is `VEKA_REDACTION_REASON_PRIVACY` (`.privacySensitive()`)."]
    pub privacy_sensitive: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Registers `callback`, the action that undoes a change, under `name` (\"Rename\", shown in the Edit menu"]
    #[doc = " as \"Undo Rename\"). What `callback` registers when it runs is the step that redoes the change. Veka calls"]
    #[doc = " `free(user)` (may be NULL) when it forgets the step. The changes registered during one click or key"]
    #[doc = " are one step."]
    pub undo_register: unsafe extern "C" fn(
        name: *const c_char,
        callback: VekaActionFn,
        user: *mut c_void,
        free: VekaFreeFn,
    ),
    #[doc = " Opens a group: what is registered until `veka_undo_end_group` is one step named `name` (may be NULL:"]
    #[doc = " the name of its first change)."]
    pub undo_begin_group: unsafe extern "C" fn(name: *const c_char),
    #[doc = " Closes the group opened by `veka_undo_begin_group`."]
    pub undo_end_group: unsafe extern "C" fn(),
    #[doc = " Undoes the last step. `false` when there is none."]
    pub undo_undo: unsafe extern "C" fn() -> bool,
    #[doc = " Redoes the last step undone. `false` when there is none."]
    pub undo_redo: unsafe extern "C" fn() -> bool,
    #[doc = " There is a step to undo (`redo`: to redo)."]
    pub undo_can_undo: unsafe extern "C" fn(redo: bool) -> bool,
    #[doc = " The name of the step Undo (`redo`: Redo) would run, `\"\"` when there is none. Valid until the next call."]
    pub undo_action_name: unsafe extern "C" fn(redo: bool) -> *const c_char,
    #[doc = " Keeps at most `levels` steps to undo (0: no limit, the default)."]
    pub undo_set_levels: unsafe extern "C" fn(levels: usize),
    #[doc = " Forgets every step."]
    pub undo_remove_all: unsafe extern "C" fn(),
    #[doc = " What a screen reader says for the view instead of its content: name an icon-only button by its action."]
    pub accessibility_label:
        unsafe extern "C" fn(element: *mut VekaElement, label: *const c_char) -> *mut VekaElement,
    #[doc = " What using the view does, said after its label (\"Moves the file to the Trash\")."]
    pub accessibility_hint:
        unsafe extern "C" fn(element: *mut VekaElement, hint: *const c_char) -> *mut VekaElement,
    #[doc = " The value said after the label (\"50 %\"), when the view's own does not say it well."]
    pub accessibility_value:
        unsafe extern "C" fn(element: *mut VekaElement, value: *const c_char) -> *mut VekaElement,
    #[doc = " Adds traits (`VEKA_TRAIT_HEADER | …`) to what the view says it is."]
    pub accessibility_add_traits:
        unsafe extern "C" fn(element: *mut VekaElement, traits: u32) -> *mut VekaElement,
    #[doc = " Removes traits from what the view says it is."]
    pub accessibility_remove_traits:
        unsafe extern "C" fn(element: *mut VekaElement, traits: u32) -> *mut VekaElement,
    #[doc = " Hides the view and what it holds from screen readers (a decoration)."]
    pub accessibility_hidden:
        unsafe extern "C" fn(element: *mut VekaElement, hidden: bool) -> *mut VekaElement,
    #[doc = " Makes the view one element for screen readers."]
    pub accessibility_element: unsafe extern "C" fn(
        element: *mut VekaElement,
        children: VekaAccessibilityChildren,
    ) -> *mut VekaElement,
    #[doc = " An action a screen reader offers for the view in its menu (\"Delete\"). `callback` and `user` stay valid"]
    #[doc = " as long as the interface."]
    pub accessibility_action: unsafe extern "C" fn(
        element: *mut VekaElement,
        name: *const c_char,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " What a swipe up or down does on the view: it becomes adjustable, as a slider."]
    pub accessibility_adjustable_action: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaAdjustFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The order in which screen readers go through views of the same container: the higher first."]
    pub accessibility_sort_priority:
        unsafe extern "C" fn(element: *mut VekaElement, priority: f64) -> *mut VekaElement,
    #[doc = " Makes the view a heading of `level` (1 to 6; 0: unspecified)."]
    pub accessibility_heading:
        unsafe extern "C" fn(element: *mut VekaElement, level: u32) -> *mut VekaElement,
    #[doc = " A name for tests and automation, never said."]
    pub accessibility_identifier:
        unsafe extern "C" fn(element: *mut VekaElement, identifier: *const c_char) -> *mut VekaElement,
    #[doc = " Plugs screen readers into the host's window: its `HWND` on Windows (forward `WM_GETOBJECT` to"]
    #[doc = " `veka_host_handle_wm_getobject`), its `NSView` on macOS. `x`, `y`: where Veka's area is in that window,"]
    #[doc = " in points. Call it once, before the window is first focused if possible. Nothing on other systems."]
    pub host_set_native_window:
        unsafe extern "C" fn(host: *mut VekaHost, native: *mut c_void, x: f32, y: f32) -> i32,
    #[doc = " Answers `WM_GETOBJECT` of the host's window (Windows): `true` and `*result` to return from the window"]
    #[doc = " procedure, `false` to give the message to `DefWindowProc`."]
    pub host_handle_wm_getobject:
        unsafe extern "C" fn(host: *mut VekaHost, wparam: usize, lparam: isize, result: *mut isize) -> bool,
    #[doc = " Writes up to `capacity` nodes of Veka's tree for screen readers in `out` (NULL to count them) and"]
    #[doc = " returns how many there are. A view the host shows over its own takes a click of the screen reader with"]
    #[doc = " `veka_host_event`."]
    pub host_accessibility_nodes:
        unsafe extern "C" fn(host: *mut VekaHost, out: *mut VekaAccessNode, capacity: usize) -> usize,
    #[doc = " Names the app (`\"com.example.notes\"`, UTF-8, copied): its settings are kept in `settings.json` in the"]
    #[doc = " folder of its data. `veka_app_run` uses the name of the program when none is given. Returns 0, or -1"]
    #[doc = " on error."]
    pub app_set_id: unsafe extern "C" fn(id: *const c_char) -> i32,
    #[doc = " Forgets the setting `key` of the app: the views that keep it go back to their initial value."]
    pub app_storage_remove: unsafe extern "C" fn(key: *const c_char) -> i32,
    #[doc = " Returns once every change of the settings is written (before the host app quits)."]
    pub app_storage_flush: unsafe extern "C" fn(),
    #[doc = " Host mode: the settings are kept by the host app (its save system, a game's profile) instead of a"]
    #[doc = " file. `load` is called now; `save` after each change. `user` is given back to both and stays valid as"]
    #[doc = " long as the interface. Returns 0, or -1 on error."]
    pub app_storage_set_backend:
        unsafe extern "C" fn(load: VekaStorageLoadFn, save: VekaStorageSaveFn, user: *mut c_void) -> i32,
    #[doc = " Host mode: names the window of `host`'s view for `veka_scene_storage_new_*` (`\"inventory\"`, UTF-8,"]
    #[doc = " copied). Views with the same id find the same values. Returns 0, or -1 on error."]
    pub host_set_scene_id: unsafe extern "C" fn(host: *mut VekaHost, id: *const c_char) -> i32,
    #[doc = " A whole number setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view"]
    #[doc = " with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`."]
    pub app_storage_new_int:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: i64) -> *mut VekaState,
    #[doc = " A whole number value kept for this window under `key` (the tab it shows), found again when the window opens"]
    #[doc = " again."]
    pub scene_storage_new_int:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: i64) -> *mut VekaState,
    #[doc = " A number setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view"]
    #[doc = " with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`."]
    pub app_storage_new_number:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: f64) -> *mut VekaState,
    #[doc = " A number value kept for this window under `key` (the tab it shows), found again when the window opens"]
    #[doc = " again."]
    pub scene_storage_new_number:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: f64) -> *mut VekaState,
    #[doc = " A boolean setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view"]
    #[doc = " with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`."]
    pub app_storage_new_bool:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: bool) -> *mut VekaState,
    #[doc = " A boolean value kept for this window under `key` (the tab it shows), found again when the window opens"]
    #[doc = " again."]
    pub scene_storage_new_bool:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: bool) -> *mut VekaState,
    #[doc = " A color setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view"]
    #[doc = " with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`."]
    pub app_storage_new_color:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: VekaColor) -> *mut VekaState,
    #[doc = " A color value kept for this window under `key` (the tab it shows), found again when the window opens"]
    #[doc = " again."]
    pub scene_storage_new_color:
        unsafe extern "C" fn(cx: *mut VekaContext, key: *const c_char, initial: VekaColor) -> *mut VekaState,
    #[doc = " A text (NULL: \"\") setting kept by the app under `key` (UTF-8, copied), `initial` until it has one: every view"]
    #[doc = " with the same key shares it, and it is there again at the next launch. Same rules as `veka_state_new_*`."]
    pub app_storage_new_string: unsafe extern "C" fn(
        cx: *mut VekaContext,
        key: *const c_char,
        initial: *const c_char,
    ) -> *mut VekaState,
    #[doc = " A text (NULL: \"\") value kept for this window under `key` (the tab it shows), found again when the window opens"]
    #[doc = " again."]
    pub scene_storage_new_string: unsafe extern "C" fn(
        cx: *mut VekaContext,
        key: *const c_char,
        initial: *const c_char,
    ) -> *mut VekaState,
    #[doc = " Makes `app` a document app: its documents are files of the kind `type_name` (« Note »), with the"]
    #[doc = " `count` extensions of `extensions` (without dot, the first for new files), shown by `editor`. Veka"]
    #[doc = " gives the File menu and the rest. A new document is empty. Returns 0, or -1 on error."]
    pub app_document_group: unsafe extern "C" fn(
        app: *mut VekaApp,
        type_name: *const c_char,
        extensions: *const *const c_char,
        count: usize,
        editor: VekaDocumentEditorFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " The document's text (UTF-8, invalid bytes replaced). Valid until the next call."]
    pub document_text: unsafe extern "C" fn(d: *mut VekaDocument) -> *const c_char,
    #[doc = " Replaces the document's content by `text` (UTF-8, copied): the document is edited."]
    pub document_set_text: unsafe extern "C" fn(d: *mut VekaDocument, text: *const c_char) -> i32,
    #[doc = " The document's bytes, `*len` of them. Valid until the next call."]
    pub document_bytes: unsafe extern "C" fn(d: *mut VekaDocument, len: *mut usize) -> *const u8,
    #[doc = " Replaces the document's content by the `len` bytes of `data` (copied)."]
    pub document_set_bytes: unsafe extern "C" fn(d: *mut VekaDocument, data: *const u8, len: usize) -> i32,
    #[doc = " A text state tied to the document's text, for a `veka_text_editor` or a `veka_text_field`: what is typed"]
    #[doc = " edits the document. Called in the editor, in the same order each time, as `veka_state_new_*`."]
    pub document_text_state:
        unsafe extern "C" fn(cx: *mut VekaContext, d: *mut VekaDocument) -> *mut VekaState,
    #[doc = " Adds the translations of the `.vktrad` (or `.xcstrings`) file at `path` (UTF-8). 0, or -1 with"]
    #[doc = " `veka_last_error` when the file can't be read."]
    pub strings_load: unsafe extern "C" fn(path: *const c_char) -> i32,
    #[doc = " Adds the translations of `json`, the text of a `.vktrad` file (UTF-8, copied). 0, or -1."]
    pub strings_load_source: unsafe extern "C" fn(json: *const c_char) -> i32,
    #[doc = " Forgets every catalog."]
    pub strings_clear: unsafe extern "C" fn(),
    #[doc = " The translation of `key` (UTF-8) in the language of the system, or `key` itself. Valid until the next"]
    #[doc = " call."]
    pub localized: unsafe extern "C" fn(key: *const c_char) -> *const c_char,
    #[doc = " A text shown as it is, never translated (a name, a value), as SwiftUI's `Text(verbatim:)`."]
    pub text_verbatim: unsafe extern "C" fn(content: *const c_char) -> *mut VekaElement,
    #[doc = " The views inside `element` (consumed) speak `identifier` (`\"fr-FR\"`, `\"ar\"`): their texts are"]
    #[doc = " translated and they read right to left for Arabic or Hebrew. Texts are translated when they are made,"]
    #[doc = " so only those of the components below it change."]
    pub locale:
        unsafe extern "C" fn(element: *mut VekaElement, identifier: *const c_char) -> *mut VekaElement,
    #[doc = " The language of the system for a host app (`\"fr-FR\"`): its texts and formats follow it. 0, or -1."]
    pub host_set_locale: unsafe extern "C" fn(host: *mut VekaHost, identifier: *const c_char) -> i32,
    #[doc = " `element` (consumed) as a one-page vector PDF: `width` and `height` offered to it (0: its ideal size)."]
    #[doc = " Its bytes, `*len` of them, valid until the next call; NULL on error."]
    pub pdf: unsafe extern "C" fn(
        element: *mut VekaElement,
        width: f32,
        height: f32,
        len: *mut usize,
    ) -> *const u8,
    #[doc = " `element` (consumed) on pages of `paper_width` × `paper_height` points (595 × 842: A4) with `margin`"]
    #[doc = " points around, as many as its height needs. Same rules as `veka_pdf`."]
    pub pdf_pages: unsafe extern "C" fn(
        element: *mut VekaElement,
        paper_width: f32,
        paper_height: f32,
        margin: f32,
        len: *mut usize,
    ) -> *const u8,
    #[doc = " Prints `element` (consumed) with the print dialog of the system, on pages as `veka_pdf_pages` (0 for"]
    #[doc = " the paper: A4). `job_name` (UTF-8, NULL: \"Veka\") names it in the queue. 1: printed, 0: cancelled, -1"]
    #[doc = " with `veka_last_error`."]
    pub print: unsafe extern "C" fn(
        element: *mut VekaElement,
        job_name: *const c_char,
        paper_width: f32,
        paper_height: f32,
        margin: f32,
    ) -> i32,
    #[doc = " The text fields of the subtree check their spelling (`true`): the words the system's checker does"]
    #[doc = " not know are underlined in red, and a right click on one offers its corrections."]
    pub spell_checking: unsafe extern "C" fn(element: *mut VekaElement, on: bool) -> *mut VekaElement,
    #[doc = " Adds an icon of the app in the menu bar of macOS or the notification area of Windows, as SwiftUI's"]
    #[doc = " `MenuBarExtra`. `system_image` names a symbol (`\"bolt\"`). `body` gives the menu: a `veka_vstack` of"]
    #[doc = " `veka_button`, `veka_toggle`, `veka_divider` and `veka_menu` (its lines), rebuilt when a state changes."]
    #[doc = " An app with only this icon runs without a window until a `veka_quit_app()`. Returns 0, or -1 on error."]
    pub app_menu_bar_extra: unsafe extern "C" fn(
        app: *mut VekaApp,
        title: *const c_char,
        system_image: *const c_char,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " Quits the app, as the « Quit » command (each window is asked to close first). Call it in an action."]
    pub quit_app: unsafe extern "C" fn(),
    #[doc = " Shows a notification of the system with `title` and `body` (macOS Notification Center, Windows toast;"]
    #[doc = " run by `cargo run`, it is written to the log). Returns 0, or -1 on error."]
    pub notification_post: unsafe extern "C" fn(title: *const c_char, body: *const c_char) -> i32,
    #[doc = " Shows `notification`, with its subtitle and buttons. Returns 0, or -1 on error."]
    pub notification_post_ex: unsafe extern "C" fn(notification: *const VekaNotification) -> i32,
    #[doc = " Asks the user whether the app may post notifications; `then(granted, user)` gets the answer."]
    pub notifications_request_authorization:
        unsafe extern "C" fn(then: VekaAuthorizationFn, user: *mut c_void),
    #[doc = " `f` is called when the user clicks a notification of the app or one of its buttons (NULL: no more)."]
    pub notifications_on_response: unsafe extern "C" fn(f: VekaNotificationResponseFn, user: *mut c_void),
    #[doc = " Sets whether the app shows in the Dock, as `NSApplication.ActivationPolicy`. No effect outside macOS."]
    #[doc = " Returns 0, or -1 on error."]
    pub app_activation_policy: unsafe extern "C" fn(app: *mut VekaApp, policy: VekaActivationPolicy) -> i32,
    #[doc = " A group of related controls, as SwiftUI's `ControlGroup`: the `count` `items` (consumed), usually"]
    #[doc = " buttons, side by side in one frame. In a menu of the system, its buttons become lines."]
    pub control_group: unsafe extern "C" fn(
        items: *const *mut VekaElement,
        count: usize,
        style: VekaControlGroupStyle,
    ) -> *mut VekaElement,
    #[doc = " Shows the Open dialog of the system when `is_presented` (a boolean state) becomes true, as SwiftUI's"]
    #[doc = " `.fileImporter`: for files with one of the `count` `extensions` (`\"png\"`; 0: any file), one or more"]
    #[doc = " (`multiple`). `done` gets the chosen paths; it is not called when the user cancels."]
    pub file_importer: unsafe extern "C" fn(
        element: *mut VekaElement,
        is_presented: *mut VekaState,
        extensions: *const *const c_char,
        count: usize,
        multiple: bool,
        done: VekaFilesFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Shows the Save dialog of the system when `is_presented` (a boolean state) becomes true, as SwiftUI's"]
    #[doc = " `.fileExporter`, proposing `default_name` with the `extension` (`\"txt\"`), then writes there the bytes"]
    #[doc = " that `contents` gives. `done` (may be NULL) gets the path written, or the error; it is not called"]
    #[doc = " when the user cancels."]
    pub file_exporter: unsafe extern "C" fn(
        element: *mut VekaElement,
        is_presented: *mut VekaState,
        extension: *const c_char,
        default_name: *const c_char,
        contents: VekaBytesFn,
        done: VekaSavedFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Where the scroll views inside `element` stop: a page at a time, or on the edge of a view."]
    pub scroll_target_behavior: unsafe extern "C" fn(
        element: *mut VekaElement,
        behavior: VekaScrollTargetBehavior,
    ) -> *mut VekaElement,
    #[doc = " The views of the container `element` (a stack) are where a view-aligned scroll view stops, and the"]
    #[doc = " ids `veka_scroll_position` names (their `veka_id`)."]
    pub scroll_target_layout: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " The scroll views inside `element` draw their content past their edges."]
    pub scroll_clip_disabled: unsafe extern "C" fn(element: *mut VekaElement) -> *mut VekaElement,
    #[doc = " Space around the content of the scroll views inside `element`, inside their edges."]
    pub content_margins: unsafe extern "C" fn(
        element: *mut VekaElement,
        top: f32,
        leading: f32,
        bottom: f32,
        trailing: f32,
    ) -> *mut VekaElement,
    #[doc = " A size taken from the nearest scroll view (the window otherwise): on the axes of `axes`"]
    #[doc = " (`VEKA_SCROLL_HORIZONTAL`, `VEKA_SCROLL_VERTICAL` or both), `span` of `count` equal parts with `spacing`"]
    #[doc = " between them."]
    pub container_relative_frame: unsafe extern "C" fn(
        element: *mut VekaElement,
        axes: u32,
        count: u32,
        span: u32,
        spacing: f32,
    ) -> *mut VekaElement,
    #[doc = " Ties the view at the start of the scroll view `element` to `id` (an integer state): the `veka_id` of"]
    #[doc = " the views of its `veka_scroll_target_layout`. Scrolling changes the state; changing it scrolls there."]
    pub scroll_position:
        unsafe extern "C" fn(element: *mut VekaElement, id: *mut VekaState) -> *mut VekaElement,
    #[doc = " `visible(cx, visible, user)` when at least `threshold` (0 to 1) of `element` comes into its scroll"]
    #[doc = " view, then when it goes below."]
    pub on_scroll_visibility_change: unsafe extern "C" fn(
        element: *mut VekaElement,
        threshold: f32,
        visible: VekaVisibilityFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Changes how `element` is drawn as it enters and leaves its scroll view: `transition(phase, effect,"]
    #[doc = " user)` on each frame it moves. `axis`: 0 the one its scroll view scrolls on, `VEKA_SCROLL_HORIZONTAL` or"]
    #[doc = " `VEKA_SCROLL_VERTICAL`."]
    pub scroll_transition: unsafe extern "C" fn(
        element: *mut VekaElement,
        axis: u32,
        transition: VekaScrollTransitionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " An effect computed from the frame of `element`: `effect(frame, effect, user)` on each frame it moves."]
    #[doc = " The layout does not change."]
    pub visual_effect: unsafe extern "C" fn(
        element: *mut VekaElement,
        effect: VekaVisualEffectFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " An image fetched from `url`: a spinning wheel until it is there, then the image at its size. `scale` is"]
    #[doc = " its pixels to a point (2 for a Retina picture; 0 means 1)."]
    pub async_image: unsafe extern "C" fn(url: *const c_char, scale: f32) -> *mut VekaElement,
    #[doc = " Like `veka_async_image`, with `animation` for its arrival (the image fades in)."]
    pub async_image_animated:
        unsafe extern "C" fn(url: *const c_char, scale: f32, animation: VekaAnimation) -> *mut VekaElement,
    #[doc = " An image fetched from `url` whose phases `content` builds, each time it changes. `animated` uses"]
    #[doc = " `animation` for the arrival (give the image a `veka_transition`). `user` must stay valid while the view"]
    #[doc = " exists."]
    pub async_image_phases: unsafe extern "C" fn(
        url: *const c_char,
        scale: f32,
        animated: bool,
        animation: VekaAnimation,
        content: VekaAsyncImageFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The function that fetches the images of `veka_async_image`, for a host that downloads them itself."]
    #[doc = " NULL: the system downloads them again."]
    pub set_image_fetcher: unsafe extern "C" fn(fetch: VekaImageFetchFn, user: *mut c_void),
    #[doc = " Answers `request` (consumed) with the `len` bytes of a PNG or JPEG image at `data`, from any thread."]
    pub image_request_finish:
        unsafe extern "C" fn(request: *mut VekaImageRequest, data: *const u8, len: usize),
    #[doc = " Answers `request` (consumed) with an error (UTF-8; NULL: \"failed\"), from any thread."]
    pub image_request_fail: unsafe extern "C" fn(request: *mut VekaImageRequest, error: *const c_char),
    #[doc = " The most memory the loaded images may take, in bytes (64 MB at first): beyond, the ones shown the"]
    #[doc = " longest ago are forgotten."]
    pub image_cache_limit: unsafe extern "C" fn(bytes: usize),
    #[doc = " Forgets every loaded image: the views fetch them again."]
    pub image_cache_clear: unsafe extern "C" fn(),
    #[doc = " Forgets the image of `url` (UTF-8): the views that show it fetch it again."]
    pub image_reload: unsafe extern "C" fn(url: *const c_char),
    #[doc = " The tip in the page: nothing while it is not to be shown."]
    pub tip_view: unsafe extern "C" fn(tip: *const VekaTip) -> *mut VekaElement,
    #[doc = " The tip in a popover on `element` (consumed). A click beside it closes it for good."]
    pub popover_tip: unsafe extern "C" fn(element: *mut VekaElement, tip: *const VekaTip) -> *mut VekaElement,
    #[doc = " Counts one more `event`, for the tips that wait for it."]
    pub tip_donate: unsafe extern "C" fn(event: *const c_char),
    #[doc = " The tip `id` is not shown again."]
    pub tip_invalidate: unsafe extern "C" fn(id: *const c_char, reason: VekaTipInvalidationReason),
    #[doc = " At most one new tip per `frequency`."]
    pub tips_frequency: unsafe extern "C" fn(frequency: VekaTipFrequency),
    #[doc = " Forgets every tip and event: each tip is new again."]
    pub tips_reset: unsafe extern "C" fn(),
    #[doc = " Shows every tip, whatever its rules and history."]
    pub tips_show_all_for_testing: unsafe extern "C" fn(),
    #[doc = " The default options: both axes, grid, legend, automatic range."]
    pub marks_chart_options: unsafe extern "C" fn() -> VekaMarksChartOptions,
    #[doc = " A chart of `count` marks (copied), drawn with `options` (NULL: the default)."]
    #[doc = ""]
    #[doc = " # Safety"]
    #[doc = " `marks` points to `count` marks with NULL or valid strings; `options` is NULL or valid, its"]
    #[doc = " `x_selection` NULL or a string state."]
    pub marks_chart: unsafe extern "C" fn(
        marks: *const VekaMark,
        count: usize,
        options: *const VekaMarksChartOptions,
    ) -> *mut VekaElement,
    #[doc = " Changes the color of each pixel of `element` with"]
    #[doc = " `fn effect(position: vec2f, color: vec4f, …) -> vec4f`. Takes `element`."]
    #[doc = ""]
    #[doc = " # Safety"]
    #[doc = " `element` comes from this API and was not consumed; `shader` as in `VekaShader`."]
    pub color_effect:
        unsafe extern "C" fn(element: *mut VekaElement, shader: *const VekaShader) -> *mut VekaElement,
    #[doc = " Moves the pixels of `element` with `fn effect(position: vec2f, …) -> vec2f`, which returns where each"]
    #[doc = " pixel is read from, no farther than `max_x`, `max_y` points. Takes `element`."]
    #[doc = ""]
    #[doc = " # Safety"]
    #[doc = " As `veka_color_effect`."]
    pub distortion_effect: unsafe extern "C" fn(
        element: *mut VekaElement,
        shader: *const VekaShader,
        max_x: f32,
        max_y: f32,
    ) -> *mut VekaElement,
    #[doc = " Like `veka_color_effect`, where the function also reads the view around the pixel with"]
    #[doc = " `layer(position)`, no farther than `max_x`, `max_y` points. Takes `element`."]
    #[doc = ""]
    #[doc = " # Safety"]
    #[doc = " As `veka_color_effect`."]
    pub layer_effect: unsafe extern "C" fn(
        element: *mut VekaElement,
        shader: *const VekaShader,
        max_x: f32,
        max_y: f32,
    ) -> *mut VekaElement,
    #[doc = " A page of Markdown: headings, lists, code blocks with Copy (` ```c tab ` blocks as tabs), tables and"]
    #[doc = " callouts. `veka_on_open_url` around it decides what its links do. Put it in a scroll view."]
    pub markdown_view: unsafe extern "C" fn(markdown: *const c_char) -> *mut VekaElement,
    #[doc = " As `veka_text_editor`, on a text written in Markdown and shown with its styles: bold, italic,"]
    #[doc = " strikethrough and links. ⌘B and ⌘I (Ctrl on Windows) change them, and what is typed is written back"]
    #[doc = " to the state as Markdown."]
    pub rich_text_editor: unsafe extern "C" fn(markdown: *mut VekaState) -> *mut VekaElement,
    #[doc = " The « Format » menu of rich text editors (Bold, Italic, Underline, Strikethrough), to give to"]
    #[doc = " `veka_commands` with the other menus."]
    pub format_menu: unsafe extern "C" fn() -> *mut VekaElement,
    #[doc = " Calls `callback` on an Option click (Alt click on Windows) in a `TextEditor` of `element` (consumed),"]
    #[doc = " with the place clicked as for [`veka_on_cursor_change`], the pointer as the rectangle. The cursor does not"]
    #[doc = " move. `user` must stay valid as long as the view exists."]
    pub on_option_click: unsafe extern "C" fn(
        element: *mut VekaElement,
        callback: VekaCursorFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " The size of the controls of the subtree, as SwiftUI's `.controlSize`: buttons, menus, pickers, steppers"]
    #[doc = " and fields of one size have the same height; a button that holds only an icon is a circle."]
    pub control_size:
        unsafe extern "C" fn(element: *mut VekaElement, size: VekaControlSize) -> *mut VekaElement,
    #[doc = " Out of the control marked `veka_matched_transition_source(…, source_id)`, and back into it."]
    pub transition_zoom: unsafe extern "C" fn(source_id: *const c_char) -> *mut VekaTransition,
    #[doc = " The control a panel comes out of: the panel has `veka_transition_zoom(id)`, grows out of the control when"]
    #[doc = " it enters, and goes back into it when it leaves."]
    pub matched_transition_source:
        unsafe extern "C" fn(element: *mut VekaElement, id: *const c_char) -> *mut VekaElement,
    #[doc = " An ordinary window: `VEKA_WINDOW_LEVEL_NORMAL`, takes the keyboard, in the task switcher, visible, where"]
    #[doc = " the system puts it."]
    pub shell_window_default: unsafe extern "C" fn() -> VekaShellWindow,
    #[doc = " Adds a window opened at launch, as `veka_app_add_window_ex`, with a name and the settings of a dock or a"]
    #[doc = " bar. `veka_set_window_frame`, `veka_hide_window`, `veka_show_window` and `veka_open_window` know it by"]
    #[doc = " `id`. Returns 0, or -1 on error."]
    pub app_add_shell_window: unsafe extern "C" fn(
        app: *mut VekaApp,
        id: *const c_char,
        desc: *const VekaWindowDesc,
        shell: *const VekaShellWindow,
        setup: VekaSetupFn,
        body: VekaBodyFn,
        user: *mut c_void,
    ) -> i32,
    #[doc = " Shows the window named `id` again after `veka_hide_window`, or opens it. Call it in an action. Returns 0,"]
    #[doc = " or -1 on error."]
    pub show_window: unsafe extern "C" fn(id: *const c_char) -> i32,
    #[doc = " Hides the window named `id` without closing it: its views keep their states. Call it in an action."]
    #[doc = " Returns 0, or -1 on error."]
    pub hide_window: unsafe extern "C" fn(id: *const c_char) -> i32,
    #[doc = " Moves and sizes the content of the open window named `id`, in points from the main screen's top-left"]
    #[doc = " corner. Call it in an action. Returns 0, or -1 on error."]
    pub set_window_frame:
        unsafe extern "C" fn(id: *const c_char, x: f32, y: f32, width: f32, height: f32) -> i32,
    #[doc = " Writes the screens of the computer to `out`, the main one first, at most `capacity`, and gives how many"]
    #[doc = " there are. `out` may be NULL to count them. Known once the app exists; a view that calls it is built again"]
    #[doc = " when they change. On the main thread."]
    pub screens: unsafe extern "C" fn(out: *mut VekaScreen, capacity: usize) -> usize,
    #[doc = " Calls `f(user)` when the screens change: one plugged in or unplugged, another resolution or scale, a"]
    #[doc = " taskbar that moves. Read them with `veka_screens`. Returns 0, or -1 on error."]
    pub app_on_screens_change:
        unsafe extern "C" fn(app: *mut VekaApp, f: VekaScreensFn, user: *mut c_void) -> i32,
    #[doc = " As `veka_set_window_frame`, onto the screen whose id is `screen` (`VekaScreen.id`): the frame is in the"]
    #[doc = " coordinates of that screen's rectangle. Returns 0, or -1 if there is no such screen."]
    pub set_window_frame_on: unsafe extern "C" fn(
        id: *const c_char,
        screen: *const c_char,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32,
    #[doc = " The system's handle of the open window named `id`: its `HWND` on Windows, its `NSView*` on macOS. For what"]
    #[doc = " Veka does not do itself: an app bar, a thumbnail of DWM. NULL if it is not open, or off the main thread. The"]
    #[doc = " window stays Veka's: do not destroy it, nor replace its procedure."]
    pub window_native_handle: unsafe extern "C" fn(id: *const c_char) -> *mut c_void,
    #[doc = " The GPU that draws the open window named `id`: the LUID of its adapter on Windows (`HighPart` in the high 32"]
    #[doc = " bits), the `registryID` of its device on macOS. The textures of a live image must come from it. 0 if the"]
    #[doc = " window is not open."]
    pub window_gpu: unsafe extern "C" fn(id: *const c_char) -> u64,
    #[doc = " Makes a live image of `width` x `height` pixels from `count` native textures of that size (one mip level,"]
    #[doc = " one sample, alpha premultiplied). Give two or three, filled in turn, so that none is written while a window"]
    #[doc = " reads it."]
    #[doc = ""]
    #[doc = " Windows: NT handles of shared textures. Direct3D 11: made with `D3D11_RESOURCE_MISC_SHARED |"]
    #[doc = " D3D11_RESOURCE_MISC_SHARED_NTHANDLE` (no keyed mutex), then `IDXGIResource1::CreateSharedHandle`. Direct3D"]
    #[doc = " 12: made with `D3D12_HEAP_FLAG_SHARED` and `D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS`, then"]
    #[doc = " `ID3D12Device::CreateSharedHandle`. Veka keeps its own copies: close your handles when you like. They must"]
    #[doc = " come from the GPU of the window (`veka_window_gpu`). macOS: `id<MTLTexture>` of the system's default"]
    #[doc = " device, retained by Veka."]
    #[doc = ""]
    #[doc = " Nothing is drawn until the first `veka_live_image_show`. NULL on error."]
    pub live_image_new: unsafe extern "C" fn(
        textures: *const u64,
        count: usize,
        width: u32,
        height: u32,
        format: VekaTextureFormat,
    ) -> *mut VekaLiveImage,
    #[doc = " An image view that shows the live image. Same modifiers as other images (`\"resizable\"`, `\"aspectRatio\"`…)."]
    pub image_live: unsafe extern "C" fn(live: *const VekaLiveImage) -> *mut VekaElement,
    #[doc = " Texture number `texture` (from 0) holds a new frame: only the windows that show the image draw again. From"]
    #[doc = " any thread. The GPU must be done writing the texture (wait for your fence, or for a `D3D11_QUERY_EVENT`)."]
    pub live_image_show: unsafe extern "C" fn(live: *const VekaLiveImage, texture: usize),
    #[doc = " Lets the textures go; the views that still show the image draw nothing. Call it once no thread calls"]
    #[doc = " `veka_live_image_show` for it."]
    pub live_image_free: unsafe extern "C" fn(live: *mut VekaLiveImage),
    #[doc = " Calls `f(user)` on the main thread, soon, from any thread: it may change what the views read, open a"]
    #[doc = " window… `user` must live until then. What is given before the app runs waits for it."]
    pub run_on_main_thread: unsafe extern "C" fn(f: VekaMainThreadFn, user: *mut c_void),
    #[doc = " What a drop can do with the draggable views of `element`, here or in another app: a set of"]
    #[doc = " `VekaDropOperation` (a copy without it). After a move, take the item away in `veka_on_drag_ended`. Put it"]
    #[doc = " after `veka_draggable`."]
    pub drag_operations: unsafe extern "C" fn(element: *mut VekaElement, operations: u32) -> *mut VekaElement,
    #[doc = " `ended(cx, operation, user)` when a drag of a draggable view of `element` is over, in the window or in another"]
    #[doc = " app. After a move, take the item away (a file is already moved: the app that receives it moves it). Put it"]
    #[doc = " after `veka_draggable`."]
    pub on_drag_ended: unsafe extern "C" fn(
        element: *mut VekaElement,
        ended: VekaDragEndedFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " What a drop does on the drop destinations of `element`: the operation asked with the keys held if it is one of"]
    #[doc = " the `count` `operations` and the source allows it, or the first of them that the source allows (a copy"]
    #[doc = " without it). `veka_drop_operation` tells it to the function of the destination. Put it after"]
    #[doc = " `veka_drop_destination`."]
    pub drop_operations: unsafe extern "C" fn(
        element: *mut VekaElement,
        operations: *const VekaDropOperation,
        count: usize,
    ) -> *mut VekaElement,
    #[doc = " As `veka_drop_operations`, chosen for each drag by `choose` (a file manager moves on the same disk and copies to"]
    #[doc = " another one). Put it after `veka_drop_destination`."]
    pub drop_operation_with: unsafe extern "C" fn(
        element: *mut VekaElement,
        choose: VekaDropOperationFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " What the drop does: ask it in the function of `veka_drop_destination`, `veka_drop_hint` or"]
    #[doc = " `veka_on_drop_move`."]
    pub drop_operation: unsafe extern "C" fn() -> VekaDropOperation,
    #[doc = " As `veka_host_external_drag`, with what the source lets a drop do (`allowed`: `VEKA_DROP_OPERATION_COPY`,"]
    #[doc = " `_MOVE` and `_LINK` added) and what the keys held ask for (`requested`, `VEKA_DROP_OPERATION_NONE`: nothing in"]
    #[doc = " particular). Returns what a drop does there (a `VekaDropOperation`: show its cursor), 0 if no view takes it,"]
    #[doc = " -1 on error."]
    pub host_external_drag_operation: unsafe extern "C" fn(
        host: *mut VekaHost,
        phase: VekaExternalDragPhase,
        x: f32,
        y: f32,
        items: *const VekaDragItem,
        count: usize,
        allowed: u32,
        requested: VekaDropOperation,
    ) -> i32,
    #[doc = " Host mode: what a drop can do with the drag that `veka_host_take_drag` gave (`VEKA_DROP_OPERATION_COPY`,"]
    #[doc = " `_MOVE` and `_LINK` added). Tell what became of it with `veka_host_drag_ended`."]
    pub host_drag_operations: unsafe extern "C" fn(host: *mut VekaHost) -> u32,
    #[doc = " Host mode: the drag that `veka_host_take_drag` gave is over. `operation` is what the drop did"]
    #[doc = " (`VEKA_DROP_OPERATION_NONE`: cancelled or refused), told to `veka_on_drag_ended`."]
    pub host_drag_ended: unsafe extern "C" fn(host: *mut VekaHost, operation: VekaDropOperation),
    #[doc = " Gives the picture of what is behind the window of `element` (its root view), so that the glass, the Abstract"]
    #[doc = " Waves and the blurred materials of a transparent window bend it. `picture` is any image (`veka_image_live`,"]
    #[doc = " `veka_image_rgba`, `veka_image_decode`…; taken) and `frame` is where it lies, in points on the screen (the"]
    #[doc = " `x`, `y`, `width` and `height` of a `VekaScreen` for a picture of that whole screen), or in points of the view"]
    #[doc = " in a host. It shows only through a material: elsewhere the window stays transparent. Takes `element` and gives"]
    #[doc = " it back."]
    pub behind_window: unsafe extern "C" fn(
        element: *mut VekaElement,
        picture: *mut VekaElement,
        frame: VekaRect,
    ) -> *mut VekaElement,
    #[doc = " Captures the screen behind the window named `id`, a transparent one, while it shows: its glass, its Abstract"]
    #[doc = " Waves and its blurred materials bend it. Off by default. macOS asks the user for the permission to record the"]
    #[doc = " screen (macOS 12.3 or later). On Windows, nothing is asked, but the window is missing from the screenshots and"]
    #[doc = " from a shared screen. `veka_behind_window` needs none of this, when the app has the picture. Call it in an action"]
    #[doc = " or once the window is open (`veka_on_appear`). Returns 0, or -1 on error."]
    pub capture_behind_window: unsafe extern "C" fn(id: *const c_char, capture: bool) -> i32,
    #[doc = " A material of this `style`, with Veka's settings. Give it to `veka_material` or `veka_material_group`."]
    pub material_new: unsafe extern "C" fn(style: VekaMaterialStyle) -> *mut VekaMaterial,
    #[doc = " A copy of a material, to lay the same one on several views. `material` stays yours."]
    pub material_copy: unsafe extern "C" fn(material: *const VekaMaterial) -> *mut VekaMaterial,
    #[doc = " Frees a material given to no function."]
    pub material_free: unsafe extern "C" fn(material: *mut VekaMaterial),
    #[doc = " Sets one number of `material`. Returns 0, or -1 on an error (`veka_last_error`), as every"]
    #[doc = " `veka_material_set…`."]
    pub material_set:
        unsafe extern "C" fn(material: *mut VekaMaterial, setting: VekaMaterialSetting, value: f32) -> i32,
    #[doc = " The shape of the surface (a rounded rectangle of 16 points otherwise). `corner_radius` only serves"]
    #[doc = " `RoundedRectangle`."]
    pub material_set_shape: unsafe extern "C" fn(
        material: *mut VekaMaterial,
        shape: VekaBackdropShape,
        corner_radius: f32,
    ) -> i32,
    #[doc = " The colors, from a palette. Without one: Veka's, or those of the app's tint where it set one."]
    pub material_set_palette:
        unsafe extern "C" fn(material: *mut VekaMaterial, palette: VekaWavesPalette) -> i32,
    #[doc = " The colors, from a paint (consumed): a gradient (its start, middle and end) or one color (with two"]
    #[doc = " neighbours drawn from it). Wins over the palette."]
    pub material_set_spectrum:
        unsafe extern "C" fn(material: *mut VekaMaterial, spectrum: *mut VekaPaint) -> i32,
    #[doc = " When the surface shows its colors. Every style but `AbstractWaves` starts neutral (`Monochrome`)."]
    pub material_set_chroma:
        unsafe extern "C" fn(material: *mut VekaMaterial, chroma: VekaWavesChroma) -> i32,
    #[doc = " Whether a press dents the surface and sends a pulse through it (true)."]
    pub material_set_interactive: unsafe extern "C" fn(material: *mut VekaMaterial, interactive: bool) -> i32,
    #[doc = " Experimental: pressed, the surface swells and stretches toward the pointer (false)."]
    pub material_set_elastic: unsafe extern "C" fn(material: *mut VekaMaterial, elastic: bool) -> i32,
    #[doc = " Lays `material` behind `element` (both consumed):"]
    #[doc = " `veka_material(view, veka_material_new(VEKA_MATERIAL_STYLE_REGULAR))`."]
    pub material:
        unsafe extern "C" fn(element: *mut VekaElement, material: *mut VekaMaterial) -> *mut VekaElement,
    #[doc = " One surface of `material` for every material and `veka_backdrop_effect` of `element` (both consumed): their shapes fuse"]
    #[doc = " like drops closer than `smoothness` points."]
    pub material_group: unsafe extern "C" fn(
        element: *mut VekaElement,
        smoothness: f32,
        material: *mut VekaMaterial,
    ) -> *mut VekaElement,
    #[doc = " Experimental: in a `veka_material_group`, the views with the same `id` make one shape, even apart. After"]
    #[doc = " `veka_material`. Takes `element` and gives it back."]
    pub material_union:
        unsafe extern "C" fn(element: *mut VekaElement, id: *const c_char) -> *mut VekaElement,
    #[doc = " Experimental: names the shape of a view in a `veka_material_group`. When it appears or disappears during"]
    #[doc = " an animation, its shape grows out of its neighbour and goes back into it. After `veka_material`. Takes"]
    #[doc = " `element` and gives it back."]
    pub material_id: unsafe extern "C" fn(element: *mut VekaElement, id: *const c_char) -> *mut VekaElement,
    #[doc = " Experimental: how the shape of a view in a `veka_material_group` enters and leaves it. After"]
    #[doc = " `veka_material`. Takes `element` and gives it back."]
    pub material_transition: unsafe extern "C" fn(
        element: *mut VekaElement,
        transition: VekaMaterialTransition,
    ) -> *mut VekaElement,
    #[doc = " An empty web page. `profile` names where its cookies and its extensions are kept from one launch to the"]
    #[doc = " next (NULL: the app's own profile); two profiles share nothing. NULL on error."]
    pub web_page_new: unsafe extern "C" fn(profile: *const c_char) -> *mut VekaWebPage,
    #[doc = " An empty web page that forgets everything once closed, without extensions."]
    pub web_page_new_private: unsafe extern "C" fn() -> *mut VekaWebPage,
    #[doc = " Frees a page. It closes once no view shows it. NULL is accepted."]
    pub web_page_free: unsafe extern "C" fn(page: *mut VekaWebPage),
    #[doc = " Opens an address. Without a scheme, it gets `https://`."]
    pub web_page_load: unsafe extern "C" fn(page: *mut VekaWebPage, url: *const c_char),
    #[doc = " Shows a page written by the app."]
    pub web_page_load_html: unsafe extern "C" fn(page: *mut VekaWebPage, html: *const c_char),
    #[doc = " Reloads, stops, goes back or forward."]
    pub web_page_go: unsafe extern "C" fn(page: *mut VekaWebPage, action: VekaWebAction),
    #[doc = " A text of the page (UTF-8), valid until the next call. A view that reads it is drawn again when it changes."]
    pub web_page_text: unsafe extern "C" fn(page: *const VekaWebPage, text: VekaWebText) -> *const c_char,
    #[doc = " Whether the page is loading. A view that reads it is drawn again when it changes."]
    pub web_page_is_loading: unsafe extern "C" fn(page: *const VekaWebPage) -> bool,
    #[doc = " Whether there is a page before this one (`forward`: after it)."]
    pub web_page_can_go: unsafe extern "C" fn(page: *const VekaWebPage, forward: bool) -> bool,
    #[doc = " Runs a script in the page; `done` (or NULL) gets its value, later, on the main thread."]
    pub web_page_call_javascript: unsafe extern "C" fn(
        page: *mut VekaWebPage,
        script: *const c_char,
        done: VekaWebScriptFn,
        user: *mut c_void,
    ),
    #[doc = " Asks `allow` before the page goes to another address: `false` stops it. NULL allows them all."]
    pub web_page_on_navigate:
        unsafe extern "C" fn(page: *mut VekaWebPage, allow: VekaWebNavigateFn, user: *mut c_void),
    #[doc = " Shows a web page. It takes the space it is given. A page shows in one view at a time. The page stays the"]
    #[doc = " app's."]
    pub web_view: unsafe extern "C" fn(page: *const VekaWebPage) -> *mut VekaElement,
    #[doc = " Shows a web page under a bar: Back, Forward, Reload, the address, and the extensions of its profile"]
    #[doc = " (`extensions`: shows their button). `search` is where the words typed in the bar are searched, an address"]
    #[doc = " with `%s` in their place (NULL: the one of Veka)."]
    pub web_browser: unsafe extern "C" fn(
        page: *const VekaWebPage,
        search: *const c_char,
        extensions: bool,
    ) -> *mut VekaElement,
    #[doc = " Installs a browser extension in a profile (NULL: the app's own): a folder, its `manifest.json`, a `.zip`, a"]
    #[doc = " `.crx` or a `.xpi`. Veka copies it, in the background."]
    pub web_extension_add: unsafe extern "C" fn(profile: *const c_char, path: *const c_char),
    #[doc = " Turns an extension on or off."]
    pub web_extension_enable: unsafe extern "C" fn(profile: *const c_char, id: *const c_char, enabled: bool),
    #[doc = " Removes an extension, and Veka's copy of it."]
    pub web_extension_remove: unsafe extern "C" fn(profile: *const c_char, id: *const c_char),
    #[doc = " Calls `each` with every extension of a profile, now. A view that calls it is drawn again when they change."]
    pub web_extensions:
        unsafe extern "C" fn(profile: *const c_char, each: VekaWebExtensionFn, user: *mut c_void),
    #[doc = " Forgets the cookies, the storage and the cache of a profile (NULL: the app's own). Its extensions stay."]
    pub web_clear_data: unsafe extern "C" fn(profile: *const c_char),
    #[doc = " A backdrop shader without its source: no blur, a reach of 32, a rectangle, 15% of tint."]
    pub backdrop_shader_default: unsafe extern "C" fn() -> VekaBackdropShader,
    #[doc = " Draws a surface behind `element` (consumed) with a WGSL function that reads what is there. `tint` (consumed)"]
    #[doc = " may be NULL: the window background. In a `veka_backdrop_effect_group`, the element only gives its shape to"]
    #[doc = " the group. Without transparency, the shape is filled with the tint."]
    pub backdrop_effect: unsafe extern "C" fn(
        element: *mut VekaElement,
        effect: *const VekaBackdropShader,
        tint: *mut VekaPaint,
    ) -> *mut VekaElement,
    #[doc = " A single surface for all the `veka_backdrop_effect` of `element` (consumed): their shapes merge like drops"]
    #[doc = " within `smoothness` points. `effect` and `tint` (consumed, may be NULL) draw it."]
    pub backdrop_effect_group: unsafe extern "C" fn(
        element: *mut VekaElement,
        smoothness: f32,
        effect: *const VekaBackdropShader,
        tint: *mut VekaPaint,
    ) -> *mut VekaElement,
    #[doc = " The video at `url` (UTF-8): a path, `file://`, `http://` or `https://`. It opens when a view shows it, or when"]
    #[doc = " it plays. Keep it as long as the view: made in a body, it would start again at each evaluation."]
    pub video_new: unsafe extern "C" fn(url: *const c_char) -> *mut VekaVideo,
    pub video_free: unsafe extern "C" fn(video: *mut VekaVideo),
    #[doc = " The video with its controls. Dragging looks around a VR one, the wheel or a pinch zooms."]
    pub video_player: unsafe extern "C" fn(video: *const VekaVideo) -> *mut VekaElement,
    #[doc = " The picture of the video alone, to make one's own player."]
    pub video_view: unsafe extern "C" fn(video: *const VekaVideo) -> *mut VekaElement,
    #[doc = " Plays, from the start again once it reached its end."]
    pub video_play: unsafe extern "C" fn(video: *mut VekaVideo),
    pub video_pause: unsafe extern "C" fn(video: *mut VekaVideo),
    #[doc = " Opens it again after a failure."]
    pub video_reload: unsafe extern "C" fn(video: *mut VekaVideo),
    #[doc = " Whether it plays. A body that reads it, or any other value of the video, is evaluated again when it changes."]
    pub video_is_playing: unsafe extern "C" fn(video: *const VekaVideo) -> bool,
    pub video_status: unsafe extern "C" fn(video: *const VekaVideo) -> VekaVideoStatus,
    #[doc = " Where it is, in seconds."]
    pub video_time: unsafe extern "C" fn(video: *const VekaVideo) -> f64,
    #[doc = " How long it lasts, in seconds; 0 when it is not known (it loads, or it is a live stream)."]
    pub video_duration: unsafe extern "C" fn(video: *const VekaVideo) -> f64,
    #[doc = " Goes to `seconds`, within its length."]
    pub video_seek: unsafe extern "C" fn(video: *mut VekaVideo, seconds: f64),
    #[doc = " From 0 to 1."]
    pub video_volume: unsafe extern "C" fn(video: *const VekaVideo) -> f64,
    pub video_set_volume: unsafe extern "C" fn(video: *mut VekaVideo, volume: f64),
    pub video_set_muted: unsafe extern "C" fn(video: *mut VekaVideo, muted: bool),
    #[doc = " Its speed, from 0.25 to 4; 1 is normal."]
    pub video_set_rate: unsafe extern "C" fn(video: *mut VekaVideo, rate: f64),
    #[doc = " Starts again at its end."]
    pub video_set_loops: unsafe extern "C" fn(video: *mut VekaVideo, loops: bool),
    #[doc = " How its frames are read, when its name does not say it."]
    pub video_set_mode:
        unsafe extern "C" fn(video: *mut VekaVideo, projection: VekaVideoProjection, stereo: VekaVideoStereo),
    #[doc = " Looks elsewhere in a VR video: `yaw` to the right and `pitch` up, in degrees. `zoom`: 1 is the usual angle. In a"]
    #[doc = " flat one, only `zoom` counts. 0, 0, 1 looks straight ahead again."]
    pub video_look: unsafe extern "C" fn(video: *mut VekaVideo, yaw: f32, pitch: f32, zoom: f32),
    #[doc = " Adds subtitles to those found beside the file: their name in the menu, and the text of a `.srt` or `.vtt`."]
    pub video_add_subtitles:
        unsafe extern "C" fn(video: *mut VekaVideo, name: *const c_char, text: *const c_char),
    #[doc = " The subtitles shown, by their place among those of the video; -1: none."]
    pub video_show_subtitles: unsafe extern "C" fn(video: *mut VekaVideo, index: i32),
    #[doc = " Calls `f` each time the video reaches its end and stops there, instead of the one given before. NULL: nothing."]
    #[doc = " `user` must stay valid as long as the video."]
    pub video_on_ended: unsafe extern "C" fn(
        video: *mut VekaVideo,
        f: Option<unsafe extern "C" fn(user: *mut c_void)>,
        user: *mut c_void,
    ),
    #[doc = " Calls `callback` when `key` is pressed with `modifiers` (`VEKA_MODIFIER_*`), even while another app has the"]
    #[doc = " keyboard, as long as this view is in an open window."]
    pub on_global_shortcut: unsafe extern "C" fn(
        element: *mut VekaElement,
        key: *const c_char,
        modifiers: u32,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> *mut VekaElement,
    #[doc = " Takes `key` with `modifiers` (`VEKA_MODIFIER_*`) in every app: `callback` is called even while another app"]
    #[doc = " has the keyboard. Returns its number for `veka_global_shortcut_unregister`, or 0 on error (another app has"]
    #[doc = " this shortcut: see `veka_last_error`). For a shortcut that lives with a view: `veka_on_global_shortcut`."]
    pub global_shortcut_register: unsafe extern "C" fn(
        key: *const c_char,
        modifiers: u32,
        callback: VekaActionFn,
        user: *mut c_void,
    ) -> u32,
    #[doc = " Gives back a shortcut of `veka_global_shortcut_register` (0: nothing to do)."]
    pub global_shortcut_unregister: unsafe extern "C" fn(shortcut: u32),
    #[doc = " Whether the app opens when the user logs in: `VEKA_LOGIN_*`."]
    pub launch_at_login: unsafe extern "C" fn() -> i32,
    #[doc = " Opens the app when the user logs in, or no longer. Only do it when the user asks. Returns 0, or -1 on error"]
    #[doc = " (an app not packaged on macOS, or turned off by the user in the settings of the system)."]
    pub set_launch_at_login: unsafe extern "C" fn(on: bool) -> i32,
    #[doc = " A number or a short text on the icon of the app, in the Dock or the taskbar. `\"0\"`, `\"\"` or NULL removes it."]
    pub app_icon_set_badge: unsafe extern "C" fn(label: *const c_char),
    #[doc = " The progress on the icon of the app, in the Dock or the taskbar: `state` is a `VEKA_APP_PROGRESS_*`, and"]
    #[doc = " `value` goes from 0 to 1."]
    pub app_icon_set_progress: unsafe extern "C" fn(state: u32, value: f32),
    #[doc = " Reads the secret `key` of the app (a password, a token), decrypted by the system: `value` receives it, or"]
    #[doc = " NULL when there is none. It is valid until the next call of `veka_secret_get`. Returns 0, or -1 on error."]
    pub secret_get: unsafe extern "C" fn(key: *const c_char, value: *mut *const c_char) -> i32,
    #[doc = " Keeps `value` under `key`, encrypted by the system for this user: the Keychain on macOS, DPAPI on Windows."]
    #[doc = " NULL removes it. Returns 0, or -1 on error."]
    pub secret_set: unsafe extern "C" fn(key: *const c_char, value: *const c_char) -> i32,
}
