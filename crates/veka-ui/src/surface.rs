//! `Surface`: a Veka interface without a window. The host (native app, game engine…) gives it a size and
//! events, and asks it for a draw list when it needs one.

use std::rc::Rc;

use veka_foundation::{
    Color, ColorScheme, Point, Rect, RegionKind, Size, WindowAction, WindowInfo, WindowRegion,
};
use veka_graphics::{DrawCommand, DrawList, Shape};
use veka_text::TextSystem;

use crate::element::{Element, View};
use crate::env::Environment;
use crate::primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TextInput,
};
use crate::state;
use crate::tree::{self, NodeId, Tree, marks};

#[path = "surface_gestures.rs"]
mod gestures;

#[path = "surface_drag.rs"]
mod drag;

#[path = "surface_access.rs"]
mod access;

#[path = "surface_outside.rs"]
mod outside;
pub use drag::ExternalDrag;
pub use outside::Outside;

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
}

/// An input event sent by the host. Positions in logical points, from the top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    PointerMoved {
        position: Point,
    },
    PointerDown {
        position: Point,
        button: PointerButton,
    },
    PointerUp {
        position: Point,
        button: PointerButton,
    },
    /// The pointer left the window.
    PointerLeft,
    /// The modifier keys held changed (the host sends it before a click).
    Modifiers(veka_foundation::Modifiers),
    /// A key pressed or released (step 9).
    Key {
        key: veka_foundation::Key,
        modifiers: veka_foundation::Modifiers,
        pressed: bool,
        repeat: bool,
    },
    /// A typed character (after the dead keys).
    Char(char),
    /// The wheel or the trackpad (step 10). `delta` in points, positive `y` toward the bottom of the content.
    Scroll {
        position: Point,
        delta: veka_foundation::Vector,
        phase: veka_foundation::ScrollPhase,
    },
    /// A pinch on the trackpad (or ⌃ + wheel): `delta` is the change of scale (0.1: 10 % bigger).
    Magnify {
        position: Point,
        delta: f32,
        phase: veka_foundation::ScrollPhase,
    },
    /// Two fingers turning on the trackpad: `delta` in degrees, clockwise.
    Rotate {
        position: Point,
        delta: f32,
        phase: veka_foundation::ScrollPhase,
    },
}

/// How long after a frame a host asks for the next one, for waves at rest. The display shows it at its next refresh:
/// 30 to 48 pictures a second. The time falls well before a refresh at 60, 75, 120 and 144 Hz, since a request a
/// little late waits for the one after, and the pictures would not be evenly spaced.
pub const FLOW_STEP: std::time::Duration = std::time::Duration::from_millis(18);

/// How often a drifting ambient background is painted again: its points move a few pixels a second
/// at most, so ten pictures a second show the same drift as sixty, for a sixth of the work.
pub const DRIFT_STEP: std::time::Duration = std::time::Duration::from_millis(100);

/// Root: fills the window, paints the background, centers the content.
struct Root;

impl Primitive for Root {
    fn name(&self) -> &'static str {
        "root"
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        Size::new(p.width.unwrap_or(0.0), p.height.unwrap_or(0.0))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            let s = cx.measure(c, Proposal::exact(rect.size));
            cx.place(
                c,
                rect.centered(Size::new(s.width.min(rect.width()), s.height.min(rect.height()))),
            );
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let bg = cx.env().resolve(&cx.env().background);
        cx.list().fill(Shape::Rectangle, rect, bg);
        // As SwiftUI: the content is drawn above the background of the window, which is not part of it. A
        // blend mode mixes with all that the interface drew behind the view, but not with the background of
        // the window: if there is one, the content goes in a transparent layer, then laid normally on the
        // background.
        let start = cx.list().commands.len();
        cx.paint_children();
        let list = cx.list();
        // The hole of a web page erases the background too; a blend in a group stays in it.
        let holes = crate::views::web_holes(&list.commands[start..]);
        let (mut depth, mut blending) = (0, 0);
        for c in &list.commands[start..] {
            match c {
                DrawCommand::PushGroup { blend, .. } => {
                    blending += usize::from(depth == 0 && *blend != veka_graphics::BlendMode::Normal);
                    depth += 1;
                }
                DrawCommand::PushShader { .. } => depth += 1,
                DrawCommand::PopGroup => depth -= 1,
                _ => {}
            }
        }
        let blends = blending
            > holes
                .iter()
                .filter(|c| matches!(c, DrawCommand::PopGroup))
                .count();
        if blends {
            let mut under = holes;
            under.push(DrawCommand::PushGroup {
                blend: veka_graphics::BlendMode::Normal,
                opacity: 1.0,
            });
            list.commands.splice(start..start, under);
            list.push(DrawCommand::PopGroup);
        }
    }
}

/// A Veka interface: view tree + layout + drawing + events.
pub struct Surface {
    id: u32,
    pub(crate) tree: Tree,
    pub(crate) root: NodeId,
    text: TextSystem,
    env: Rc<Environment>,
    size: Size,
    scale: f32,
    list: DrawList,
    needs_layout: bool,
    /// True once a layout has given every node its rectangle: pointer moves can then hit-test the
    /// geometry of the last frame instead of rebuilding the tree in the event.
    laid_out: bool,
    /// The fonts of the app this surface's text system has taken.
    fonts_applied: crate::fonts::Applied,
    needs_paint: bool,
    /// The time (seconds) of the last paint: a drifting ambient background is painted again after
    /// [`DRIFT_STEP`].
    painted_at: f64,
    /// The time (seconds) of the last frame, for waves at rest ([`FLOW_STEP`]).
    drawn_at: f64,
    /// What the screen reader says now ([`crate::announce`]), since when, and how many were said before.
    pub(crate) announced: (Vec<crate::access::Announcement>, f64, u64),
    hovered: Option<NodeId>,
    captured: Option<NodeId>,
    regions: Vec<WindowRegion>,
    regions_changed: bool,
    /// The time of the last frame, in seconds (given by the host, see `frame_at`).
    now: f64,
    /// The modifier keys held (read at the last keyboard events).
    modifiers: veka_foundation::Modifiers,
    /// The mouse button of the press in progress.
    button: PointerButton,
    /// The `.on_animation_end` views whose subtree was animating at the previous frame.
    animating_watchers: Vec<NodeId>,
    /// The `.on_appear` views that already appeared, and the last fingerprint of the `.on_change` views.
    appeared: std::collections::HashSet<NodeId>,
    /// A `.focused` state asks for a view that cannot take the focus yet (see `apply_focus_requests`).
    focus_waiting: bool,
    /// The open sheets that took the keyboard, the last one in front, each with the view that had it before.
    modals: Vec<(NodeId, Option<NodeId>)>,
    change_keys: std::collections::HashMap<NodeId, u64>,
    /// True once the host gave the time (`frame_at`): before that, timelines do not advance.
    clock: bool,
    /// The pointer, if it is in the window (the light of the `interactive` glasses).
    pointer: Option<Point>,
    /// See [`Surface::outside`].
    outside: Vec<Outside>,
    /// See [`Surface::set_behind_window`].
    screen_behind: Option<(veka_graphics::Image, Rect)>,
    /// The materials' shared wave field: clock, press and pulse.
    waves: crate::waves_field::FieldDriver,
    /// Actions of a focus change (end of editing), run when nothing is borrowed.
    deferred_actions: Vec<crate::Action>,
    /// The system's mode, and the one that the views ask for the window (`.preferred_color_scheme`).
    system_scheme: ColorScheme,
    preferred_scheme: Option<ColorScheme>,
    preferred_changed: bool,
    /// The actions of the lines of the last `menu_bar`.
    menu_actions: Vec<crate::views::MenuAction>,
    /// The commands of the system for the host (`take_app_commands`).
    app_commands: Vec<veka_foundation::menu::StandardCommand>,
    /// The views that move by themselves (scrolling, momentum): they receive `tick` at each frame.
    moving: Vec<NodeId>,
    /// The view that receives the current scroll gesture, and the time of its last event.
    scroll_latch: Option<(NodeId, f64)>,
    /// The focus just changed: the scrolling views bring it into view.
    reveal_focus: bool,
    /// A node that asks to be shown ([`EventResult::reveal`]: the cursor of a `TextEditor`).
    reveal_cursor: Option<NodeId>,
    /// Host mode: the last rectangle given to each `host_passthrough` zone.
    zone_rects: std::collections::HashMap<NodeId, Rect>,
    /// Gestures, hover, geometry changes.
    gestures: gestures::Gestures,
    /// The gesture that recognized the press during the last event ([`EventResult::claim`]).
    claimed_by: Option<NodeId>,
    /// The drag in progress, and one that left the window for the platform to carry on.
    drag: Option<drag::DragSession>,
    /// A right press whose context menu opens on release, if the pointer stays put: where, and the view.
    context_press: Option<(Point, NodeId)>,
    external_out: Option<crate::views::Payload>,
    /// What a drop can do with it, and who learns what it did.
    external_operations: veka_foundation::DropOperations,
    external_ended: Option<crate::views::DragEndedFn>,
    /// The tooltip.
    help: drag::Help,
}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Surface")
            .field("id", &self.id)
            .field("size", &self.size)
            .finish()
    }
}

/// The views that hold others: a drop on an empty one goes inside it.
const CONTAINERS: &[&str] = &[
    "VStack",
    "HStack",
    "ZStack",
    "LazyVStack",
    "LazyHStack",
    "List",
    "Form",
    "Section",
    "Group",
    "GroupBox",
    "Panel",
    "PanelHeader",
    "ScrollView",
    "Grid",
    "LazyVGrid",
    "LazyHGrid",
    "NavigationStack",
];

/// Who takes the pointer: a view of Veka, or what shows through a zone of the host or a web page.
#[derive(PartialEq)]
enum Hit {
    Taken,
    Pass(NodeId),
    None,
}

fn walk(tree: &Tree, id: NodeId, p: Point) -> Hit {
    if !tree.reaches(id, p) {
        return Hit::None;
    }
    let node = &tree.nodes[id];
    if node.prim.clips_hits() && !node.rect.contains(p) {
        return Hit::None;
    }
    if node.prim.hits_before_children(node.state.as_ref(), node.rect, p) {
        return Hit::Taken;
    }
    if node.prim.hit_children() {
        for c in tree.live_children_top_first(id) {
            match walk(tree, c, p) {
                Hit::None => {}
                other => return other,
            }
        }
    }
    if node.prim.passes_pointer_to_host() && node.rect.contains(p) {
        return Hit::Pass(id);
    }
    if node.prim.hit_shape().is_some_and(|s| s.contains(&node.rect, p))
        || (node.prim.covers_pointer() && node.rect.contains(p))
    {
        return Hit::Taken;
    }
    Hit::None
}
/// A web page that shows in a window ([`Surface::web_pages`]).
#[derive(Clone, Debug, PartialEq)]
pub struct WebPlace {
    pub page: crate::web::WebPage,
    /// Where, in points of the window.
    pub rect: Rect,
    /// A material is over it, which bends its picture ([`WebPageInfo::picture`](crate::web::WebPageInfo::picture)).
    pub covered: bool,
}

impl Surface {
    /// The web pages the window shows, the front one last.
    pub fn web_pages(&self) -> Vec<WebPlace> {
        let mut out: Vec<WebPlace> = Vec::new();
        for id in self.tree.marked(self.root, marks::HOST) {
            let any = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            let Some(w) = any.downcast_ref::<crate::views::WebViewPrim>() else {
                continue;
            };
            let rect = self.tree.window_rect(id);
            let shown = rect.width() >= 1.0 && rect.height() >= 1.0 && !self.in_closed_layer(id);
            if shown && !out.iter().any(|o| o.page == w.page) {
                out.push(WebPlace {
                    page: w.page.clone(),
                    rect,
                    covered: crate::views::web_covered(&self.list.commands, rect),
                });
            }
        }
        out
    }

    /// The web page that takes the pointer at `p`: none when a view of Veka is over it, or while a menu or a
    /// sheet without a page there is open.
    pub fn web_page_at(&self, p: Point) -> Option<crate::web::WebPage> {
        if !self.laid_out {
            return None;
        }
        let page = |hit| match hit {
            Hit::Pass(id) => {
                let any = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
                any.downcast_ref::<crate::views::WebViewPrim>()
                    .filter(|w| w.ready)
                    .map(|w| w.page.clone())
            }
            _ => None,
        };
        let overlays = self.open_overlays();
        for &o in overlays.iter().rev() {
            match walk(&self.tree, o, p) {
                Hit::None => {}
                hit => return page(hit),
            }
        }
        if overlays.is_empty() {
            page(walk(&self.tree, self.root, p))
        } else {
            None
        }
    }

    /// A web page took the keyboard: no view of Veka has it.
    pub fn leave_focus(&mut self) {
        self.set_focus(None);
    }

    /// The keys of the `.keyboard_shortcut` that answer now.
    pub fn shortcuts(&self) -> Vec<(veka_foundation::Key, veka_foundation::Modifiers)> {
        self.tree
            .marked(self.root, marks::SHORTCUT)
            .into_iter()
            .filter(|&n| {
                !self.tree.nodes[n].env.disabled && !self.in_closed_presentation(n) && !self.behind_modal(n)
            })
            .filter_map(|n| self.tree.nodes[n].prim.keyboard_shortcut())
            .collect()
    }
}

impl Surface {
    /// With the default fonts.
    pub fn new(root: impl View) -> Self {
        Self::with_text_system(root, TextSystem::new())
    }

    pub fn with_text_system(root: impl View, text: TextSystem) -> Self {
        let id = state::new_surface_id();
        let mut tree = Tree::new(id);
        let root = tree.insert(Element::new(Root, vec![root.into_element()]), None);
        Self {
            id,
            tree,
            root,
            text,
            env: Rc::new(Environment::default()),
            size: Size::ZERO,
            scale: 1.0,
            list: DrawList::new(),
            needs_layout: true,
            laid_out: false,
            fonts_applied: Default::default(),
            needs_paint: true,
            painted_at: f64::NEG_INFINITY,
            drawn_at: f64::NEG_INFINITY,
            announced: (Vec::new(), 0.0, 0),
            hovered: None,
            outside: Vec::new(),
            screen_behind: None,
            regions: Vec::new(),
            regions_changed: false,
            now: 0.0,
            animating_watchers: Vec::new(),
            appeared: Default::default(),
            focus_waiting: false,
            modals: Vec::new(),
            change_keys: Default::default(),
            clock: false,
            pointer: None,
            captured: None,
            waves: Default::default(),
            deferred_actions: Vec::new(),
            system_scheme: ColorScheme::default(),
            preferred_scheme: None,
            preferred_changed: false,
            menu_actions: Vec::new(),
            app_commands: Vec::new(),
            moving: Vec::new(),
            scroll_latch: None,
            reveal_focus: false,
            reveal_cursor: None,
            zone_rects: Default::default(),
            gestures: Default::default(),
            claimed_by: None,
            drag: None,
            context_press: None,
            external_out: None,
            external_operations: Default::default(),
            external_ended: None,
            help: Default::default(),
            modifiers: veka_foundation::Modifiers::NONE,
            button: PointerButton::Primary,
        }
    }

    /// The platform's time, for an event that depends on it (the speed of a scroll). No effect if it is older
    /// than the last frame.
    pub fn set_now(&mut self, now: veka_foundation::Instant) {
        self.now = veka_anima::seconds(now).max(self.now);
        self.clock = true;
    }

    /// Called when a state changes outside an event (so that the host asks for a frame).
    pub fn set_waker(&mut self, waker: impl Fn() + 'static) {
        state::set_waker(self.id, Some(Rc::new(waker)));
    }

    pub fn environment(&self) -> &Environment {
        &self.env
    }

    pub fn set_environment(&mut self, env: Environment) {
        let window = self.env.window;
        let reduce_motion = self.env.reduce_motion;
        let reduce_transparency = self.env.reduce_transparency;
        let backdrop_quality = self.env.backdrop_quality;
        self.env = Rc::new(Environment {
            window,
            reduce_motion,
            reduce_transparency,
            backdrop_quality,
            ..env
        });
        self.needs_layout = true;
    }

    /// The state of the window (maximized, active…), read by the views in `Environment::window`.
    pub fn set_window_info(&mut self, info: WindowInfo) {
        if self.env.window != info {
            self.env = Rc::new(Environment {
                window: info,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    /// Where the window's content is on the screen, in points: what places the picture of `.behind_window`.
    /// True when the window must be drawn again.
    pub fn set_window_origin(&mut self, origin: Point) -> bool {
        if self.list.origin == origin {
            return false;
        }
        self.list.origin = origin;
        let seen = self.list.behind.is_some();
        self.needs_paint |= seen;
        seen
    }

    /// The picture of what is behind the window and where it lies on the screen, when the host has one of its
    /// own (a capture of the screen). The one a view gives with `.behind_window` wins. True when the window must
    /// be drawn again.
    pub fn set_behind_window(&mut self, behind: Option<(veka_graphics::Image, Rect)>) -> bool {
        if self.screen_behind == behind {
            return false;
        }
        self.screen_behind = behind;
        self.needs_paint = true;
        true
    }

    /// The light or dark mode of the system and its accent color, given by the host.
    pub fn set_system_appearance(&mut self, scheme: ColorScheme, accent: Option<Color>) {
        self.system_scheme = scheme;
        let scheme = self.preferred_scheme.unwrap_or(scheme);
        if self.env.color_scheme != scheme || self.env.system_accent != accent {
            self.env = Rc::new(Environment {
                color_scheme: scheme,
                system_accent: accent,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    /// The "Reduce motion" setting of the system, given by the host.
    pub fn set_reduce_motion(&mut self, reduce: bool) {
        if self.env.reduce_motion != reduce {
            self.env = Rc::new(Environment {
                reduce_motion: reduce,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    /// The system's "Reduce transparency" setting, given by the host.
    pub fn set_reduce_transparency(&mut self, reduce: bool) {
        if self.env.reduce_transparency != reduce {
            self.env = Rc::new(Environment {
                reduce_transparency: reduce,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    /// The settings « Increase contrast » and « Differentiate without color » of the system, given by the
    /// host (`Environment::increase_contrast`, `Environment::differentiate_without_color`).
    /// The locale of the system: translations, formats, and the direction of the views (right to left for
    /// Arabic or Hebrew). Views evaluated after this are built again with it.
    pub fn set_locale(&mut self, locale: crate::Locale) {
        if self.env.locale != locale {
            crate::locale::set_system_locale(locale.clone());
            self.env = Rc::new(Environment {
                layout_direction: locale.layout_direction(),
                locale,
                ..(*self.env).clone()
            });
            state::mark_surface_dirty(self.id);
            self.refresh();
        }
    }

    pub fn set_accessibility_display(&mut self, increase_contrast: bool, differentiate_without_color: bool) {
        if self.env.increase_contrast != increase_contrast
            || self.env.differentiate_without_color != differentiate_without_color
        {
            self.env = Rc::new(Environment {
                increase_contrast,
                differentiate_without_color,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    /// The quality of the background effects.
    pub fn set_backdrop_quality(&mut self, quality: crate::env::BackdropQuality) {
        if self.env.backdrop_quality != quality {
            self.env = Rc::new(Environment {
                backdrop_quality: quality,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    /// How the controls of the window are adapted (see [`crate::ControlTuning`]).
    pub fn set_control_tuning(&mut self, tuning: crate::ControlTuning) {
        if *self.env.control_tuning != tuning {
            self.env = Rc::new(Environment {
                control_tuning: Rc::new(tuning),
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    pub fn window_info(&self) -> WindowInfo {
        self.env.window
    }

    /// The areas of the window (drag, buttons) from the last layout, in points.
    pub fn regions(&self) -> &[WindowRegion] {
        &self.regions
    }

    /// The areas, only if they changed since the last call.
    pub fn take_regions_if_changed(&mut self) -> Option<Vec<WindowRegion>> {
        std::mem::take(&mut self.regions_changed).then(|| self.regions.clone())
    }

    /// The actions on the window asked by the views (window buttons…), to be run by the host. The mode asked
    /// for the window by `.preferred_color_scheme`, if it changed since the last call (`Some(None)`: the
    /// system's again). The host applies it to the title bar.
    pub fn take_preferred_color_scheme_if_changed(&mut self) -> Option<Option<ColorScheme>> {
        std::mem::take(&mut self.preferred_changed).then_some(self.preferred_scheme)
    }

    /// The mode asked for the window by `.preferred_color_scheme` (`None`: the system's).
    pub fn preferred_color_scheme(&self) -> Option<ColorScheme> {
        self.preferred_scheme
    }

    pub fn take_window_actions(&mut self) -> Vec<WindowAction> {
        crate::window::take_actions()
    }

    /// `true` if a view asked to close the window without confirmation (`dismiss_window`).
    pub fn take_force_close(&mut self) -> bool {
        crate::window::take_force_close()
    }

    /// The user asks to close (cross, ⌘W, ⌘Q…). If a view has `.on_close_request`, its callback is called and
    /// `true` is returned: the window stays open, and `dismiss_window` will close it. Otherwise `false`: the
    /// host closes it.
    pub fn request_close(&mut self) -> bool {
        use crate::views::OnCloseRequestPrim;
        let action = self.live_nodes(self.root).into_iter().find_map(|id| {
            let any = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            any.downcast_ref::<OnCloseRequestPrim>().map(|w| w.action.clone())
        });
        match action {
            Some(a) => {
                a.call();
                true
            }
            None => false,
        }
    }

    /// Size in logical points and display scale (2.0 on a Retina screen, 1.5 at 150 %…).
    pub fn resize(&mut self, size: Size, scale: f32) {
        if size != self.size || scale != self.scale {
            self.size = size;
            self.scale = scale;
            self.tree.scale = scale;
            self.tree.layout_all |= scale != self.scale;
            self.needs_layout = true;
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// True if a new frame is needed. False at rest: the host draws nothing.
    pub fn needs_frame(&self) -> bool {
        self.list.waves.flowing || self.needs_frame_now()
    }

    /// [`needs_frame`](Self::needs_frame) for a host that also waits for
    /// [`next_frame_delay`](Self::next_frame_delay): waves that only flow at rest do not count.
    pub fn needs_frame_now(&self) -> bool {
        self.needs_layout
            || self.needs_paint
            || state::has_dirty(self.id)
            || !self.deferred_actions.is_empty()
            || crate::image_loading::has_image_arrivals()
            || self.moves()
            || crate::views::has_scroll_requests()
            || self.reveal_cursor.is_some()
            || (self.env.window.active && crate::access::announcing())
    }

    /// When [`needs_frame_now`](Self::needs_frame_now) is false but something moves slowly (waves at rest, the
    /// ambient background): how long the host can wait before the next frame, from `now`. The host sets a timer
    /// instead of drawing every frame; `None`: nothing to draw until an event.
    pub fn next_frame_delay(&self, now: veka_foundation::Instant) -> Option<std::time::Duration> {
        let now = veka_anima::seconds(now);
        let left = |step: std::time::Duration, last: f64| {
            step.saturating_sub(std::time::Duration::from_secs_f64((now - last).clamp(0.0, 1.0)))
        };
        let waves = &self.list.waves;
        let flow = waves.flowing.then(|| left(FLOW_STEP, self.drawn_at));
        let drift = waves.drifting.then(|| left(DRIFT_STEP, self.painted_at));
        flow.into_iter().chain(drift).min()
    }

    /// True as long as an animation runs: the host must then draw at each frame.
    pub fn is_animating(&self) -> bool {
        self.list.waves.flowing || self.moves()
    }

    /// Something moves that needs every frame.
    fn moves(&self) -> bool {
        !self.tree.anims.is_empty()
            || crate::timeline::has_playing(self.id, self.env.reduce_motion, self.env.window.active)
            || !self.moving.is_empty()
            || self.list.waves.animated
            || self.list.waves.time < self.list.waves.settling_until
            || (self.has_materials() && self.waves.active(self.now))
            || self.help_pending()
    }

    fn has_materials(&self) -> bool {
        let apart = self.outside.iter().flat_map(|o| &o.draw_list().commands);
        self.list.commands.iter().chain(apart).any(|c| {
            matches!(
                c,
                veka_graphics::DrawCommand::Backdrop {
                    effect: veka_graphics::BackdropEffect::Material(_),
                    ..
                }
            )
        })
    }

    /// As [`frame`](Self::frame), at the time `now` (the platform's): the animations advance up to it.
    pub fn frame_at(&mut self, now: veka_foundation::Instant) -> &DrawList {
        self.now = veka_anima::seconds(now).max(self.now);
        self.clock = true;
        self.frame()
    }

    /// Total number of nodes created since the start (serves the tests: a node used again is not created
    /// again).
    pub fn nodes_created(&self) -> usize {
        self.tree.created
    }

    /// Evaluates again the views whose state changed, lays out again if needed and produces the draw list.
    /// The animations stay at the time of the last frame (see [`frame_at`](Self::frame_at)).
    pub fn frame(&mut self) -> &DrawList {
        let _active = crate::undo::activate(self.id);
        if crate::fonts::apply(&mut self.text, &mut self.fonts_applied) {
            // New fonts: every text is measured again.
            self.tree.invalidate_text();
            self.needs_layout = true;
        }
        for a in std::mem::take(&mut self.deferred_actions) {
            a.call();
        }
        crate::image_loading::pump_image_loads();
        let now = self.now;
        if self.clock {
            crate::timeline::advance(self.id, now, self.env.reduce_motion, self.env.window.active);
        }
        let ticked = crate::anim::tick(&mut self.tree, now);
        self.needs_paint |= ticked.paint;
        self.needs_layout |= ticked.layout;
        let mut spec = None;
        let mut dirty = state::take_dirty(self.id);
        // The `.focused` states change only with a state or the tree: they are read again only then.
        let mut focus_check = self.needs_layout || !dirty.is_empty();
        loop {
            while !dirty.is_empty() {
                // The highest first: evaluating a parent evaluates its children.
                dirty.sort_by_key(|&n| self.depth(n));
                for n in dirty {
                    if self.tree.nodes.contains_key(n) {
                        self.tree.rebuild(n);
                    }
                }
                self.needs_layout = true;
                spec = spec.or(state::take_transaction(self.id));
                // A view may have changed a state during its evaluation.
                dirty = state::take_dirty(self.id);
            }
            if !std::mem::take(&mut focus_check) || !self.apply_focus_requests() {
                break;
            }
            // The focus changed: the bound states too (only once more).
            dirty = state::take_dirty(self.id);
        }
        let tree_changed = self.needs_layout;
        // Two rounds at most: a `.preferred_color_scheme` that changes builds the environment again.
        for _ in 0..2 {
            if !self.needs_layout {
                break;
            }
            self.tree.resolve_env(self.root, &self.env);
            self.tree.layout_all = false;
            let rect = Rect::from_origin_size(Point::ZERO, self.size);
            tree::measure(
                &mut self.tree,
                &mut self.text,
                self.root,
                Proposal::exact(self.size),
            );
            tree::place(&mut self.tree, &mut self.text, self.root, rect);
            crate::anim::after_layout(&mut self.tree, self.root, spec, now);
            // A `LazyVStack` may have measured new rows: one more round.
            self.needs_layout = std::mem::take(&mut self.tree.relayout);
            self.needs_paint = true;
            self.laid_out = true;
            self.revalidate_pointer();
            self.update_regions();
            self.update_preferred_scheme();
        }
        self.tree.pressed = None;
        if tree_changed {
            self.update_modals();
        }
        // A view of a sheet just opened has no size before the layout: it takes its focus now.
        if tree_changed && std::mem::take(&mut self.focus_waiting) {
            self.apply_focus_requests();
        }
        // Left in the tree for a while: a screen reader reads it after the event.
        if self.env.window.active && crate::access::announcing() {
            let seen = self.announced.2 + self.announced.0.len() as u64;
            self.announced = (crate::access::take_announcements(), now, seen);
        } else if !self.announced.0.is_empty() && now - self.announced.1 > 5.0 {
            self.announced.2 += self.announced.0.len() as u64;
            self.announced.0.clear();
        }
        for id in std::mem::take(&mut self.tree.tick_requests) {
            self.start_moving(id);
        }
        self.scroll_frame(now);
        self.needs_layout |= std::mem::take(&mut self.tree.relayout);
        self.help_tick();
        // The materials' wave field moves on its own: only its values change, the tree is not repainted.
        // Brought to `now` before painting: a surface that gains focus notes the field's time.
        self.drawn_at = self.now;
        self.waves
            .update(&mut self.list.waves, now, self.env.reduces_motion());
        // A frame a little early (the host's timer, rounding) still takes the step.
        if self.list.waves.drifting && self.now - self.painted_at >= DRIFT_STEP.as_secs_f64() - 0.002 {
            self.needs_paint = true;
        }
        if self.needs_paint {
            self.painted_at = self.now;
            self.tree.update_reach(self.root);
            self.tree.view.set(None);
            self.list.clear();
            self.tree.above.borrow_mut().clear();
            tree::paint(&self.tree, &mut self.list, self.root);
            tree::drain_above(&self.tree, &mut self.list);
            // The open layers (menus), over everything.
            let (apart, here): (Vec<_>, Vec<_>) = self
                .open_overlays()
                .into_iter()
                .partition(|&o| self.is_outside(o));
            for o in here {
                tree::paint_overlay(&self.tree, &mut self.list, o);
                tree::drain_above(&self.tree, &mut self.list);
            }
            self.paint_drag();
            self.paint_help();
            if let (None, Some((image, frame))) = (&self.list.behind, &self.screen_behind) {
                self.list.behind = Some(crate::window::behind(image, *frame, self.list.origin));
            }
            let behind = self.list.behind.clone();
            self.paint_outside(apart, behind.as_ref());
            // The materials over a page bend its picture. Without one, they are solid, as over a plain window.
            if self.list.behind.is_none() && !crate::views::web_holes(&self.list.commands).is_empty() {
                let color = self.env.color(&veka_colora::Token::WindowBackground.into());
                let picture = |p: WebPlace| {
                    let image = p.page.untracked_info(|i| i.picture.clone())?;
                    p.covered.then_some((image, p.rect))
                };
                let pictures = self.web_pages().into_iter().filter_map(picture);
                // One picture at most is bent: the largest page under a material.
                let (image, rect) = pictures
                    .max_by(|a, b| (a.1.width() * a.1.height()).total_cmp(&(b.1.width() * b.1.height())))
                    .unwrap_or_else(|| {
                        let window = Rect::from_origin_size(Point::ZERO, self.size);
                        (crate::views::web_backing(color), window)
                    });
                self.list.behind = Some(veka_graphics::Behind {
                    image,
                    rect,
                    around: Some(veka_foundation::Color { a: 1.0, ..color }),
                });
            }
            crate::drift::drop_hidden(&mut self.list, self.size);
            self.needs_paint = false;
        }
        self.list.pointer = self.pointer;
        self.follow_outside();
        for a in self.finished_animations() {
            a.call();
        }
        let mut after = Vec::new();
        after.extend(self.geometry_changes(tree_changed));
        if tree_changed {
            after.extend(self.lifecycle_actions());
            // The views may have moved under a still pointer.
            self.update_hover(&mut after);
        }
        for a in after {
            a.call();
        }
        if tree_changed {
            for call in crate::views::data_flow::preference_changes(&mut self.tree, self.root) {
                call();
            }
            self.notify_zones();
        }
        &self.list
    }

    /// Asks for a new picture although no state changed (a host texture shown by an `Image` changed).
    pub fn invalidate(&mut self) {
        self.needs_paint = true;
    }

    /// Builds the root view again although no state changed: data of the host that the view reads
    /// (outside any `State`) changed, such as a texture made after the view.
    pub fn refresh(&mut self) {
        self.tree.renew();
        for child in self.tree.nodes[self.root].children.clone() {
            self.tree.rebuild(child);
        }
        self.tree.layout_all = true;
        self.needs_layout = true;
    }

    /// Host mode: calls the `host_passthrough` callbacks of the zones whose rectangle changed.
    fn notify_zones(&mut self) {
        use crate::views::HostPassthroughPrim;
        let mut calls = Vec::new();
        let mut present = std::collections::HashSet::new();
        for id in self.tree.marked(self.root, marks::HOST) {
            let any = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            if let Some(z) = any.downcast_ref::<HostPassthroughPrim>() {
                present.insert(id);
                let rect = self.tree.nodes[id].rect;
                if self.zone_rects.insert(id, rect) != Some(rect) {
                    calls.push((z.handler.clone(), rect));
                }
            }
        }
        self.zone_rects.retain(|id, _| present.contains(id));
        for (f, rect) in calls {
            f(rect);
        }
    }

    /// The floating windows the views declare ([`Element::floating_window`]), in the order of the tree.
    /// Two declarations of the same id: the first one.
    pub fn floating_windows(&self) -> Vec<crate::views::FloatingWindow> {
        use crate::views::FloatingWindowPrim;
        let mut out: Vec<crate::views::FloatingWindow> = Vec::new();
        for id in self.tree.marked(self.root, marks::HOST) {
            let any = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            if let Some(w) = any.downcast_ref::<FloatingWindowPrim>()
                && !out.iter().any(|o| o.id == w.id)
            {
                out.push(w.into());
            }
        }
        out
    }

    /// Replaces the root view (a floating window whose declaration was built again): the views that stay
    /// the same keep their states.
    pub fn set_root(&mut self, root: impl View) {
        self.tree.renew();
        self.tree.reconcile_children(self.root, vec![root.into_element()]);
        self.needs_layout = true;
    }

    /// Host mode: does Veka take the pointer at `p`? `true` over a view that reacts or a background (or
    /// while a menu is open); `false` in the void and over a `host_passthrough` zone.
    pub fn pointer_taken(&mut self, p: Point) -> bool {
        if self.needs_layout || state::has_dirty(self.id) {
            self.frame();
        }
        self.pointer_taken_shown(p)
    }

    /// Like [`pointer_taken`](Self::pointer_taken), against the interface of the last frame (what the
    /// user sees): the tree is not rebuilt when a state changed since. For pointer moves, which come
    /// many times per frame; a press or a release should use `pointer_taken`.
    pub fn pointer_taken_shown(&mut self, p: Point) -> bool {
        if !self.laid_out {
            self.frame();
        }
        let overlays = self.open_overlays();
        for &o in overlays.iter().rev() {
            if walk(&self.tree, o, p) == Hit::Taken {
                return true;
            }
        }
        // A menu or sheet is open: a click elsewhere closes it, and the host does not see it.
        !overlays.is_empty() || walk(&self.tree, self.root, p) == Hit::Taken
    }

    /// Host mode: does a Veka view want the keyboard (a view has the focus, or a menu is open)?
    pub fn wants_keyboard(&self) -> bool {
        self.tree.focused.is_some_and(|f| self.tree.nodes.contains_key(f)) || !self.open_overlays().is_empty()
    }

    /// Host mode: does a Veka text field have the focus (the host should send it characters)?
    pub fn wants_text(&self) -> bool {
        self.text_input_area().is_some()
    }

    /// Host mode: does a `keyboard_shortcut` of Veka match this key?
    pub fn shortcut_matches(&self, key: veka_foundation::Key, modifiers: veka_foundation::Modifiers) -> bool {
        self.tree.marked(self.root, marks::SHORTCUT).iter().any(|&n| {
            !self.tree.nodes[n].env.disabled
                && self.tree.nodes[n].prim.keyboard_shortcut() == Some((key, modifiers))
                && !self.in_closed_presentation(n)
                && !self.behind_modal(n)
        })
    }

    /// The cursor the views under the pointer ask for (the arrow by default).
    pub fn cursor(&self) -> veka_foundation::Cursor {
        let Some(p) = self.pointer else {
            return veka_foundation::Cursor::Arrow;
        };
        let hit = self.hit_test(p);
        // `.cursor_at` takes no pointer: it is found under the view hit (a gesture around a canvas), or
        // under the root when no view takes the pointer there.
        let below = hit.or_else(|| self.open_overlays().is_empty().then_some(self.root));
        if let Some(c) = below.and_then(|b| self.cursor_below(b, self.tree.local_point(b, p))) {
            return c;
        }
        let mut at = hit;
        while let Some(id) = at {
            let node = &self.tree.nodes[id];
            let p = self.tree.local_point(id, p);
            if let Some(c) = node.prim.cursor_at(node.state.as_ref(), node.rect, p) {
                return c;
            }
            at = node.parent;
        }
        veka_foundation::Cursor::Arrow
    }

    /// The cursor a `.cursor_at` inside `id` (or `id` itself) asks for at `p`, the deepest one first.
    fn cursor_below(&self, id: NodeId, p: Point) -> Option<veka_foundation::Cursor> {
        if !self.tree.reaches(id, p) {
            return None;
        }
        let node = &self.tree.nodes[id];
        if !node.rect.contains(p) && !self.tree.moves_content(id) {
            return None;
        }
        if node.prim.hit_children() {
            let p = self.tree.content_point(id, p);
            for c in self.tree.live_children_top_first(id) {
                if let Some(cursor) = self.cursor_below(c, p) {
                    return Some(cursor);
                }
            }
        }
        let any = node.prim.as_ref() as &dyn std::any::Any;
        any.downcast_ref::<crate::views::CursorAtPrim>()
            .and_then(|c| crate::primitive::Primitive::cursor_at(c, node.state.as_ref(), node.rect, p))
    }

    /// The `.on_appear` callbacks of the new views and the `.on_change` ones of the values that changed.
    fn lifecycle_actions(&mut self) -> Vec<crate::Action> {
        use crate::views::{OnAppearPrim, OnChangePrim};
        let mut out = Vec::new();
        let mut present = std::collections::HashSet::new();
        for id in self.tree.marked(self.root, marks::LIFE) {
            let any = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            if let Some(w) = any.downcast_ref::<OnAppearPrim>() {
                present.insert(id);
                if self.appeared.insert(id) {
                    out.push(w.action.clone());
                }
            } else if let Some(w) = any.downcast_ref::<OnChangePrim>() {
                present.insert(id);
                match self.change_keys.insert(id, w.key) {
                    Some(old) if old != w.key => out.push(w.action.clone()),
                    _ => {}
                }
            }
        }
        // A view that disappears then comes back has "appeared" again.
        self.appeared.retain(|id| present.contains(id));
        self.change_keys.retain(|id, _| present.contains(id));
        out
    }

    /// The `.on_animation_end` callbacks whose subtree just stopped animating.
    fn finished_animations(&mut self) -> Vec<crate::Action> {
        if self.tree.anims.is_empty() && self.animating_watchers.is_empty() {
            return Vec::new();
        }
        fn animating(tree: &Tree, id: NodeId) -> bool {
            tree.anims.contains_key(&id) || tree.nodes[id].children.iter().any(|&c| animating(tree, c))
        }
        fn visit(
            tree: &Tree,
            id: NodeId,
            now: &mut Vec<NodeId>,
            before: &[NodeId],
            out: &mut Vec<crate::Action>,
        ) {
            if !tree.may_hold(id, marks::ANIMATION_END) {
                return;
            }
            let node = &tree.nodes[id];
            if let Some(w) =
                (node.prim.as_ref() as &dyn std::any::Any).downcast_ref::<crate::views::AnimationEndPrim>()
            {
                if animating(tree, id) {
                    now.push(id);
                } else if before.contains(&id) {
                    out.push(w.action.clone());
                }
            }
            for &c in &node.children {
                visit(tree, c, now, before, out);
            }
        }
        let before = std::mem::take(&mut self.animating_watchers);
        let mut out = Vec::new();
        visit(
            &self.tree,
            self.root,
            &mut self.animating_watchers,
            &before,
            &mut out,
        );
        out
    }

    /// La dernière liste produite par [`frame`](Self::frame).
    /// The size the content takes for `proposal` (`Proposal::IDEAL`: its ideal size), as
    /// SwiftUI's `sizeThatFits`, after a frame: what `ImageRenderer` sizes its image by.
    pub fn size_that_fits(&mut self, proposal: Proposal) -> Size {
        if !self.laid_out {
            self.frame();
        }
        self.tree.resolve_env(self.root, &self.env);
        // The root takes the whole window: its content is measured.
        let children: Vec<_> = self.tree.live_children_iter(self.root).collect();
        let mut size = Size::ZERO;
        for child in children {
            let s = tree::measure(&mut self.tree, &mut self.text, child, proposal);
            size = Size::new(size.width.max(s.width), size.height.max(s.height));
        }
        self.tree.layout_all = true;
        self.needs_layout = true;
        size
    }

    pub fn draw_list(&self) -> &DrawList {
        &self.list
    }

    /// The pointer moved: one more frame only if an effect follows it.
    fn set_pointer(&mut self, p: Option<Point>) {
        if self.pointer == p {
            return;
        }
        self.pointer = p;
        let interactive = self.list.commands.iter().any(|c| {
            matches!(
                c,
                veka_graphics::DrawCommand::Backdrop {
                    effect: veka_graphics::BackdropEffect::Shader(e),
                    ..
                } if e.interactive
            )
        });
        if interactive {
            self.list.pointer = p;
            self.needs_paint = true;
        }
    }

    /// Handles an event. Returns `true` if a new frame is needed.
    pub fn handle(&mut self, event: InputEvent) -> bool {
        let _active = crate::undo::activate(self.id);
        // The changes of one event are one step of the window's history.
        let undo = crate::undo::for_surface(self.id);
        let moved = matches!(event, InputEvent::PointerMoved { .. });
        undo.begin_group("");
        let frame = self.handle_event(event);
        self.run_standard_commands();
        undo.end_group();
        if !moved {
            self.note_edit_focus();
        }
        frame || self.needs_frame()
    }

    /// Names this surface's window for `SceneStorage`: windows with the same id find the same values,
    /// such as a window opened again at the next launch. Without an id, the window is `"main"`.
    pub fn set_scene_id(&mut self, id: &str) {
        crate::storage::set_scene(self.id, Some(id));
        state::mark_surface_dirty(self.id);
    }

    /// The history of Undo and Redo of the window (`Environment::undo_manager()` in its views).
    pub fn undo_manager(&self) -> crate::UndoManager {
        crate::undo::for_surface(self.id)
    }

    /// Notes what has the focus, for the Undo and Redo lines of the Edit menu.
    fn note_edit_focus(&self) {
        let text = self
            .tree
            .focused
            .and_then(|f| self.tree.nodes.get(f))
            .is_some_and(|n| n.prim.accepts_text() && !n.env.disabled);
        let window_undo = self
            .tree
            .marked(self.root, marks::TEXT)
            .into_iter()
            .any(|n| self.tree.nodes[n].env.window_undo);
        crate::undo::set_edit_focus(self.id, crate::undo::EditFocus { text, window_undo });
    }

    fn handle_event(&mut self, event: InputEvent) -> bool {
        // A pointer move (many per frame during a drag) hit-tests the geometry of the last frame, what
        // the user sees: rebuilding the tree in each move made a drag cost one rebuild per event. The
        // frame rebuilds once what the moves changed. A press, a release or a key sees the tree as the
        // last events left it.
        let stale_ok = self.laid_out && matches!(event, InputEvent::PointerMoved { .. });
        if !stale_ok && (self.needs_layout || state::has_dirty(self.id)) {
            self.frame();
        }
        // A view disabled while it had the focus loses it.
        if self
            .tree
            .focused
            .is_some_and(|f| self.tree.nodes.get(f).is_some_and(|n| n.env.disabled))
        {
            self.set_focus(None);
        }
        let mut actions = Vec::new();
        match event {
            InputEvent::PointerMoved { position } | InputEvent::PointerDown { position, .. } => {
                self.set_pointer(Some(position));
            }
            InputEvent::PointerLeft => self.set_pointer(None),
            _ => {}
        }
        match event {
            InputEvent::PointerMoved { position } => {
                if self
                    .context_press
                    .is_some_and(|(p, _)| (position.x - p.x).hypot(position.y - p.y) >= 3.0)
                {
                    self.context_press = None;
                }
                if self.captured.is_some() || !self.gestures.followers.is_empty() {
                    self.follow(position, false, &mut actions);
                    if self.drag.is_some() {
                        self.drag_moved(position, &mut actions);
                    }
                } else {
                    let hit = self.hit_test(position);
                    if hit != self.hovered {
                        if let Some(old) = self.hovered.filter(|o| self.tree.nodes.contains_key(*o)) {
                            self.send(old, PointerEvent::Leave, &mut actions);
                        }
                        self.hovered = hit;
                    }
                    if let Some(h) = hit {
                        self.send(
                            h,
                            PointerEvent::Move {
                                position,
                                inside: true,
                            },
                            &mut actions,
                        );
                    }
                }
            }
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            } => {
                // A click beside an open menu closes it, and goes no further.
                let overlays = self.open_overlays();
                let hit = self.hit_test(position);
                if !overlays.is_empty() && hit.is_none() {
                    for o in overlays.into_iter().rev() {
                        if self.dismiss_disabled(o) {
                            continue;
                        }
                        let parent = self.tree.nodes[o].parent;
                        self.send_message(parent, &crate::primitive::DismissOverlay, &mut actions);
                    }
                    for a in actions {
                        a.call();
                    }
                    return self.needs_frame();
                }
                // ⌥-click (Alt on Windows) uses the previewed app instead of picking.
                if !self.modifiers.contains(veka_foundation::Modifiers::ALT)
                    && self.pick_source(position, &mut actions)
                {
                    for a in actions {
                        a.call();
                    }
                    return self.needs_frame();
                }
                self.waves.press(position, self.now);
                // A click gives the focus to the view under the pointer that can take it, or removes it.
                let target = hit.and_then(|h| self.focusable_ancestor(h));
                // A view that takes the focus itself keeps it if it has it, and gets it later otherwise.
                let target = target
                    .filter(|&t| self.tree.focused == Some(t) || self.tree.nodes[t].prim.focus_on_press());
                // A click on a line of a menu leaves the focus where it is: the command acts on the field
                // that had it, which keeps it (and its Undo).
                if target.is_some() || !hit.is_some_and(|h| self.in_menu(h)) {
                    self.set_focus(target);
                    self.tree.focus_by_pointer = true;
                    self.needs_paint = true;
                }
                self.button = PointerButton::Primary;
                self.press(hit, position, &mut actions);
                // The view that takes the focus also learns of the click when it falls on one of its children
                // (a `List` selects the clicked row).
                if let Some(t) = target
                    && hit != Some(t)
                {
                    self.send(t, PointerEvent::Down { position }, &mut actions);
                }
            }
            InputEvent::PointerDown {
                position,
                button: button @ (PointerButton::Secondary | PointerButton::Middle),
            } => {
                // A right click opens the context menu of the view below; an open menu closes first. A drag
                // gesture that takes this button gets the press first.
                let overlays = self.open_overlays();
                let hit = self.hit_test(position);
                // `.context_menu_on_release`: the menu waits for the release, if the pointer stays put
                // (a drag with this button, an orbit in a viewport, does not open it).
                let deepest = hit
                    .map(|h| self.deepest_in(h, position))
                    .or_else(|| self.deepest_at(position));
                let on_release = button == PointerButton::Secondary
                    && overlays.is_empty()
                    && deepest.is_some_and(|d| self.tree.nodes[d].env.context_on_release);
                self.context_press = if on_release {
                    deepest.map(|d| (position, d))
                } else {
                    None
                };
                if overlays.is_empty() && self.press_button(hit, position, button, &mut actions) {
                    // Taken by a gesture.
                } else if button == PointerButton::Middle || on_release {
                } else if !overlays.is_empty() {
                    if hit.is_none() {
                        for o in overlays.into_iter().rev() {
                            if self.dismiss_disabled(o) {
                                continue;
                            }
                            let parent = self.tree.nodes[o].parent;
                            self.send_message(parent, &crate::primitive::DismissOverlay, &mut actions);
                        }
                    }
                } else if let Some(h) = hit
                    // The deepest view under the pointer inside what takes it (a list row takes the
                    // pointer, its content may have its own context menu).
                    .map(|h| self.deepest_in(h, position))
                    .or_else(|| self.deepest_at(position))
                {
                    let request = crate::views::ContextRequest {
                        position,
                        on_row: false,
                    };
                    self.send_message(Some(h), &request, &mut actions);
                }
            }
            InputEvent::PointerUp { position, button } if button == self.button => {
                self.waves.release();
                let first = self.captured.filter(|c| self.tree.nodes.contains_key(*c));
                let pressed = first.is_some() || !self.gestures.followers.is_empty();
                if pressed {
                    let inside = first.is_some_and(|c| self.inside(c, position));
                    self.tree.pressed = first.filter(|_| inside);
                    self.follow(position, true, &mut actions);
                    self.drag_released(position, &mut actions);
                    if !inside {
                        // Released elsewhere: what is under the pointer becomes hovered.
                        self.hovered = self.hit_test(position);
                        if let Some(h) = self.hovered {
                            self.send(
                                h,
                                PointerEvent::Move {
                                    position,
                                    inside: true,
                                },
                                &mut actions,
                            );
                        }
                    }
                }
            }
            InputEvent::PointerLeft => {
                if let Some(old) = self.hovered.take().filter(|o| self.tree.nodes.contains_key(*o)) {
                    self.send(old, PointerEvent::Leave, &mut actions);
                }
            }
            InputEvent::Key {
                modifiers,
                pressed: false,
                ..
            } => self.set_modifiers(modifiers, &mut actions),
            InputEvent::Modifiers(m) => self.set_modifiers(m, &mut actions),
            InputEvent::Key {
                key,
                modifiers,
                pressed: true,
                repeat,
            } => self.key_down(
                KeyEvent {
                    key,
                    modifiers,
                    repeat,
                },
                &mut actions,
            ),
            InputEvent::Char(ch) => self.send_text(&TextInput::Char(ch), &mut actions),
            InputEvent::Scroll {
                position,
                delta,
                phase,
            } => self.scroll(
                position,
                crate::primitive::ScrollEvent { delta, phase },
                &mut actions,
            ),
            InputEvent::Magnify {
                position,
                delta,
                phase,
            } => self.pinch(position, delta, phase, false, &mut actions),
            InputEvent::Rotate {
                position,
                delta,
                phase,
            } => self.pinch(position, delta, phase, true, &mut actions),
            _ => {}
        }
        if matches!(
            event,
            InputEvent::PointerMoved { .. } | InputEvent::PointerLeft | InputEvent::PointerUp { .. }
        ) {
            self.update_hover(&mut actions);
        }
        match event {
            InputEvent::PointerMoved { .. } | InputEvent::PointerLeft | InputEvent::PointerUp { .. } => {
                self.update_help(false)
            }
            InputEvent::PointerDown { .. }
            | InputEvent::Key { pressed: true, .. }
            | InputEvent::Scroll { .. } => self.update_help(true),
            _ => {}
        }
        // `.context_menu_on_release`: the right button is up where it went down.
        if let InputEvent::PointerUp {
            position,
            button: PointerButton::Secondary,
        } = event
            && let Some((from, target)) = self.context_press.take()
        {
            if self.button == PointerButton::Secondary {
                self.button = PointerButton::Primary;
            }
            if (position.x - from.x).hypot(position.y - from.y) < 3.0 && self.tree.nodes.contains_key(target)
            {
                let request = crate::views::ContextRequest {
                    position: from,
                    on_row: false,
                };
                self.send_message(Some(target), &request, &mut actions);
            }
        }
        // The actions run when nothing is borrowed any more: they can change the state.
        actions.append(&mut self.deferred_actions);
        for a in actions {
            a.call();
        }
        // `cancel_drag()` called by an action (or anywhere since the last event).
        if crate::views::drag::take_drag_cancel() {
            self.cancel_drag();
        }
        // `open_context_menu(…)` called by an action.
        if let Some(at) = crate::views::menu::take_context_open() {
            self.open_context_menu_at(at);
        }
        self.needs_frame()
    }

    /// Opens the context menu of the view under `at` (window coordinates; `None`: the pointer), as a right
    /// click there does. Returns `true` if a view was there.
    pub fn open_context_menu_at(&mut self, at: Option<Point>) -> bool {
        let Some(position) = at.or(self.pointer) else {
            return false;
        };
        if self.needs_layout || state::has_dirty(self.id) {
            self.frame();
        }
        let Some(target) = self
            .hit_test(position)
            .map(|h| self.deepest_in(h, position))
            .or_else(|| self.deepest_at(position))
        else {
            return false;
        };
        let mut actions = Vec::new();
        let request = crate::views::ContextRequest {
            position,
            on_row: false,
        };
        self.send_message(Some(target), &request, &mut actions);
        for a in actions {
            a.call();
        }
        true
    }

    /// The rectangles of the nodes whose primitive is called `name`, in tree order (serves the tests and,
    /// later, accessibility).
    pub fn rects_of(&self, name: &str) -> Vec<Rect> {
        let mut out = Vec::new();
        self.walk(self.root, &mut |n| {
            if n.prim.name() == name {
                out.push(n.rect);
            }
        });
        out
    }

    /// The views given accessibility modifiers (`.accessibility_label`, `.accessibility_hint`…), in
    /// the order of the tree. Several of them on one view make one element: the outermost value wins.
    pub fn accessibility_elements(&self) -> Vec<crate::views::AccessibilityElement> {
        use crate::views::AccessibilityPrim;
        let of = |id: NodeId| {
            (self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any).downcast_ref::<AccessibilityPrim>()
        };
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            let node = &self.tree.nodes[id];
            let mut next = id;
            if of(id).is_some() && node.parent.is_none_or(|p| of(p).is_none()) {
                let mut e = crate::views::AccessibilityElement {
                    rect: node.rect,
                    label: None,
                    hint: None,
                    identifier: None,
                };
                // The chain of modifiers on the view, outermost first.
                while let Some(a) = of(next) {
                    e.label = e.label.or_else(|| a.label.clone());
                    e.hint = e.hint.or_else(|| a.hint.clone());
                    e.identifier = e.identifier.or_else(|| a.identifier.clone());
                    match self.tree.live_children_iter(next).next() {
                        Some(c) => next = c,
                        None => break,
                    }
                }
                out.push(e);
            }
            let children: Vec<NodeId> = self.tree.live_children_iter(next).collect();
            stack.extend(children.into_iter().rev());
        }
        out
    }

    /// The displayed texts, in tree order.
    pub fn texts(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.walk(self.root, &mut |n| {
            if let Some(t) = (n.prim.as_ref() as &dyn std::any::Any).downcast_ref::<crate::views::TextPrim>()
            {
                out.push(t.content.clone());
            }
        });
        out
    }

    /// Walks the displayed tree, without the nodes on their way out.
    pub(crate) fn walk(&self, id: NodeId, f: &mut dyn FnMut(&tree::Node)) {
        let node = &self.tree.nodes[id];
        f(node);
        for c in self.tree.live_children_iter(id) {
            self.walk(c, f);
        }
    }

    fn depth(&self, mut n: NodeId) -> usize {
        let mut d = 0;
        while let Some(p) = self.tree.nodes.get(n).and_then(|x| x.parent) {
            d += 1;
            n = p;
        }
        d
    }

    fn inside(&self, id: NodeId, p: Point) -> bool {
        let node = &self.tree.nodes[id];
        let p = self.pointer_in(id, p);
        node.prim.hit_shape().is_some_and(|s| s.contains(&node.rect, p))
    }

    /// The deepest node whose rectangle contains `p`, whether it receives the pointer or not (a text).
    fn deepest_at(&self, p: Point) -> Option<NodeId> {
        self.deepest_from(self.root, p)
    }

    /// The deepest node under `p` in the subtree of `id` (`id` itself if none of its children is).
    fn deepest_in(&self, id: NodeId, p: Point) -> NodeId {
        self.deepest_from(id, p).unwrap_or(id)
    }

    fn deepest_from(&self, from: NodeId, p: Point) -> Option<NodeId> {
        fn walk(tree: &Tree, id: NodeId, p: Point) -> Option<NodeId> {
            if !tree.reaches(id, p) {
                return None;
            }
            let node = &tree.nodes[id];
            let here = node.rect.contains(p);
            if !here && !tree.moves_content(id) {
                return None;
            }
            let at = tree.content_point(id, p);
            for c in tree.live_children_top_first(id) {
                if let Some(h) = walk(tree, c, at) {
                    return Some(h);
                }
            }
            here.then_some(id)
        }
        walk(&self.tree, from, self.tree.local_point(from, p))
    }

    /// The topmost node (the last drawn) that receives the pointer at `p`.
    pub(crate) fn hit_test(&self, p: Point) -> Option<NodeId> {
        fn walk(tree: &Tree, id: NodeId, p: Point) -> Option<NodeId> {
            if !tree.reaches(id, p) {
                return None;
            }
            let node = &tree.nodes[id];
            if node.prim.clips_hits() && !node.rect.contains(p) {
                return None;
            }
            if node.prim.hits_before_children(node.state.as_ref(), node.rect, p) {
                return Some(id);
            }
            if node.prim.hit_children() {
                let at = tree.content_point(id, p);
                for c in tree.live_children_top_first(id) {
                    if let Some(h) = walk(tree, c, at) {
                        return Some(h);
                    }
                }
            }
            node.prim
                .hit_shape()
                .filter(|s| s.contains(&node.rect, p))
                .map(|_| id)
        }
        // The open layers first (the topmost one first): as long as a menu is open, nothing else takes the
        // pointer.
        let overlays = self.open_overlays();
        for &o in overlays.iter().rev() {
            if let Some(h) = walk(&self.tree, o, p) {
                return Some(h);
            }
        }
        if !overlays.is_empty() {
            // A menu bar keeps the pointer over its titles while one of its menus is open.
            for &o in overlays.iter().rev() {
                let mut up = self.tree.nodes[o].parent;
                while let Some(n) = up {
                    let node = &self.tree.nodes[n];
                    if node.prim.hit_with_open_layer() && node.rect.contains(self.tree.local_point(n, p)) {
                        return Some(n);
                    }
                    up = node.parent;
                }
            }
            return None;
        }
        walk(&self.tree, self.root, p)
    }

    /// The modifier keys held changed: the view under the pointer is told (⌥ over a zoom button).
    fn set_modifiers(&mut self, m: veka_foundation::Modifiers, actions: &mut Vec<crate::Action>) {
        if m == self.modifiers {
            return;
        }
        self.modifiers = m;
        self.drag_again(actions);
        let Some(id) = self.hovered.filter(|h| self.tree.nodes.contains_key(*h)) else {
            return;
        };
        let focused = self.tree.focused == Some(id);
        let node = &mut self.tree.nodes[id];
        let prim = node.prim.clone();
        let env = node.env.clone();
        let r = prim.modifiers_changed(&mut EventCx {
            state: node.state.as_mut(),
            rect: node.rect,
            text: &mut self.text,
            focused,
            env: &env,
            now: self.now,
            modifiers: m,
            button: self.button,
        });
        self.apply(id, r, actions);
    }

    fn send(&mut self, id: NodeId, event: PointerEvent, actions: &mut Vec<crate::Action>) -> bool {
        let event = match event {
            PointerEvent::Down { position } => {
                self.gestures.press_from(id, self.tree.to_window(id));
                PointerEvent::Down {
                    position: self.pointer_in(id, position),
                }
            }
            PointerEvent::Move { position, inside } => PointerEvent::Move {
                position: self.pointer_in(id, position),
                inside,
            },
            PointerEvent::Up { position, inside } => PointerEvent::Up {
                position: self.pointer_in(id, position),
                inside,
            },
            PointerEvent::Leave => PointerEvent::Leave,
        };
        let focused = self.tree.focused == Some(id);
        let node = &mut self.tree.nodes[id];
        let prim = node.prim.clone();
        let env = node.env.clone();
        let r: EventResult = prim.pointer(
            &mut EventCx {
                state: node.state.as_mut(),
                rect: node.rect,
                text: &mut self.text,
                focused,
                env: &env,
                now: self.now,
                modifiers: self.modifiers,
                button: self.button,
            },
            event,
        );
        self.apply(id, r, actions)
    }

    /// Applies the result of an event received by `id`; returns `handled`. A message goes to the parents.
    fn apply(&mut self, id: NodeId, r: EventResult, actions: &mut Vec<crate::Action>) -> bool {
        if r.repaint {
            self.needs_paint = true;
        }
        if r.animate {
            self.start_moving(id);
        }
        if r.reveal {
            self.reveal_cursor = Some(id);
        }
        if r.relayout {
            self.tree.touch(id);
            self.needs_layout = true;
            self.needs_paint = true;
        }
        // The action of a view under `.undo_manager` registers in that history.
        actions.extend(
            r.action
                .map(|a| match self.tree.nodes[id].env.undo_manager.clone() {
                    Some(m) => crate::undo::within(m, a),
                    None => a,
                }),
        );
        if r.claim {
            self.claimed_by = Some(id);
        }
        if let Some(p) = r.drag {
            self.start_drag(id, p);
        }
        if r.take_focus && self.can_focus(id) {
            self.set_focus(Some(id));
        }
        if let Some(m) = r.message {
            // A sheet or popover whose content refuses to be closed by the user (Escape).
            let refused = (m.is::<crate::views::DismissPresentation>()
                || m.is::<crate::primitive::DismissOverlay>())
                && self.dismiss_disabled(id);
            if !refused {
                self.send_message(self.tree.nodes[id].parent, &*m, actions);
            }
        }
        r.handled
    }

    /// Something in `id`'s subtree has `.interactive_dismiss_disabled(true)`.
    fn dismiss_disabled(&self, id: NodeId) -> bool {
        self.live_nodes(id)
            .into_iter()
            .any(|n| self.tree.nodes[n].env.interactive_dismiss_disabled)
    }

    /// Passes a message to `from`, then to its parents, until a primitive takes it.
    fn send_message(
        &mut self,
        mut from: Option<NodeId>,
        m: &dyn std::any::Any,
        actions: &mut Vec<crate::Action>,
    ) {
        while let Some(id) = from.filter(|&n| self.tree.nodes.contains_key(n)) {
            let focused = self.tree.focused == Some(id);
            let node = &mut self.tree.nodes[id];
            let prim = node.prim.clone();
            let env = node.env.clone();
            let parent = node.parent;
            let r = prim.message(
                &mut EventCx {
                    state: node.state.as_mut(),
                    rect: node.rect,
                    text: &mut self.text,
                    focused,
                    env: &env,
                    now: self.now,
                    modifiers: self.modifiers,
                    button: self.button,
                },
                m,
            );
            if self.apply(id, r, actions) {
                return;
            }
            from = parent;
        }
    }

    /// The open layers (menus), from the lowest to the topmost.
    pub(crate) fn in_menu(&self, id: NodeId) -> bool {
        std::iter::successors(Some(id), |&n| self.tree.nodes[n].parent)
            .any(|n| self.tree.nodes[n].prim.name() == "Menu" && self.tree.nodes[n].prim.is_overlay())
    }

    fn open_overlays(&self) -> Vec<NodeId> {
        // In the tree's order, without visiting every node (each pointer move asks).
        fn walk(tree: &Tree, id: NodeId, out: &mut Vec<NodeId>) {
            if !tree.may_hold(id, marks::OVERLAY) {
                return;
            }
            let node = &tree.nodes[id];
            if node.prim.is_overlay() && node.rect.width() > 0.0 && node.rect.height() > 0.0 {
                out.push(id);
            }
            for c in tree.live_children_iter(id) {
                walk(tree, c, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.tree, self.root, &mut out);
        out
    }

    fn update_preferred_scheme(&mut self) {
        fn find(tree: &Tree, id: NodeId) -> Option<ColorScheme> {
            if !tree.may_hold(id, marks::SCHEME) {
                return None;
            }
            let node = &tree.nodes[id];
            if let Some(s) = node.prim.preferred_color_scheme() {
                return Some(s);
            }
            tree.live_children_iter(id).find_map(|c| find(tree, c))
        }
        let found = find(&self.tree, self.root);
        if found == self.preferred_scheme {
            return;
        }
        self.preferred_scheme = found;
        self.preferred_changed = true;
        let scheme = found.unwrap_or(self.system_scheme);
        if self.env.color_scheme != scheme {
            self.env = Rc::new(Environment {
                color_scheme: scheme,
                ..(*self.env).clone()
            });
            self.needs_layout = true;
        }
    }

    fn update_regions(&mut self) {
        fn controls(tree: &Tree, id: NodeId, out: &mut Vec<WindowRegion>) {
            for child in tree.live_children_iter(id) {
                let node = &tree.nodes[child];
                if let Some(RegionKind::Control(c)) = node.prim.window_region() {
                    out.push(WindowRegion {
                        rect: node.rect,
                        kind: RegionKind::Control(c),
                    });
                } else {
                    controls(tree, child, out);
                }
            }
        }
        fn collect(tree: &Tree, id: NodeId, in_drag: bool, out: &mut Vec<WindowRegion>) {
            // In a draggable zone, the views that react keep the pointer: every view matters there.
            if !in_drag && !tree.may_hold(id, marks::REGION) {
                return;
            }
            let node = &tree.nodes[id];
            // A window drawn as a preview (`WindowPreview`) does not move or resize the real one.
            if node.env.window_preview {
                return;
            }
            let rect = node.rect;
            match node.prim.window_region() {
                Some(RegionKind::Control(c)) => {
                    out.push(WindowRegion {
                        rect,
                        kind: RegionKind::Control(c),
                    });
                    return;
                }
                Some(RegionKind::Drag) => {
                    out.push(WindowRegion {
                        rect,
                        kind: RegionKind::Drag,
                    });
                    for child in tree.live_children_iter(id) {
                        collect(tree, child, true, out);
                    }
                    return;
                }
                _ => {}
            }
            if in_drag && node.prim.hit_shape().is_some() {
                if !node.prim.hit_children() {
                    // A group of window buttons (`WindowControls`): its buttons for the system, and the
                    // gaps between them still move the window.
                    let n = out.len();
                    controls(tree, id, out);
                    if out.len() > n {
                        return;
                    }
                }
                // An interactive view in a drag area keeps the pointer.
                out.push(WindowRegion {
                    rect,
                    kind: RegionKind::Client,
                });
                if !node.prim.hit_children() {
                    return;
                }
            }
            for child in tree.live_children_iter(id) {
                collect(tree, child, in_drag, out);
            }
        }
        let mut regions = Vec::new();
        collect(&self.tree, self.root, false, &mut regions);
        if regions != self.regions {
            self.regions = regions;
            self.regions_changed = true;
        }
    }

    /// After a new layout, the hovered node may be gone. Text composed by the IME (or validated) for the view
    /// that has the focus. Returns `true` if a new frame is needed.
    pub fn text_input(&mut self, input: TextInput) -> bool {
        if self.needs_layout || state::has_dirty(self.id) {
            self.frame();
        }
        let mut actions = Vec::new();
        self.send_text(&input, &mut actions);
        for a in actions {
            a.call();
        }
        self.needs_frame()
    }

    /// The area of the text being edited (to place the IME's window), if the view that has the focus takes
    /// text. `None`: the host can turn the IME off.
    pub fn text_input_area(&self) -> Option<Rect> {
        let f = self.tree.focused?;
        let node = &self.tree.nodes[f];
        if !node.prim.accepts_text() {
            return None;
        }
        if let Some(st) = node.state.downcast_ref::<crate::views::RichEditorState>() {
            return Some(st.ime_area());
        }
        let st = node.state.downcast_ref::<crate::views::TextFieldState>();
        Some(st.map_or(node.rect, crate::views::TextFieldPrim::ime_area))
    }

    fn send_text(&mut self, input: &TextInput, actions: &mut Vec<crate::Action>) {
        let Some(id) = self.tree.focused.filter(|&f| !self.tree.nodes[f].env.disabled) else {
            return;
        };
        let node = &mut self.tree.nodes[id];
        let prim = node.prim.clone();
        let env = node.env.clone();
        let r = prim.text_input(
            &mut EventCx {
                state: node.state.as_mut(),
                rect: node.rect,
                text: &mut self.text,
                focused: true,
                env: &env,
                now: self.now,
                modifiers: self.modifiers,
                button: self.button,
            },
            input,
        );
        if r.repaint {
            self.needs_paint = true;
        }
        if r.reveal {
            self.reveal_cursor = Some(id);
        }
        actions.extend(r.action);
    }

    /// The view that has the keyboard focus, if there is one (serves the tests and the hosts).
    pub fn focused_rect(&self) -> Option<Rect> {
        self.tree.focused.map(|f| self.tree.nodes[f].rect)
    }

    /// The node or its first parent that can take the focus.
    fn focusable_ancestor(&self, mut id: NodeId) -> Option<NodeId> {
        loop {
            if self.can_focus(id) {
                return Some(id);
            }
            id = self.tree.nodes[id].parent?;
        }
    }

    /// `id` can take the focus: focusable, not leaving, not disabled.
    fn can_focus(&self, id: NodeId) -> bool {
        let node = &self.tree.nodes[id];
        node.prim.focusable()
            && !node.leaving
            && !node.env.disabled
            && !self.in_closed_layer(id)
            && !self.behind_modal(id)
            && !std::iter::successors(Some(id), |&n| self.tree.nodes[n].parent)
                .any(|n| self.tree.unshown_variant(n))
    }

    /// The sheet or alert in front, which has the keyboard to itself.
    fn modal(&self) -> Option<NodeId> {
        self.modals
            .last()
            .map(|&(m, _)| m)
            .filter(|&m| self.tree.nodes.contains_key(m))
    }

    /// `id` is behind the open sheet, which keeps the focus, the keys and the shortcuts.
    fn behind_modal(&self, id: NodeId) -> bool {
        self.modal().is_some_and(|m| !self.is_within(id, m))
    }

    /// A sheet that opens takes the focus from what is behind; closed, it gives it back.
    fn update_modals(&mut self) {
        let mut open = self.open_overlays();
        open.retain(|&id| {
            let prim = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            prim.downcast_ref::<crate::views::PresentationLayer>()
                .is_some_and(|l| l.kind == crate::views::Presentation::Sheet)
        });
        let mut before = None;
        let kept = self
            .modals
            .iter()
            .position(|(m, _)| !open.contains(m))
            .unwrap_or(self.modals.len());
        for (_, focus) in self.modals.drain(kept..).rev() {
            before = focus;
        }
        // What the code already gave the focus to keeps it.
        let lost = self
            .tree
            .focused
            .is_none_or(|f| !self.tree.nodes.contains_key(f) || !self.can_focus(f));
        if lost && before.is_some_and(|f| self.tree.nodes.contains_key(f) && self.can_focus(f)) {
            self.set_focus(before);
        } else if self
            .tree
            .focused
            .is_some_and(|f| self.tree.nodes.contains_key(f) && self.in_closed_layer(f))
        {
            // Nobody to give it back to: a field of a closed sheet, popover or menu takes no more typing.
            self.set_focus(None);
        }
        for m in open {
            if self.modals.iter().any(|&(o, _)| o == m) {
                continue;
            }
            let behind = self.tree.focused.filter(|&f| !self.is_within(f, m));
            self.modals.push((m, behind));
            if behind.is_some() {
                self.set_focus(None);
            }
        }
    }

    /// `id` is inside a closed sheet or popover, whose shortcuts wait until it opens. Those of a closed
    /// menu work: they are there to do without it.
    fn in_closed_presentation(&self, id: NodeId) -> bool {
        std::iter::successors(Some(id), |&n| self.tree.nodes[n].parent).any(|n| {
            let node = &self.tree.nodes[n];
            let layer = (node.prim.as_ref() as &dyn std::any::Any).is::<crate::views::PresentationLayer>();
            layer && node.rect.width() <= 0.0 && node.rect.height() <= 0.0
        })
    }

    /// `id` is inside a closed sheet, popover or menu (an overlay laid out with no size).
    fn in_closed_layer(&self, id: NodeId) -> bool {
        std::iter::successors(Some(id), |&n| self.tree.nodes[n].parent).any(|n| {
            let node = &self.tree.nodes[n];
            node.prim.is_overlay() && node.rect.width() <= 0.0 && node.rect.height() <= 0.0
        })
    }

    /// `ancestor` is `id` or one of its parents.
    fn is_within(&self, mut id: NodeId, ancestor: NodeId) -> bool {
        loop {
            if id == ancestor {
                return true;
            }
            match self.tree.nodes.get(id).and_then(|n| n.parent) {
                Some(p) => id = p,
                None => return false,
            }
        }
    }

    /// The displayed nodes, in tree order.
    fn live_nodes(&self, from: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![from];
        while let Some(id) = stack.pop() {
            out.push(id);
            let tree = &self.tree;
            stack.extend(
                tree.nodes[id]
                    .children
                    .iter()
                    .rev()
                    .copied()
                    .filter(|&c| !tree.nodes[c].leaving),
            );
        }
        out
    }

    /// Gives the focus (or removes it) and updates the states bound by `.focused`.
    fn set_focus(&mut self, focus: Option<NodeId>) {
        if focus.is_some() && focus != self.tree.focused {
            self.reveal_focus = true;
        }
        if self.tree.focused == focus {
            return;
        }
        self.tree.focus_by_pointer = false;
        let old = self.tree.focused.filter(|&o| self.tree.nodes.contains_key(o));
        self.tree.focused = focus;
        self.needs_paint = true;
        // The view that lost the focus, then the one that took it (a text field ends or begins editing).
        for (id, on) in [(old, false), (focus, true)] {
            let Some(id) = id else { continue };
            let node = &mut self.tree.nodes[id];
            let prim = node.prim.clone();
            let env = node.env.clone();
            let r = prim.focus_changed(
                &mut EventCx {
                    state: node.state.as_mut(),
                    rect: node.rect,
                    text: &mut self.text,
                    focused: on,
                    env: &env,
                    now: self.now,
                    modifiers: self.modifiers,
                    button: self.button,
                },
                on,
            );
            let mut actions = Vec::new();
            self.apply(id, r, &mut actions);
            self.deferred_actions.extend(actions);
        }
        let bindings: Vec<(NodeId, crate::views::FocusBinding)> = self
            .tree
            .marked(self.root, marks::FOCUS)
            .into_iter()
            .filter_map(|id| {
                let prim = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
                prim.downcast_ref::<crate::views::FocusBinding>()
                    .map(|b| (id, b.clone()))
            })
            .collect();
        // First those that lose the focus, then the one that takes it (a same state can be bound to several
        // views).
        let (gain, lose): (Vec<_>, Vec<_>) = bindings
            .into_iter()
            .partition(|(id, _)| focus.is_some_and(|f| self.is_within(f, *id)));
        for (_, b) in lose {
            (b.set)(false);
        }
        for (_, b) in gain {
            (b.set)(true);
        }
    }

    /// The `.focused` states changed by the code: gives the focus to the subtree that asks for it, or removes
    /// it from the one that no longer wants it. Returns `true` if the focus changed.
    fn apply_focus_requests(&mut self) -> bool {
        if self
            .tree
            .focused
            .is_some_and(|f| self.tree.nodes.get(f).is_none_or(|n| n.leaving))
        {
            self.set_focus(None);
        }
        let mut want = None;
        let mut release = false;
        let mut waiting = false;
        for id in self.tree.marked(self.root, marks::FOCUS) {
            let prim = self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any;
            let Some(b) = prim.downcast_ref::<crate::views::FocusBinding>() else {
                continue;
            };
            let inside = self.tree.focused.is_some_and(|f| self.is_within(f, id));
            match ((b.is_on)(), inside) {
                (true, false) if want.is_none() => {
                    want = self.live_nodes(id).into_iter().find(|&n| self.can_focus(n));
                    waiting |= want.is_none();
                }
                (false, true) => release = true,
                _ => {}
            }
        }
        let (default, later) = self.default_focus(want.is_none() && self.tree.focused.is_none());
        want = want.or(default);
        self.focus_waiting = waiting || later;
        let before = self.tree.focused;
        if let Some(w) = want {
            self.set_focus(Some(w));
        } else if release {
            self.set_focus(None);
        }
        self.tree.focused != before
    }

    /// The `.default_focus` and `.prefers_default_focus` shown since the last call: the view that takes the
    /// focus, when it is `free`, and whether some wait in a closed sheet.
    fn default_focus(&mut self, free: bool) -> (Option<NodeId>, bool) {
        let (mut want, mut later, mut asked) = (None, false, false);
        for id in self.tree.marked(self.root, marks::FOCUS) {
            let prim = self.tree.nodes[id].prim.clone();
            let Some(d) = (prim.as_ref() as &dyn std::any::Any).downcast_ref::<crate::views::DefaultFocus>()
            else {
                continue;
            };
            let shown = !self.in_closed_layer(id) && !self.behind_modal(id);
            let given = self.tree.nodes[id]
                .state
                .downcast_mut::<crate::views::DefaultFocusState>()
                .is_some_and(|st| std::mem::replace(&mut st.given, shown && d.active));
            later |= !shown && d.active;
            if given || !shown || !d.active || !free || asked {
                continue;
            }
            match &d.request {
                Some(ask) => {
                    ask();
                    asked = true;
                }
                None => {
                    want = self.live_nodes(id).into_iter().find(|&n| self.can_focus(n));
                    asked = want.is_some();
                }
            }
        }
        (want, later)
    }

    fn is_prim<T: 'static>(&self, id: NodeId) -> bool {
        (self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any).is::<T>()
    }

    /// Where Tab really lands when it goes to `next`: entering a `.focus_scope`, on its default view.
    fn through_focus_scope(&self, next: NodeId) -> NodeId {
        let scope = std::iter::successors(Some(next), |&n| self.tree.nodes[n].parent)
            .take_while(|&n| !self.tree.focused.is_some_and(|f| self.is_within(f, n)))
            .filter(|&n| self.is_prim::<crate::views::FocusScope>(n))
            .last();
        let preferred = scope.and_then(|s| {
            self.live_nodes(s).into_iter().find(|&n| {
                (self.tree.nodes[n].prim.as_ref() as &dyn std::any::Any)
                    .downcast_ref::<crate::views::DefaultFocus>()
                    .is_some_and(|d| d.active && d.request.is_none())
            })
        });
        preferred
            .and_then(|p| self.live_nodes(p).into_iter().find(|&n| self.can_focus(n)))
            .unwrap_or(next)
    }

    /// An arrow key that the view with the focus left: the nearest view in that direction takes it, in its
    /// `.focus_section` first, then in the others. `false`: not in a section, or nothing there.
    fn move_focus(&mut self, key: veka_foundation::Key) -> bool {
        use veka_foundation::Key as K;
        let (dx, dy) = match key {
            K::ArrowLeft => (-1.0, 0.0),
            K::ArrowRight => (1.0, 0.0),
            K::ArrowUp => (0.0, -1.0),
            K::ArrowDown => (0.0, 1.0),
            _ => return false,
        };
        let Some(from) = self.tree.focused else {
            return false;
        };
        let section = |id: NodeId| {
            std::iter::successors(Some(id), |&n| self.tree.nodes[n].parent)
                .find(|&n| self.is_prim::<crate::views::FocusSection>(n))
        };
        let Some(own) = section(from) else {
            return false;
        };
        let r = self.tree.window_rect(from);
        let c = r.center();
        let mut best: Option<(bool, f32, NodeId)> = None;
        for n in self.live_nodes(self.root) {
            if n == from || !self.can_focus(n) || self.is_within(n, from) || self.is_within(from, n) {
                continue;
            }
            let Some(s) = section(n) else { continue };
            let t = self.tree.window_rect(n);
            let to = t.center();
            // How far ahead it is, and how far aside: nothing aside when they face each other.
            let (ahead, aside) = if dx != 0.0 {
                let aside = (t.y() - r.max_y()).max(r.y() - t.max_y()).max(0.0);
                ((to.x - c.x) * dx, aside)
            } else {
                let aside = (t.x() - r.max_x()).max(r.x() - t.max_x()).max(0.0);
                ((to.y - c.y) * dy, aside)
            };
            if ahead <= 1.0 {
                continue;
            }
            let off = if dx != 0.0 {
                (to.y - c.y).abs()
            } else {
                (to.x - c.x).abs()
            };
            let score = (s != own, ahead + 4.0 * aside + 0.1 * off, n);
            if best.is_none_or(|b| (score.0, score.1) < (b.0, b.1)) {
                best = Some(score);
            }
        }
        let Some((_, _, to)) = best else {
            return false;
        };
        self.set_focus(Some(to));
        true
    }

    /// A key pressed: the view that has the focus and its parents, then Tab, then the shortcuts.
    fn key_down(&mut self, event: KeyEvent, actions: &mut Vec<crate::Action>) {
        self.modifiers = event.modifiers;
        // The keyboard is in use: the view clicked before shows its focus ring (a shortcut does not count).
        if self.tree.focus_by_pointer && event.modifiers.without_shift().is_empty() {
            self.tree.focus_by_pointer = false;
            self.needs_paint = true;
        }
        // Escape cancels a drag in progress before anything else.
        if event.key == veka_foundation::Key::Escape && self.cancel_drag_into(actions) {
            return;
        }
        self.drag_again(actions);
        let up = |from: Option<NodeId>| {
            std::iter::successors(from.filter(|&n| self.tree.nodes.contains_key(n)), |&n| {
                self.tree.nodes[n].parent
            })
        };
        // An open menu takes the keyboard first.
        let overlays = self.open_overlays();
        let mut chain: Vec<NodeId> = overlays.iter().rev().copied().collect();
        chain.extend(
            up(self.tree.focused)
                .filter(|n| !overlays.contains(n))
                .collect::<Vec<_>>(),
        );
        // The page keys also go to the view under the pointer, when the one that has the focus is not in a
        // scrolling view (a button above the list…).
        let paging = matches!(
            event.key,
            veka_foundation::Key::PageUp
                | veka_foundation::Key::PageDown
                | veka_foundation::Key::Home
                | veka_foundation::Key::End
        );
        if paging {
            chain.extend(
                up(self.hovered)
                    .filter(|n| !chain.contains(n))
                    .collect::<Vec<_>>(),
            );
        }
        // Without a focus (or for the page keys): all the views, the deepest first.
        if self.tree.focused.is_none() || paging {
            let mut all = self.live_nodes(self.root);
            all.reverse();
            chain.extend(all.into_iter().filter(|n| !chain.contains(n)).collect::<Vec<_>>());
        }
        // A disabled view takes no keys, nor one behind an open sheet.
        chain.retain(|&n| {
            !self.tree.nodes[n].env.disabled && (overlays.contains(&n) || !self.behind_modal(n))
        });
        let mut moved = !event.modifiers.is_empty();
        for id in chain {
            // The arrows move the focus before they scroll what is around it.
            if !moved
                && (self.is_prim::<crate::views::FocusSection>(id)
                    || self.is_prim::<crate::views::ScrollViewPrim>(id))
            {
                moved = true;
                if self.move_focus(event.key) {
                    return;
                }
            }
            let focused = self.tree.focused == Some(id);
            let node = &mut self.tree.nodes[id];
            let prim = node.prim.clone();
            let env = node.env.clone();
            let r = prim.key(
                &mut EventCx {
                    state: node.state.as_mut(),
                    rect: node.rect,
                    text: &mut self.text,
                    focused,
                    env: &env,
                    now: self.now,
                    modifiers: self.modifiers,
                    button: self.button,
                },
                &event,
            );
            if self.apply(id, r, actions) {
                return;
            }
        }
        if let Some(redo) = undo_shortcut(&event) {
            if self.window_undo(redo, actions) {
                return;
            }
            // The history of the window, or of the part with the focus (`.undo_manager`).
            let at = self.tree.focused.unwrap_or(self.root);
            let manager =
                crate::views::data_flow::with_values_above(&self.tree, at, crate::UndoManager::current);
            if if redo { manager.redo() } else { manager.undo() } {
                self.tree.layout_all = true;
                self.needs_layout = true;
                return;
            }
        }
        let plain = event.modifiers.without_shift().is_empty();
        if event.key == veka_foundation::Key::Tab && plain {
            let back = event.modifiers.contains(veka_foundation::Modifiers::SHIFT);
            let order: Vec<NodeId> = self
                .live_nodes(self.root)
                .into_iter()
                .filter(|&n| self.can_focus(n))
                .collect();
            if order.is_empty() {
                return;
            }
            let at = self.tree.focused.and_then(|f| order.iter().position(|&n| n == f));
            let next = match (at, back) {
                (None, false) => 0,
                (None, true) => order.len() - 1,
                (Some(i), false) => (i + 1) % order.len(),
                (Some(i), true) => (i + order.len() - 1) % order.len(),
            };
            self.set_focus(Some(self.through_focus_scope(order[next])));
            return;
        }
        if event.repeat {
            return;
        }
        let nodes = self.live_nodes(self.root);
        let found = nodes.iter().find(|&&n| {
            !self.tree.nodes[n].env.disabled
                && self.tree.nodes[n].prim.keyboard_shortcut() == Some((event.key, event.modifiers))
                && !self.in_closed_presentation(n)
                && !self.behind_modal(n)
        });
        if let Some(&s) = found
            && let Some(a) = self
                .live_nodes(s)
                .into_iter()
                .find_map(|n| self.tree.nodes[n].prim.primary_action())
        {
            actions.push(a);
        } else if found.is_none()
            && let Some(a) = self.command_shortcut(event.key, event.modifiers)
        {
            // A line of the app's menus (`.commands`), when no `MenuBar` shows them.
            actions.push(a);
        }
    }

    /// The action of the line of the app's menus that has this shortcut. The commands of text editing are
    /// left to the view with the focus.
    fn command_shortcut(
        &self,
        key: veka_foundation::Key,
        modifiers: veka_foundation::Modifiers,
    ) -> Option<crate::Action> {
        use veka_foundation::menu::MenuItem;
        let commands = self.commands();
        if commands.is_empty() {
            return None;
        }
        let _active = crate::undo::activate(self.id);
        self.note_edit_focus();
        let specs = crate::views::app_menus(&commands, &crate::views::app_name(), cfg!(target_os = "macos"));
        let (bar, actions) = crate::views::menu_bar_model(specs);
        fn find(items: &[MenuItem], key: veka_foundation::Key, m: veka_foundation::Modifiers) -> Option<u32> {
            items.iter().find_map(|i| match i {
                MenuItem::Action {
                    id,
                    shortcut: Some(s),
                    enabled: true,
                    standard,
                    ..
                } if *s == (key, m) && !standard.is_some_and(|c| c.is_editing()) => Some(*id),
                MenuItem::Submenu {
                    items, enabled: true, ..
                } => find(items, key, m),
                _ => None,
            })
        }
        let id = bar
            .menus
            .iter()
            .find_map(|menu| find(&menu.items, key, modifiers))?;
        match actions.get(id as usize - 1)? {
            crate::views::MenuAction::Run(a) => Some(a.clone()),
            &crate::views::MenuAction::Standard(c) => Some(crate::Action::new(move || {
                crate::views::perform_standard_command(c)
            })),
        }
    }

    /// The commands of the app (`.commands`) in the window, in the order of the tree.
    pub fn commands(&self) -> Vec<Element> {
        let mut out = Vec::new();
        self.walk(self.root, &mut |n| {
            if let Some(c) =
                (n.prim.as_ref() as &dyn std::any::Any).downcast_ref::<crate::views::CommandsPrim>()
            {
                out.extend(c.0.iter().cloned());
            }
        });
        out
    }

    /// The view whose language the menus take: the one that declares the commands, else the content of
    /// the window, under the modifiers around it (`.locale`, `.string_table`).
    fn menu_language_node(&self) -> NodeId {
        self.first_commands(self.root).unwrap_or_else(|| {
            let mut id = self.root;
            loop {
                let mut children = self.tree.live_children_iter(id);
                match (children.next(), children.next()) {
                    (Some(only), None) => id = only,
                    _ => break id,
                }
            }
        })
    }

    /// The first view of the tree under `id` that declares commands.
    fn first_commands(&self, id: NodeId) -> Option<NodeId> {
        let node = &self.tree.nodes[id];
        let prim = node.prim.as_ref() as &dyn std::any::Any;
        if prim.is::<crate::views::CommandsPrim>() {
            return Some(id);
        }
        let mut children = self.tree.live_children_iter(id);
        children.find_map(|c| self.first_commands(c))
    }

    /// The menu bar of the window, from its `.commands`, for the system (macOS) or a host that shows it
    /// itself. A chosen line goes back through [`Surface::perform_menu_item`]. Its checks and disabled lines
    /// are those of now: ask again before showing it.
    pub fn menu_bar(&mut self) -> veka_foundation::menu::MenuBar {
        self.menu_bar_for(cfg!(target_os = "macos"))
    }

    /// [`Surface::menu_bar`] with the menus of macOS (`mac`) or of Windows.
    pub fn menu_bar_for(&mut self, mac: bool) -> veka_foundation::menu::MenuBar {
        if self.needs_layout || state::has_dirty(self.id) {
            self.frame();
        }
        let _active = crate::undo::activate(self.id);
        self.note_edit_focus();
        let at = self.menu_language_node();
        let commands = self.commands();
        let specs = crate::views::data_flow::with_values_above(&self.tree, at, || {
            crate::views::app_menus(&commands, &crate::views::app_name(), mac)
        });
        let (bar, actions) = crate::views::menu_bar_model(specs);
        self.menu_actions = actions;
        bar
    }

    /// Runs the line `id` of the last [`Surface::menu_bar`]. Returns `true` if a new frame is needed.
    pub fn perform_menu_item(&mut self, id: u32) -> bool {
        let _active = crate::undo::activate(self.id);
        let Some(a) = id
            .checked_sub(1)
            .and_then(|i| self.menu_actions.get(i as usize))
            .cloned()
        else {
            return false;
        };
        match a {
            crate::views::MenuAction::Run(a) => a.call(),
            crate::views::MenuAction::Standard(c) => self.standard_command(c),
        }
        self.run_standard_commands();
        self.needs_frame()
    }

    /// The commands of the system asked by the views (a line of a menu) since the last event.
    fn run_standard_commands(&mut self) {
        // The Format menu: the shortcut, pressed in the editor with the focus.
        for format in crate::views::take_text_formats() {
            let (key, modifiers) = format.shortcut();
            for pressed in [true, false] {
                self.handle_event(InputEvent::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat: false,
                });
            }
        }
        for _ in 0..4 {
            let commands = crate::views::take_standard_commands();
            if commands.is_empty() {
                break;
            }
            for c in commands {
                self.standard_command(c);
            }
        }
    }

    /// A click (without ⌥ or Alt) in a `source_picker` that picks: the innermost declaration under the pointer (the last one in
    /// the order of drawing) goes to its handler. `true` when the click was taken.
    fn pick_source(&mut self, p: Point, actions: &mut Vec<crate::Action>) -> bool {
        let Some((picker, on_pick)) = self
            .tree
            .marked(self.root, marks::SOURCE_PICKER)
            .into_iter()
            .find_map(|n| {
                let node = &self.tree.nodes[n];
                (node.rect.contains(p) && self.reached(n, p))
                    .then(|| node.prim.source_picker())
                    .flatten()
                    .map(|h| (n, h))
            })
        else {
            return false;
        };
        // A view that takes clicks while picking (the handle of a window preview), or a view outside the
        // picker drawn above it (a sheet, an alert, a popover, a menu): the click goes to it.
        let hit = self.hit_test(p);
        let mut at = hit;
        let mut inside = false;
        while let Some(n) = at {
            if self.tree.nodes[n].prim.passes_source_picking() {
                return false;
            }
            if n == picker {
                inside = true;
                break;
            }
            at = self.tree.nodes[n].parent;
        }
        // A view around the picker (a tap gesture on its container) does not count: it is below.
        let around = |h: NodeId| {
            let mut a = Some(picker);
            while let Some(n) = a {
                if n == h {
                    return true;
                }
                a = self.tree.nodes[n].parent;
            }
            false
        };
        if hit.is_some_and(|h| !inside && !around(h)) {
            return false;
        }
        let chain = self.source_chain(picker, p);
        if !chain.is_empty() {
            actions.push(crate::Action::new(move || (on_pick.0)(&chain)));
        }
        true
    }

    /// Nothing around `id` keeps the pointer at `p` from it: no view that cuts it off there (a scrolled
    /// preview wider than its column), and none that takes the pointer first (the handle of a split view, a
    /// scroll bar).
    fn reached(&self, id: NodeId, p: Point) -> bool {
        let mut at = self.tree.nodes[id].parent;
        while let Some(n) = at {
            let node = &self.tree.nodes[n];
            if (node.prim.clips_hits() && !node.rect.contains(p))
                || node.prim.hits_before_children(node.state.as_ref(), node.rect, p)
            {
                return false;
            }
            at = node.parent;
        }
        true
    }

    /// The declarations under `p` in the `source_picker` `picker`: the innermost one (the last one in the
    /// order of drawing), then each declaration that contains it. A declared view with no area (a `Spacer`
    /// with no room, an empty stack) is picked within `REACH` points of its place, inside the declaration
    /// that contains the view under the pointer.
    fn source_chain(&self, picker: NodeId, p: Point) -> Vec<crate::views::SourcePos> {
        self.source_chain_from(self.source_hit(picker, p), picker)
    }

    /// The innermost declaration (marked node) under `p` in `picker`: the one hit, or a view with no area
    /// within a few points.
    fn source_hit(&self, picker: NodeId, p: Point) -> Option<NodeId> {
        const REACH: f32 = 4.0;
        let tree = &self.tree;
        let marked = |n: NodeId| tree.nodes[n].source.is_some();
        let hit = self
            .live_nodes(picker)
            .into_iter()
            .rev()
            .find(|&n| marked(n) && tree.nodes[n].rect.contains(p));
        // A view with no area near the pointer, in the declaration that contains the one hit (an empty
        // stack between two views, at the edge of a `Spacer`): within `REACH` points, it wins.
        let mut scope = hit.and_then(|h| tree.nodes[h].parent).unwrap_or(picker);
        while scope != picker && !marked(scope) {
            scope = tree.nodes[scope].parent.unwrap_or(picker);
        }
        // The smallest first (an empty stack before a `Spacer` that has no width but a height).
        let flat = self
            .live_nodes(scope)
            .into_iter()
            .skip(1)
            .filter(|&n| {
                let r = tree.nodes[n].rect;
                marked(n)
                    && (r.width() < 1.0 || r.height() < 1.0)
                    && r.inset(veka_foundation::Insets::all(-REACH)).contains(p)
            })
            .rev()
            .min_by(|&a, &b| {
                let size = |n: NodeId| tree.nodes[n].rect.width() + tree.nodes[n].rect.height();
                size(a).total_cmp(&size(b))
            });
        flat.or(hit)
    }

    /// The declarations from `from` up to `picker`: it first, then each one that contains it.
    fn source_chain_from(&self, from: Option<NodeId>, picker: NodeId) -> Vec<crate::views::SourcePos> {
        let mut chain = Vec::new();
        let mut at = from;
        while let Some(n) = at {
            if let Some(pos) = self.tree.nodes[n].source.map(crate::views::PackedSource::pos)
                && !chain.contains(&pos)
            {
                chain.push(pos);
            }
            if n == picker {
                break;
            }
            at = self.tree.nodes[n].parent;
        }
        chain
    }

    /// Where a drop at `p` on the `on_source_drop` view `target` goes: the declaration under it, and the
    /// edge along its parent stack's axis (inside an empty container).
    pub(crate) fn source_drop_target(&self, target: NodeId, p: Point) -> crate::views::SourceDropTarget {
        use crate::views::{DropEdge, SourceDrop, SourceDropTarget};
        let tree = &self.tree;
        let Some(hit) = self.source_hit(target, p) else {
            return SourceDropTarget {
                place: SourceDrop {
                    chain: Vec::new(),
                    edge: DropEdge::Inside,
                },
                rect: None,
                horizontal: false,
            };
        };
        let marked = |n: NodeId| tree.nodes[n].source.is_some();
        // The nodes of the declaration itself: down from it until the next declaration.
        let mut own = vec![hit];
        let mut i = 0;
        let mut children_marked = false;
        while i < own.len() {
            for c in tree.live_children(own[i]) {
                if marked(c) {
                    children_marked = true;
                } else {
                    own.push(c);
                }
            }
            i += 1;
        }
        let container = own
            .iter()
            .any(|&n| CONTAINERS.contains(&tree.nodes[n].prim.name()));
        // The stack it sits in: the nearest stack above it, up to the declaration that contains it.
        let mut horizontal = false;
        let mut at = tree.nodes[hit].parent;
        while let Some(n) = at {
            let name = tree.nodes[n].prim.name();
            if matches!(name, "HStack" | "LazyHStack") {
                horizontal = true;
                break;
            }
            if CONTAINERS.contains(&name) || n == target {
                break;
            }
            at = tree.nodes[n].parent;
        }
        let rect = tree.nodes[hit].rect;
        let edge = if container && !children_marked {
            DropEdge::Inside
        } else {
            let (at, mid) = if horizontal {
                (p.x, rect.x() + rect.width() / 2.0)
            } else {
                (p.y, rect.y() + rect.height() / 2.0)
            };
            if at < mid {
                DropEdge::Before
            } else {
                DropEdge::After
            }
        };
        SourceDropTarget {
            place: SourceDrop {
                chain: self.source_chain_from(Some(hit), target),
                edge,
            },
            rect: Some(rect),
            horizontal,
        }
    }

    /// Undo or Redo that no view with the focus took, to a `TextEditor` under `.window_undo` (the deepest
    /// first). `true` when one took it.
    fn window_undo(&mut self, redo: bool, actions: &mut Vec<crate::Action>) -> bool {
        let mut all = self.live_nodes(self.root);
        all.reverse();
        for id in all {
            let node = &mut self.tree.nodes[id];
            if node.env.disabled || !node.env.window_undo {
                continue;
            }
            let prim = node.prim.clone();
            let env = node.env.clone();
            let r = prim.window_undo(
                &mut EventCx {
                    state: node.state.as_mut(),
                    rect: node.rect,
                    text: &mut self.text,
                    focused: false,
                    env: &env,
                    now: self.now,
                    modifiers: self.modifiers,
                    button: self.button,
                },
                redo,
            );
            if let Some(r) = r
                && self.apply(id, r, actions)
            {
                return true;
            }
        }
        false
    }

    fn standard_command(&mut self, c: veka_foundation::menu::StandardCommand) {
        use veka_foundation::menu::StandardCommand as S;
        if c.is_editing() {
            // As its shortcut, to the view with the focus.
            let shortcut = crate::views::standard_shortcut(c, cfg!(target_os = "macos"))
                .or((c == S::Delete)
                    .then_some((veka_foundation::Key::Delete, veka_foundation::Modifiers::NONE)));
            if let Some((key, modifiers)) = shortcut {
                for pressed in [true, false] {
                    self.handle_event(InputEvent::Key {
                        key,
                        modifiers,
                        pressed,
                        repeat: false,
                    });
                }
            }
            return;
        }
        match c {
            S::Minimize => crate::window::perform_window_action(WindowAction::Minimize),
            S::Zoom => crate::window::perform_window_action(WindowAction::ToggleMaximize),
            S::ToggleFullScreen => crate::window::perform_window_action(WindowAction::ToggleFullscreen),
            S::CloseWindow => crate::window::perform_window_action(WindowAction::Close),
            _ => self.app_commands.push(c),
        }
    }

    /// The commands of the system for the app (Quit, About, Hide…) asked by a line of a menu, to run by the
    /// host.
    pub fn take_app_commands(&mut self) -> Vec<veka_foundation::menu::StandardCommand> {
        std::mem::take(&mut self.app_commands)
    }

    fn start_moving(&mut self, id: NodeId) {
        if !self.moving.contains(&id) {
            self.moving.push(id);
        }
    }

    /// A scroll: to the view that has the current gesture, otherwise from the view under the pointer up to
    /// the root.
    fn scroll(
        &mut self,
        position: Point,
        event: crate::primitive::ScrollEvent,
        actions: &mut Vec<crate::Action>,
    ) {
        use veka_foundation::ScrollPhase;
        let latched = self
            .scroll_latch
            .filter(|&(n, t)| {
                self.tree.nodes.contains_key(n)
                    && match event.phase {
                        ScrollPhase::Began => false,
                        ScrollPhase::Changed | ScrollPhase::Ended => true,
                        // Close notches stay with the same view, even if the content moves below.
                        ScrollPhase::Wheel => self.now - t < 0.3,
                    }
            })
            .map(|(n, _)| n);
        let chain: Vec<NodeId> = match latched {
            Some(n) => vec![n],
            None => {
                let start = self
                    .through_content_shape(self.hit_test(position), position)
                    .or_else(|| self.deepest_at(position))
                    .unwrap_or(self.root);
                std::iter::successors(Some(start), |&n| self.tree.nodes[n].parent).collect()
            }
        };

        for id in chain {
            // `.on_scroll_wheel` takes the wheel unless a `ScrollView` inside it took it first.
            if self
                .wheel(&[id], position, event.delta, event.phase, actions)
                .is_some()
            {
                self.scroll_latch = (event.phase != ScrollPhase::Ended).then_some((id, self.now));
                return;
            }
            let focused = self.tree.focused == Some(id);
            let node = &mut self.tree.nodes[id];
            let prim = node.prim.clone();
            let env = node.env.clone();
            let r = prim.scroll(
                &mut EventCx {
                    state: node.state.as_mut(),
                    rect: node.rect,
                    text: &mut self.text,
                    focused,
                    env: &env,
                    now: self.now,
                    modifiers: self.modifiers,
                    button: self.button,
                },
                &event,
            );
            if r == crate::primitive::ScrollResult::Consumed {
                self.scroll_latch = (event.phase != ScrollPhase::Ended).then_some((id, self.now));
                self.start_moving(id);
                self.needs_paint = true;
                return;
            }
        }
        if event.phase == ScrollPhase::Ended {
            self.scroll_latch = None;
        }
    }

    /// At each frame: the `scroll_to`s asked for, the focus to show, then a step of the views that move.
    fn scroll_frame(&mut self, now: f64) {
        for req in crate::views::take_scroll_requests() {
            let Some(target) = self
                .live_nodes(self.root)
                .into_iter()
                .find(|&n| self.tree.nodes[n].key.as_ref() == Some(&req.key))
            else {
                // A row not built yet (`LazyVStack`): go where it will be.
                let lazy = self.live_nodes(self.root).into_iter().find_map(|n| {
                    let node = &self.tree.nodes[n];
                    node.prim
                        .find_key(node.state.as_ref(), node.layout_rect, &req.key)
                        .map(|r| (n, r))
                });
                if let Some((n, r)) = lazy {
                    self.reveal_from(n, r, req.anchor, req.animated);
                }
                continue;
            };
            self.reveal(target, req.anchor, req.animated);
        }
        if std::mem::take(&mut self.reveal_focus)
            && let Some(f) = self.tree.focused.filter(|f| self.tree.nodes.contains_key(*f))
        {
            self.reveal_part(f, true);
        }
        if let Some(id) = self
            .reveal_cursor
            .take()
            .filter(|id| self.tree.nodes.contains_key(*id))
        {
            self.reveal_part(id, false);
        }
        if self.moving.is_empty() {
            return;
        }
        let mut actions = Vec::new();
        let mut still = Vec::new();
        for id in std::mem::take(&mut self.moving) {
            if !self.tree.nodes.contains_key(id) {
                continue;
            }
            let node = &mut self.tree.nodes[id];
            let prim = node.prim.clone();
            let env = node.env.clone();
            let r = prim.tick(&mut EventCx {
                state: node.state.as_mut(),
                rect: node.rect,
                text: &mut self.text,
                focused: false,
                env: &env,
                now,
                modifiers: self.modifiers,
                button: self.button,
            });
            if r.moved {
                // Only the content of this view moves: it alone is placed again.
                let rect = self.tree.nodes[id].layout_rect;
                self.tree.unplace(id);
                tree::place(&mut self.tree, &mut self.text, id, rect);
                crate::anim::after_layout(&mut self.tree, id, None, now);
                self.revalidate_pointer();
                if self.captured.is_none() && self.in_menu(id) {
                    self.menu_scrolled(&mut actions);
                }
            }
            if r.moved || r.repaint {
                self.needs_paint = true;
            }
            if r.claim {
                self.cancel_others(id);
            }
            actions.extend(r.action);
            if r.active {
                still.push(id);
            }
        }
        // A view may have started moving again in the meantime.
        for id in std::mem::take(&mut self.moving) {
            if !still.contains(&id) {
                still.push(id);
            }
        }
        self.moving = still;
        for a in actions {
            a.call();
        }
    }

    /// The lines of a menu moved under a still pointer: the one it is over now is highlighted.
    fn menu_scrolled(&mut self, actions: &mut Vec<crate::Action>) {
        let Some(position) = self.pointer else {
            return;
        };
        let Some(hit) = self.hit_test(position).filter(|&h| self.in_menu(h)) else {
            return;
        };
        if self.hovered == Some(hit) {
            return;
        }
        if let Some(old) = self.hovered.replace(hit) {
            self.send(old, PointerEvent::Leave, actions);
        }
        self.send(
            hit,
            PointerEvent::Move {
                position,
                inside: true,
            },
            actions,
        );
    }

    /// Scrolls the views that contain `target` to show it (from the nearest to the highest).
    fn reveal(&mut self, target: NodeId, anchor: Option<veka_colora::UnitPoint>, animated: bool) {
        let rect = self.tree.nodes[target].layout_rect;
        self.reveal_from(target, rect, anchor, animated);
    }

    /// Shows the part of the node that it chooses ([`Primitive::reveal_rect`]), or the whole node.
    fn reveal_part(&mut self, target: NodeId, animated: bool) {
        // A menu shows its highlighted line.
        let target = crate::views::highlighted_row(&self.tree, target).unwrap_or(target);
        let node = &self.tree.nodes[target];
        let rect = node
            .prim
            .reveal_rect(node.state.as_ref(), node.layout_rect)
            .unwrap_or(node.layout_rect);
        self.reveal_from(target, rect, None, animated);
    }

    /// Scrolls the views that contain `target` to show `rect` (in window coordinates).
    pub(crate) fn reveal_from(
        &mut self,
        target: NodeId,
        mut rect: Rect,
        anchor: Option<veka_colora::UnitPoint>,
        animated: bool,
    ) {
        let mut n = self.tree.nodes[target].parent;
        while let Some(id) = n {
            n = self.tree.nodes[id].parent;
            let node = &mut self.tree.nodes[id];
            // A layer (a menu, a sheet) is over the window: the page behind does not scroll for it.
            if node.prim.is_overlay() {
                break;
            }
            let Some(st) = node.state.downcast_mut::<crate::views::ScrollState>() else {
                continue;
            };
            let before = st.offset();
            let to = crate::views::reveal_offset(st, rect, anchor);
            let max = st.max_offset();
            let after = veka_foundation::Vector::new(to.x.clamp(0.0, max.x), to.y.clamp(0.0, max.y));
            st.go_to(to, animated);
            if !animated {
                let rect = node.layout_rect;
                self.tree.unplace(id);
                tree::place(&mut self.tree, &mut self.text, id, rect);
                crate::anim::after_layout(&mut self.tree, id, None, self.now);
                self.needs_paint = true;
            }
            self.start_moving(id);
            // The view above shows the scrolling view, at the place where the target will arrive.
            rect = Rect::new(
                rect.x() - (after.x - before.x),
                rect.y() - (after.y - before.y),
                rect.width(),
                rect.height(),
            );
            let view = self.tree.nodes[id].layout_rect;
            rect = rect.intersection(&view).unwrap_or(view);
        }
    }

    fn revalidate_pointer(&mut self) {
        let alive = |tree: &Tree, h: NodeId| tree.nodes.get(h).is_some_and(|n| !n.leaving);
        if self.hovered.is_some_and(|h| !alive(&self.tree, h)) {
            self.hovered = None;
        }
        if self.captured.is_some_and(|h| !alive(&self.tree, h)) {
            self.captured = None;
        }
        self.revalidate_gestures();
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        let root = self.root;
        self.tree.remove(root);
        state::set_waker(self.id, None);
        crate::timeline::forget(self.id);
        crate::undo::forget(self.id);
        crate::storage::set_scene(self.id, None);
        let _ = state::take_dirty(self.id);
    }
}

/// Undo (`Some(false)`) or Redo (`Some(true)`), by its shortcut (as a text field reads it: ⌘Z / Ctrl+Z,
/// with Shift to redo, and Ctrl+Y outside the Mac).
fn undo_shortcut(event: &KeyEvent) -> Option<bool> {
    use veka_foundation::{Key, Modifiers};
    let m = event.modifiers;
    if m.without_shift() != Modifiers::COMMAND {
        return None;
    }
    let shift = m.contains(Modifiers::SHIFT);
    match event.key {
        Key::Character('z' | 'Z') => Some(shift),
        Key::Character('y' | 'Y') if !cfg!(target_os = "macos") && !shift => Some(true),
        _ => None,
    }
}
