//! Les fenêtres dessinées par Veka : zones de déplacement, boutons de fenêtre, barre de titre.
//!
//! Le cœur ne parle pas au système : il décrit des **régions** (voir [`Surface::regions`]) et
//! met les **actions** demandées (réduire, agrandir…) dans une file que l'hôte vide
//! ([`Surface::take_window_actions`]).
//!
//! [`Surface::regions`]: crate::Surface::regions
//! [`Surface::take_window_actions`]: crate::Surface::take_window_actions

#![allow(non_snake_case)]

use std::cell::RefCell;

use veka_foundation::{
    Color, Point, Rect, RegionKind, Screen, Size, Transform2D, WindowAction, WindowControl, WindowLevel,
};
use veka_graphics::{DrawCommand, Shape};

use crate::element::{Action, Element};
use crate::env::{Environment, Font};
use crate::layout::{Axis, Spacer};
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};
use crate::shared::Shared;
use crate::views::{Text, stack};

thread_local! {
    static ACTIONS: RefCell<Vec<WindowAction>> = const { RefCell::new(Vec::new()) };
}

/// Demande une action sur la fenêtre de la vue en cours (pendant un événement ou une action).
pub fn perform_window_action(action: WindowAction) {
    ACTIONS.with(|a| a.borrow_mut().push(action));
}

pub(crate) fn take_actions() -> Vec<WindowAction> {
    ACTIONS.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

/// Une demande faite à l'application : ouvrir ou fermer une fenêtre déclarée par son nom.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowRequest {
    /// `open_window("Reglages")` : l'ouvre, ou la passe devant si elle est déjà ouverte.
    Open(String),
    /// `dismiss_window_id("Reglages")` : la ferme si elle est ouverte.
    Dismiss(String),
    /// `show_window("dock")`.
    Show(String),
    /// `hide_window("dock")`.
    Hide(String),
    /// `set_window_frame("dock", frame)`.
    SetFrame(String, Rect),
    /// `set_window_frame_on("dock", &screen, frame)`: the window, the id of the screen, the frame.
    SetFrameOn(String, String, Rect),
    /// `capture_behind_window("dock", true)`.
    CaptureBehind(String, bool),
}

thread_local! {
    static FORCE_CLOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SCREENS: Shared<Vec<Screen>> = Shared::default();
    static REQUESTS: RefCell<Vec<WindowRequest>> = const { RefCell::new(Vec::new()) };
}

/// Ouvre la fenêtre déclarée sous le nom `id` (`App::window_group`), comme `openWindow(id:)` de
/// SwiftUI. Si elle est déjà ouverte, elle passe devant.
pub fn open_window(id: impl Into<String>) {
    REQUESTS.with(|r| r.borrow_mut().push(WindowRequest::Open(id.into())));
}

/// Ferme la fenêtre de la vue en cours, comme `dismissWindow()` de SwiftUI. Sans passer par
/// `.on_close_request` : c'est l'appel qui confirme la fermeture.
pub fn dismiss_window() {
    FORCE_CLOSE.with(|f| f.set(true));
}

pub(crate) fn take_force_close() -> bool {
    FORCE_CLOSE.with(|f| f.replace(false))
}

/// Ferme la fenêtre déclarée sous le nom `id`, si elle est ouverte (`dismissWindow(id:)`).
pub fn dismiss_window_id(id: impl Into<String>) {
    REQUESTS.with(|r| r.borrow_mut().push(WindowRequest::Dismiss(id.into())));
}

/// Shows the window named `id` again after [`hide_window`], in front of the others, as it was: its views
/// kept their states. Opens it if it is not open, as [`open_window`]. A window made with `activates(false)`
/// comes without taking the keyboard.
pub fn show_window(id: impl Into<String>) {
    REQUESTS.with(|r| r.borrow_mut().push(WindowRequest::Show(id.into())));
}

/// Hides the window named `id` without closing it: its views keep their states, and the app keeps running
/// even with every window hidden. No effect if it is not open.
pub fn hide_window(id: impl Into<String>) {
    REQUESTS.with(|r| r.borrow_mut().push(WindowRequest::Hide(id.into())));
}

/// Starts or stops capturing the screen behind the open window named `id`, for its materials, as
/// `Window::capture_behind`: a setting of the app, for example.
pub fn capture_behind_window(id: impl Into<String>, capture: bool) {
    REQUESTS.with(|r| {
        r.borrow_mut()
            .push(WindowRequest::CaptureBehind(id.into(), capture))
    });
}

/// Moves and sizes the content of the open window named `id`: `frame` is in points, from the top-left corner
/// of the main screen. Never under the window's minimum size.
pub fn set_window_frame(id: impl Into<String>, frame: Rect) {
    REQUESTS.with(|r| r.borrow_mut().push(WindowRequest::SetFrame(id.into(), frame)));
}

/// As [`set_window_frame`], onto `screen`: `frame` is in the coordinates of `screen.frame`. To be preferred
/// with several screens: on Windows, where each has its own scale, a point of the desktop alone may be on
/// two of them.
///
/// ```
/// # use veka_ui::prelude::*;
/// for screen in screens().iter().filter(|s| s.primary) {
///     let f = screen.work_area;
///     set_window_frame_on("dock", screen, Rect::new(f.x(), f.max_y() - 64.0, f.width(), 64.0));
/// }
/// ```
pub fn set_window_frame_on(id: impl Into<String>, screen: &Screen, frame: Rect) {
    let request = WindowRequest::SetFrameOn(id.into(), screen.id.clone(), frame);
    REQUESTS.with(|r| r.borrow_mut().push(request));
}

/// The screens of the computer, the main one first. A view that reads them is evaluated again when they
/// change: a screen plugged in or unplugged, another resolution or scale, a taskbar that moves. Empty in a
/// host that does not say.
pub fn screens() -> Vec<Screen> {
    SCREENS.with(Shared::get)
}

/// Gives the core the screens (the host). True if they changed.
pub fn set_screens(screens: Vec<Screen>) -> bool {
    SCREENS.with(|s| {
        let changed = s.with_untracked(|old| *old != screens);
        if changed {
            s.set(screens);
        }
        changed
    })
}

/// Whether a view, or code run on the main thread, asked for something since [`take_window_requests`].
pub fn has_window_requests() -> bool {
    REQUESTS.with(|r| !r.borrow().is_empty())
}

/// Les demandes faites depuis le dernier appel, à traiter par l'hôte.
pub fn take_window_requests() -> Vec<WindowRequest> {
    REQUESTS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// `WindowAction::Minimize.perform()`.
pub trait WindowActionExt {
    fn perform(self);
}

impl WindowActionExt for WindowAction {
    fn perform(self) {
        perform_window_action(self);
    }
}

// --- Zone de déplacement -----------------------------------------------------------------------

/// `.window_drag_area()` : la zone déplace la fenêtre.
#[derive(Clone, Debug)]
pub struct WindowDragArea;

impl Primitive for WindowDragArea {
    fn name(&self) -> &'static str {
        "windowDragArea"
    }

    fn window_region(&self) -> Option<RegionKind> {
        Some(RegionKind::Drag)
    }
}

// --- What is behind the window -----------------------------------------------------------------

/// `.behind_window(image, frame)`: see [`Element::behind_window`].
#[derive(Clone, Debug)]
pub struct BehindWindow {
    pub image: veka_graphics::Image,
    /// In points on the screen.
    pub frame: Rect,
}

/// `image`, at `frame` on the screen, behind a window whose content is at `origin`.
pub(crate) fn behind(image: &veka_graphics::Image, frame: Rect, origin: Point) -> veka_graphics::Behind {
    veka_graphics::Behind {
        image: image.clone(),
        rect: Rect::new(
            frame.x() - origin.x,
            frame.y() - origin.y,
            frame.width(),
            frame.height(),
        ),
        around: None,
    }
}

impl Primitive for BehindWindow {
    fn name(&self) -> &'static str {
        "behindWindow"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let list = cx.list();
        list.behind = Some(behind(&self.image, self.frame, list.origin));
        cx.paint_children();
    }
}

// --- Bouton de fenêtre sur n'importe quelle vue ------------------------------------------------

/// `.window_control(c)` : la vue devient le bouton `c` de la fenêtre. Ses enfants ne reçoivent
/// plus le pointeur.
#[derive(Clone, Debug)]
pub struct WindowControlArea {
    pub control: WindowControl,
}

/// Survol et appui d'un bouton de fenêtre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowButtonState {
    pub hovered: bool,
    pub pressed: bool,
    pub tracking: bool,
}

fn button_pointer(control: WindowControl, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
    let preview = cx.env.window_preview;
    let st = cx.state::<WindowButtonState>();
    let before = *st;
    let mut action = None;
    match event {
        PointerEvent::Move { inside, .. } => {
            st.hovered = inside;
            st.pressed = st.tracking && inside;
        }
        PointerEvent::Down { .. } => {
            st.tracking = true;
            st.pressed = true;
            st.hovered = true;
        }
        PointerEvent::Up { inside, .. } => {
            if st.tracking && inside && !preview {
                action = Some(Action::new(move || perform_window_action(control.action())));
            }
            st.tracking = false;
            st.pressed = false;
            st.hovered = inside;
        }
        PointerEvent::Leave => {
            st.hovered = false;
            st.pressed = false;
        }
    }
    let after = *st;
    EventResult {
        handled: true,
        repaint: before != after,
        action,
        animate: false,
        reveal: false,
        ..Default::default()
    }
}

impl Primitive for WindowControlArea {
    fn name(&self) -> &'static str {
        "windowControl"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<WindowButtonState>::default()
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn hit_children(&self) -> bool {
        false
    }

    fn window_region(&self) -> Option<RegionKind> {
        Some(RegionKind::Control(self.control))
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        button_pointer(self.control, cx, event)
    }
}

impl Element {
    /// La vue déplace la fenêtre quand on la tire (double-clic : agrandir / restaurer).
    /// Les vues interactives qu'elle contient (boutons…) restent cliquables.
    pub fn window_drag_area(self) -> Element {
        self.wrap(WindowDragArea)
    }

    /// Gives the picture of what is behind the window, so that the glass, the Abstract Waves and the blurred
    /// materials of a transparent window bend it as they bend the views behind them. `frame` is where the
    /// picture lies, in points on the screen: a screen's `frame` for a picture of that whole screen. The
    /// picture stays in place when the window moves. It shows only through a material: elsewhere the window
    /// stays transparent.
    ///
    /// Any image works, and a live one follows what it shows (an app that draws the desktop has it at hand; no
    /// permission to record the screen is asked). Put it once, on the root view of the window. In a host, which
    /// does not say where its window is, `frame` is in points of the view.
    pub fn behind_window(self, image: &veka_graphics::Image, frame: Rect) -> Element {
        self.wrap(BehindWindow {
            image: image.clone(),
            frame,
        })
    }

    /// La vue devient le bouton `control` de la fenêtre.
    pub fn window_control(self, control: WindowControl) -> Element {
        self.wrap(WindowControlArea { control })
    }
}

// --- Boutons de la barre prête à l'emploi -----------------------------------------------------

/// Style des boutons et de la barre : celui de Windows (à droite) ou de macOS (feux, à gauche).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBarStyle {
    Windows,
    Mac,
}

impl TitleBarStyle {
    /// Le style du système pour lequel Veka est compilé.
    pub const fn native() -> Self {
        if cfg!(target_os = "macos") {
            TitleBarStyle::Mac
        } else {
            TitleBarStyle::Windows
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "windows" => Some(TitleBarStyle::Windows),
            "mac" => Some(TitleBarStyle::Mac),
            _ => None,
        }
    }
}

/// Un bouton de fenêtre dessiné par Veka (icône de Windows ou feu de macOS).
#[derive(Clone, Debug)]
pub struct WindowButtonPrim {
    pub control: WindowControl,
    pub style: TitleBarStyle,
}

const WIN_BUTTON: Size = Size::new(46.0, 32.0);
const MAC_LIGHT: f32 = 12.0;

impl Primitive for WindowButtonPrim {
    fn name(&self) -> &'static str {
        "WindowButton"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<WindowButtonState>::default()
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        match self.style {
            TitleBarStyle::Windows => WIN_BUTTON,
            TitleBarStyle::Mac => Size::new(MAC_LIGHT, MAC_LIGHT),
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(match self.style {
            TitleBarStyle::Windows => Shape::Rectangle,
            TitleBarStyle::Mac => Shape::Circle,
        })
    }

    fn window_region(&self) -> Option<RegionKind> {
        Some(RegionKind::Control(self.control))
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        button_pointer(self.control, cx, event)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<WindowButtonState>();
        let env = cx.env().clone();
        match self.style {
            TitleBarStyle::Windows => paint_windows_button(cx, rect, self.control, st, &env),
            TitleBarStyle::Mac => paint_mac_light(cx, rect, self.control, st, &env),
        }
    }
}

fn paint_windows_button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    control: WindowControl,
    st: WindowButtonState,
    env: &Environment,
) {
    let close = control == WindowControl::Close;
    let fg = env.color(&env.foreground);
    let background = match (close, st.pressed, st.hovered) {
        (true, true, _) => Some(env.adjusted(Color::hex(0xF1707A))),
        (true, false, true) => Some(env.adjusted(Color::hex(0xE81123))),
        (false, true, _) => Some(fg.with_alpha(0.12)),
        (false, false, true) => Some(fg.with_alpha(0.07)),
        _ => None,
    };
    if let Some(b) = background {
        cx.list().fill(Shape::Rectangle, rect, b);
    }
    let ink = if close && st.hovered {
        env.adjusted(Color::White)
    } else {
        fg
    };
    let behind = background.unwrap_or(env.color(&env.background));
    paint_windows_glyph(cx.list(), rect, control, ink, behind, env);
}

/// The glyph of a Windows-style button: −, □ (two squares to restore), ×. `behind`: the color under
/// it, which hides the back square of « restore ».
fn paint_windows_glyph(
    list: &mut veka_graphics::DrawList,
    rect: Rect,
    control: WindowControl,
    ink: Color,
    behind: Color,
    env: &Environment,
) {
    let c = rect.center();
    match control {
        WindowControl::Minimize => {
            list.fill(Shape::Rectangle, Rect::new(c.x - 5.0, c.y - 0.5, 10.0, 1.0), ink);
        }
        WindowControl::Maximize | WindowControl::Fullscreen => {
            if env.window.maximized || env.window.fullscreen {
                // Restaurer : deux carrés décalés.
                list.stroke(
                    Shape::Rectangle,
                    Rect::new(c.x - 3.0, c.y - 5.0, 8.0, 8.0),
                    ink,
                    1.0,
                );
                list.fill(
                    Shape::Rectangle,
                    Rect::new(c.x - 5.0, c.y - 3.0, 8.0, 8.0),
                    behind,
                );
                list.stroke(
                    Shape::Rectangle,
                    Rect::new(c.x - 5.0, c.y - 3.0, 8.0, 8.0),
                    ink,
                    1.0,
                );
            } else {
                list.stroke(
                    Shape::Rectangle,
                    Rect::new(c.x - 5.0, c.y - 5.0, 10.0, 10.0),
                    ink,
                    1.0,
                );
            }
        }
        WindowControl::Close => {
            for angle in [45.0_f32, -45.0] {
                let t = Transform2D::translation(-c.x, -c.y)
                    .then(&Transform2D::rotation(angle.to_radians()))
                    .then(&Transform2D::translation(c.x, c.y));
                list.push(DrawCommand::PushTransform(t));
                list.fill(Shape::Rectangle, Rect::new(c.x - 7.0, c.y - 0.5, 14.0, 1.0), ink);
                list.push(DrawCommand::PopTransform);
            }
        }
    }
}

fn paint_mac_light(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    control: WindowControl,
    st: WindowButtonState,
    env: &Environment,
) {
    let base = if env.window.active || st.hovered {
        match control {
            WindowControl::Close => Color::hex(0xFF5F57),
            WindowControl::Minimize => Color::hex(0xFEBC2E),
            WindowControl::Maximize | WindowControl::Fullscreen => Color::hex(0x28C840),
        }
    } else {
        Color::hex(0xDDDDDD)
    };
    let color = if st.pressed {
        base.mix(Color::Black, 0.2)
    } else {
        base
    };
    cx.list().fill(Shape::Circle, rect, env.adjusted(color));
    cx.list().stroke(
        Shape::Circle,
        rect,
        env.adjusted(Color::Black.with_alpha(0.12)),
        0.5,
    );
    if st.hovered {
        paint_mac_glyph(cx, rect, control, env, 1.0);
    }
}

/// Le symbole sombre qu'affiche un feu de macOS au survol : ×, −, ou les deux flèches du plein écran
/// (vers le centre pour en sortir). `alpha` : son apparition.
fn paint_mac_glyph(cx: &mut PaintCx<'_>, rect: Rect, control: WindowControl, env: &Environment, alpha: f32) {
    let ink = env.adjusted(Color::Black.with_alpha(0.55 * alpha));
    let exit = env.window.fullscreen;
    let c = rect.center();
    let s = rect.size.width / 12.0;
    let list = cx.list();
    let rotated = |list: &mut veka_graphics::DrawList, angle: f32, r: Rect| {
        let t = Transform2D::translation(-c.x, -c.y)
            .then(&Transform2D::rotation(angle.to_radians()))
            .then(&Transform2D::translation(c.x, c.y));
        list.push(DrawCommand::PushTransform(t));
        list.fill(Shape::Rectangle, r, ink);
        list.push(DrawCommand::PopTransform);
    };
    match control {
        WindowControl::Close => {
            for angle in [45.0_f32, -45.0] {
                rotated(
                    list,
                    angle,
                    Rect::new(c.x - 3.5 * s, c.y - 0.6 * s, 7.0 * s, 1.2 * s),
                );
            }
        }
        WindowControl::Minimize => {
            list.fill(
                Shape::Rectangle,
                Rect::new(c.x - 3.5 * s, c.y - 0.6 * s, 7.0 * s, 1.2 * s),
                ink,
            );
        }
        WindowControl::Maximize => {
            list.fill(
                Shape::Rectangle,
                Rect::new(c.x - 3.5 * s, c.y - 0.6 * s, 7.0 * s, 1.2 * s),
                ink,
            );
            list.fill(
                Shape::Rectangle,
                Rect::new(c.x - 0.6 * s, c.y - 3.5 * s, 1.2 * s, 7.0 * s),
                ink,
            );
        }
        WindowControl::Fullscreen => {
            // Deux triangles pleins, en haut à gauche et en bas à droite, comme les flèches d'Apple :
            // pointés vers les coins pour entrer en plein écran, vers le centre pour en sortir.
            let k = 3.3 * s;
            let g = if exit { 0.5 * s } else { 0.35 * s };
            let mut path = veka_graphics::Path::new();
            for d in [-1.0_f32, 1.0] {
                // The right angle of the triangle, and its two other corners.
                let (corner, a, b) = if exit {
                    let o = veka_foundation::Point::new(c.x + d * g, c.y + d * g);
                    (
                        o,
                        veka_foundation::Point::new(o.x + d * k, o.y),
                        veka_foundation::Point::new(o.x, o.y + d * k),
                    )
                } else {
                    let o = veka_foundation::Point::new(c.x + d * (g + k), c.y + d * (g + k));
                    (
                        o,
                        veka_foundation::Point::new(o.x - d * k, o.y),
                        veka_foundation::Point::new(o.x, o.y - d * k),
                    )
                };
                path.move_to(corner).line_to(a).line_to(b).close();
            }
            list.fill_path(std::sync::Arc::new(path), ink, veka_graphics::FillRule::NonZero);
        }
    }
}

/// Un bouton de fenêtre au style du système.
pub fn WindowButton(control: WindowControl) -> Element {
    WindowButtonWith(control, TitleBarStyle::native())
}

/// Un bouton de fenêtre au style donné.
pub fn WindowButtonWith(control: WindowControl, style: TitleBarStyle) -> Element {
    Element::new(WindowButtonPrim { control, style }, vec![])
}

// --- Les trois boutons ensemble ----------------------------------------------------------------

/// The size of a traffic light and the gap between two (macOS).
const MAC_GAP: f32 = 8.0;

/// Whether `c` is the zoom button (green light, maximize).
fn is_zoom(c: WindowControl) -> bool {
    matches!(c, WindowControl::Maximize | WindowControl::Fullscreen)
}

/// What a click on the zoom button does: on macOS full screen, or maximize with ⌥ held (and the other
/// way round when `Maximize` was asked); on Windows maximize.
fn zoom_control(asked: WindowControl, style: TitleBarStyle, alt: bool) -> WindowControl {
    match (style, asked, alt) {
        (TitleBarStyle::Windows, ..) => WindowControl::Maximize,
        (TitleBarStyle::Mac, WindowControl::Fullscreen, true) => WindowControl::Maximize,
        (TitleBarStyle::Mac, WindowControl::Maximize, true) => WindowControl::Fullscreen,
        (TitleBarStyle::Mac, c, _) => c,
    }
}

/// The buttons of a window, together (`WindowControls`): the macOS traffic lights (close, minimize, zoom,
/// on the left) or the Windows buttons (minimize, maximize, close, on the right).
///
/// Its children are invisible places that tell the system where each button is (Windows 11 shows its
/// Snap Layouts over maximize); the group takes the pointer and paints the buttons, because on macOS they
/// react together: the pointer over one shows the glyphs of all three.
#[derive(Clone)]
pub struct WindowControlsPrim {
    pub style: TitleBarStyle,
    /// The buttons shown, in their order on screen.
    pub controls: Vec<WindowControl>,
    /// Instead of acting on the window, the action is given here (a preview, as in the studio).
    pub on_action: Option<std::rc::Rc<dyn Fn(WindowAction)>>,
}

impl std::fmt::Debug for WindowControlsPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowControlsPrim")
            .field("style", &self.style)
            .field("controls", &self.controls)
            .finish()
    }
}

/// The state of the group: where the pointer is, the press, ⌥, and the animations of Abstract Waves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowControlsState {
    /// The pointer is over the group.
    pub inside: bool,
    /// The button under the pointer.
    pub hovered: Option<usize>,
    /// The button pressed, while the pointer stays on it.
    pub pressed: Option<usize>,
    /// The button that received the press.
    pub tracking: Option<usize>,
    /// ⌥ (Alt) is held: the green light maximizes instead of going full screen.
    pub alt: bool,
    /// Abstract Waves: how far each button is pressed in, and how much the group is lit (0 to 1), eased.
    press: [f32; 3],
    hover: f32,
    last: Option<f64>,
}

/// One button's place: a region for the system, nothing drawn.
#[derive(Clone, Debug)]
struct WindowControlSlot {
    control: WindowControl,
}

impl Primitive for WindowControlSlot {
    fn name(&self) -> &'static str {
        "windowControlSlot"
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        Size::ZERO
    }

    fn window_region(&self) -> Option<RegionKind> {
        Some(RegionKind::Control(self.control))
    }
}

impl WindowControlsPrim {
    fn button_size(&self) -> Size {
        match self.style {
            TitleBarStyle::Windows => WIN_BUTTON,
            TitleBarStyle::Mac => Size::new(MAC_LIGHT, MAC_LIGHT),
        }
    }

    fn gap(&self) -> f32 {
        match self.style {
            TitleBarStyle::Windows => 0.0,
            TitleBarStyle::Mac => MAC_GAP,
        }
    }

    /// The rectangle of button `i` in the group's `rect`.
    fn button_rect(&self, rect: Rect, i: usize) -> Rect {
        let b = self.button_size();
        let y = rect.y() + (rect.height() - b.height) * 0.5;
        Rect::new(rect.x() + i as f32 * (b.width + self.gap()), y, b.width, b.height)
    }

    /// The button under `p`.
    fn button_at(&self, rect: Rect, p: veka_foundation::Point) -> Option<usize> {
        (0..self.controls.len()).find(|&i| {
            let r = self.button_rect(rect, i);
            match self.style {
                TitleBarStyle::Windows => r.contains(p),
                // The light and a little around it: it is small.
                TitleBarStyle::Mac => {
                    let c = r.center();
                    (p.x - c.x).hypot(p.y - c.y) <= MAC_LIGHT * 0.5 + 2.0
                }
            }
        })
    }

    /// Button `i` can be clicked.
    fn enabled(&self, env: &Environment, i: usize) -> bool {
        !env.disabled && !(is_zoom(self.controls[i]) && !env.window.resizable)
    }

    fn act(&self, control: WindowControl) -> Action {
        let action = control.action();
        match &self.on_action {
            Some(f) => {
                let f = f.clone();
                Action::new(move || f(action))
            }
            None => Action::new(move || perform_window_action(action)),
        }
    }
}

impl Primitive for WindowControlsPrim {
    fn name(&self) -> &'static str {
        "WindowControls"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<WindowControlsState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        for c in cx.children() {
            cx.measure(c, Proposal::exact(self.button_size()));
        }
        let n = self.controls.len() as f32;
        let b = self.button_size();
        Size::new((n * b.width + (n - 1.0).max(0.0) * self.gap()).max(0.0), b.height)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for (i, c) in cx.children().into_iter().enumerate() {
            cx.place(c, self.button_rect(rect, i));
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn hit_children(&self) -> bool {
        false
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let rect = cx.rect();
        let env = cx.env().clone();
        let alt = cx.modifiers().contains(veka_foundation::Modifiers::ALT);
        let st = cx.state::<WindowControlsState>();
        let before = *st;
        st.alt = alt;
        let mut action = None;
        match event {
            PointerEvent::Move { position, inside } => {
                st.inside = inside;
                st.hovered = if inside {
                    self.button_at(rect, position)
                } else {
                    None
                };
                st.pressed = st.tracking.filter(|&t| st.hovered == Some(t));
            }
            PointerEvent::Down { position } => {
                st.inside = true;
                st.hovered = self.button_at(rect, position);
                st.tracking = st.hovered.filter(|&i| self.enabled(&env, i));
                st.pressed = st.tracking;
            }
            PointerEvent::Up { position, inside } => {
                let at = if inside {
                    self.button_at(rect, position)
                } else {
                    None
                };
                if let Some(i) = st.tracking.filter(|&t| at == Some(t)) {
                    let mut c = self.controls[i];
                    if is_zoom(c) {
                        c = zoom_control(c, self.style, alt);
                    }
                    // In a window preview, the buttons act on nothing (unless they say what to do).
                    if self.on_action.is_some() || !env.window_preview {
                        action = Some(self.act(c));
                    }
                }
                st.tracking = None;
                st.pressed = None;
                st.inside = inside;
                st.hovered = at;
            }
            PointerEvent::Leave => {
                st.inside = false;
                st.hovered = None;
                st.pressed = None;
            }
        }
        let after = *st;
        let waves = env.waves_controls() && !env.reduces_motion();
        let moved = before.pressed != after.pressed || before.inside != after.inside;
        if !waves {
            snap(st);
        } else if moved {
            st.last = None;
        }
        EventResult {
            handled: true,
            repaint: before != *st,
            action,
            animate: waves && moved,
            ..Default::default()
        }
    }

    fn modifiers_changed(&self, cx: &mut EventCx<'_>) -> EventResult {
        let alt = cx.modifiers().contains(veka_foundation::Modifiers::ALT);
        let st = cx.state::<WindowControlsState>();
        let changed = st.alt != alt;
        st.alt = alt;
        EventResult {
            repaint: changed,
            ..Default::default()
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let st = cx.state::<WindowControlsState>();
        let dt = (now - st.last.unwrap_or(now - 1.0 / 60.0)).clamp(0.0, 0.1) as f32;
        st.last = Some(now);
        let mut active = false;
        let mut ease = |v: &mut f32, target: f32, speed_in: f32, speed_out: f32| {
            let speed = if target > *v { speed_in } else { speed_out };
            *v += (target - *v) * (1.0 - (-speed * dt).exp());
            if (target - *v).abs() > 0.002 {
                active = true;
            } else {
                *v = target;
            }
        };
        for i in 0..3 {
            let target = if st.pressed == Some(i) { 1.0 } else { 0.0 };
            ease(&mut st.press[i], target, 22.0, 10.0);
        }
        let target = if st.inside { 1.0 } else { 0.0 };
        ease(&mut st.hover, target, 18.0, 12.0);
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<WindowControlsState>();
        let env = cx.env().clone();
        // Without Abstract Waves (or its animations), the state is shown as it is.
        let mut shown = st;
        if !env.waves_controls() || env.reduces_motion() {
            snap(&mut shown);
        }
        for (i, &control) in self.controls.iter().enumerate() {
            let r = self.button_rect(rect, i);
            let enabled = self.enabled(&env, i);
            // The glyph of the zoom button follows ⌥ while the pointer is on the group.
            let glyph = if is_zoom(control) {
                zoom_control(control, self.style, st.alt)
            } else {
                control
            };
            match self.style {
                TitleBarStyle::Mac => paint_group_light(cx, r, glyph, &shown, i, enabled, &env),
                TitleBarStyle::Windows => paint_group_caption(cx, r, glyph, &shown, i, enabled, &env),
            }
        }
    }
}

/// The eased values at their targets (no animation).
fn snap(st: &mut WindowControlsState) {
    for i in 0..3 {
        st.press[i] = if st.pressed == Some(i) { 1.0 } else { 0.0 };
    }
    st.hover = if st.inside { 1.0 } else { 0.0 };
    st.last = None;
}

fn mac_color(control: WindowControl) -> Color {
    match control {
        WindowControl::Close => Color::hex(0xFF5F57),
        WindowControl::Minimize => Color::hex(0xFEBC2E),
        WindowControl::Maximize | WindowControl::Fullscreen => Color::hex(0x28C840),
    }
}

/// A traffic light of the group: its color while the window is active or the pointer is on the group,
/// gray otherwise or when it is disabled; the glyphs of all three while the pointer is on the group.
fn paint_group_light(
    cx: &mut PaintCx<'_>,
    r: Rect,
    glyph: WindowControl,
    st: &WindowControlsState,
    i: usize,
    enabled: bool,
    env: &Environment,
) {
    let lit = enabled && (env.window.active || st.inside);
    if env.waves_controls() {
        let color = if lit {
            mac_color(glyph)
        } else {
            crate::views::waves_window_light_off(env)
        };
        crate::views::waves_window_light(
            cx,
            r,
            color,
            lit,
            if lit { st.hover } else { 0.0 },
            st.press[i],
            enabled,
        );
        if enabled && st.hover > 0.0 {
            let grow = crate::views::WINDOW_LIGHT_GROW
                * crate::control_tuning::Tune::of(&env.control_tuning, crate::ControlKind::WindowButton).grow;
            paint_mac_glyph(cx, grown_by(r, grow * st.press[i]), glyph, env, st.hover);
        }
    } else {
        let base = if lit {
            mac_color(glyph)
        } else {
            Color::hex(0xDDDDDD)
        };
        let color = if st.pressed == Some(i) {
            base.mix(Color::Black, 0.2)
        } else {
            base
        };
        cx.list().fill(Shape::Circle, r, env.adjusted(color));
        cx.list()
            .stroke(Shape::Circle, r, env.adjusted(Color::Black.with_alpha(0.12)), 0.5);
        if enabled && st.inside {
            paint_mac_glyph(cx, r, glyph, env, 1.0);
        }
    }
}

fn grown_by(r: Rect, by: f32) -> Rect {
    r.inset(veka_foundation::Insets::all(-by))
}

/// A Windows button of the group.
fn paint_group_caption(
    cx: &mut PaintCx<'_>,
    r: Rect,
    control: WindowControl,
    st: &WindowControlsState,
    i: usize,
    enabled: bool,
    env: &Environment,
) {
    let close = control == WindowControl::Close;
    // As on Windows: while a button is held, the others do not light up under the pointer.
    let hovered = enabled && st.hovered == Some(i) && st.tracking.is_none_or(|t| t == i);
    let fg = env.color(&env.foreground);
    let fg = if enabled { fg } else { fg.with_alpha(fg.a * 0.35) };
    if env.waves_controls() {
        crate::views::waves_window_caption(cx, r, close, hovered, st.press[i]);
        let ink = if close && hovered {
            env.adjusted(Color::White)
        } else {
            fg
        };
        let behind = if close && hovered {
            env.adjusted(Color::hex(0xE81123))
        } else {
            env.color(&env.background)
        };
        paint_windows_glyph(cx.list(), r, control, ink, behind, env);
    } else {
        let b = WindowButtonState {
            hovered,
            pressed: enabled && st.pressed == Some(i),
            tracking: false,
        };
        let b = if enabled { b } else { WindowButtonState::default() };
        if enabled {
            paint_windows_button(cx, r, control, b, env);
        } else {
            paint_windows_glyph(cx.list(), r, control, fg, env.color(&env.background), env);
        }
    }
}

/// The buttons of the window, together, in the style of the system: the traffic lights of macOS (close,
/// minimize, zoom) or the buttons of Windows (minimize, maximize, close). Put them in your own title bar,
/// in a window with `Chrome::custom()`.
pub fn WindowControls() -> Element {
    WindowControlsWith(TitleBarStyle::native())
}

/// Like [`WindowControls`], in the style given.
pub fn WindowControlsWith(style: TitleBarStyle) -> Element {
    WindowControlsOf(
        style,
        [
            WindowControl::Close,
            WindowControl::Minimize,
            WindowControl::Fullscreen,
        ],
    )
}

/// Like [`WindowControls`], with only some buttons (`Close`, `Minimize`, and `Fullscreen` or `Maximize`
/// for the zoom button), placed in the order of the style.
pub fn WindowControlsOf(style: TitleBarStyle, controls: impl IntoIterator<Item = WindowControl>) -> Element {
    let prim = window_controls(style, controls, None);
    let slots = prim
        .controls
        .iter()
        .map(|&control| Element::new(WindowControlSlot { control }, vec![]))
        .collect();
    Element::new(prim, slots)
}

/// `WindowControls` whose clicks are given to `on_action` instead of the window: a preview of the buttons
/// (the Abstract Waves Studio).
#[doc(hidden)]
pub fn WindowControlsPreview(style: TitleBarStyle, on_action: impl Fn(WindowAction) + 'static) -> Element {
    let prim = window_controls(
        style,
        [
            WindowControl::Close,
            WindowControl::Minimize,
            WindowControl::Fullscreen,
        ],
        Some(std::rc::Rc::new(on_action)),
    );
    let slots = prim
        .controls
        .iter()
        .map(|&control| Element::new(WindowControlSlot { control }, vec![]))
        .collect();
    Element::new(prim, slots)
}

fn window_controls(
    style: TitleBarStyle,
    controls: impl IntoIterator<Item = WindowControl>,
    on_action: Option<std::rc::Rc<dyn Fn(WindowAction)>>,
) -> WindowControlsPrim {
    let asked: Vec<WindowControl> = controls.into_iter().collect();
    // The zoom button asked: `Fullscreen` or `Maximize` (the last one wins).
    let zoom = asked.iter().rev().copied().find(|&c| is_zoom(c));
    let has = |c: WindowControl| asked.contains(&c);
    let mut ordered = Vec::new();
    match style {
        TitleBarStyle::Mac => {
            ordered.extend(has(WindowControl::Close).then_some(WindowControl::Close));
            ordered.extend(has(WindowControl::Minimize).then_some(WindowControl::Minimize));
            ordered.extend(zoom);
        }
        TitleBarStyle::Windows => {
            ordered.extend(has(WindowControl::Minimize).then_some(WindowControl::Minimize));
            ordered.extend(zoom.map(|_| WindowControl::Maximize));
            ordered.extend(has(WindowControl::Close).then_some(WindowControl::Close));
        }
    }
    WindowControlsPrim {
        style,
        controls: ordered,
        on_action,
    }
}

// --- Barre de titre ---------------------------------------------------------------------------

/// Le fond et le comportement de la barre de titre : zone de déplacement, texte atténué quand la
/// fenêtre n'est pas active.
#[derive(Clone, Debug)]
pub struct TitleBarPrim {
    pub style: TitleBarStyle,
}

impl Primitive for TitleBarPrim {
    fn name(&self) -> &'static str {
        "TitleBar"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        if !env.window.active {
            // Sans les réglages de couleur : ils seront appliqués une fois, au dessin.
            let raw = veka_colora::Palette {
                matrix: &veka_colora::ColorMatrix::IDENTITY,
                ..env.palette()
            };
            let (fg, bg) = (raw.color(&env.foreground), raw.color(&env.background));
            env.foreground = veka_colora::Paint::Solid(fg.mix(bg, 0.55));
        }
        env.font = Font::Footnote;
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let height = match self.style {
            TitleBarStyle::Windows => WIN_BUTTON.height,
            TitleBarStyle::Mac => 28.0,
        };
        for c in cx.children() {
            cx.measure(c, Proposal::new(p.width, Some(height)));
        }
        Size::new(p.width.unwrap_or(0.0), height)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            cx.place(c, rect);
        }
    }

    fn window_region(&self) -> Option<RegionKind> {
        Some(RegionKind::Drag)
    }
}

/// Une barre de titre prête à l'emploi : titre et boutons placés comme sur le système
/// (à droite sur Windows, feux à gauche sur macOS). Elle déplace la fenêtre.
pub fn TitleBar(title: impl Into<String>) -> Element {
    TitleBarWith(title, TitleBarStyle::native())
}

/// Comme [`TitleBar`], avec un style imposé.
pub fn TitleBarWith(title: impl Into<String>, style: TitleBarStyle) -> Element {
    let title: String = title.into();
    let content = match style {
        TitleBarStyle::Windows => stack(
            Axis::Horizontal,
            Some(0.0),
            vec![
                // The menus of `.commands`, drawn in the title bar (the bar of macOS is the system's).
                crate::views::MenuBarWith(false).padding_hv(4.0, 0.0),
                Text(title).padding_hv(12.0, 0.0),
                Element::new(Spacer { min_length: 0.0 }, vec![]),
                WindowControlsWith(style),
            ],
        ),
        TitleBarStyle::Mac => stack(
            Axis::Depth,
            None,
            vec![
                Text(title),
                stack(
                    Axis::Horizontal,
                    Some(8.0),
                    vec![
                        WindowControlsWith(style),
                        Element::new(Spacer { min_length: 0.0 }, vec![]),
                    ],
                )
                .padding_hv(12.0, 0.0),
            ],
        ),
    };
    Element::new(TitleBarPrim { style }, vec![content])
}

// --- Window previews --------------------------------------------------------------------------

/// The decoration of a previewed window, as `chrome:` of a `.vk` window (`Chrome` of the platform).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PreviewChrome {
    /// The title bar and buttons of the system (drawn by Veka in the style of the platform).
    #[default]
    System,
    /// No title bar: macOS keeps the traffic lights over the content, Windows keeps the border.
    Hidden,
    /// The app draws everything (its own title bar, `WindowControls`…).
    Custom,
    /// Like `Custom`, and what the app does not draw shows what is behind the window.
    Transparent,
}

/// The material of the system behind a previewed window (`backdrop:`), drawn as a plain window background:
/// the desktop is not there to show through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PreviewBackdrop {
    #[default]
    None,
    Mica,
    MicaAlt,
    Acrylic,
}

/// A window as `WindowPreview` draws it: the settings of a `.vk` `window`, and the platform to imitate.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewWindow {
    pub title: String,
    /// The size of the content, in points (as `width:` and `height:`).
    pub size: Size,
    /// `minWidth:` and `minHeight:` (zero: none).
    pub min_size: Size,
    pub resizable: bool,
    pub chrome: PreviewChrome,
    pub backdrop: PreviewBackdrop,
    /// `level:`, `activates:`, `inTaskSwitcher:`, `visible:`, `x:` and `y:`: for the real window, a
    /// preview does not show them.
    pub level: WindowLevel,
    pub activates: bool,
    pub in_task_switcher: bool,
    pub visible: bool,
    /// `captureBehind:`.
    pub capture_behind: bool,
    pub position: Option<Point>,
    /// The look of the title bar and its buttons.
    pub style: TitleBarStyle,
}

impl PreviewWindow {
    /// A window of 480 × 320 points with the title bar of the system, in the style of this platform (the
    /// defaults of a `.vk` window).
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: crate::localization::localized(title.into()),
            size: Size::new(480.0, 320.0),
            min_size: Size::ZERO,
            resizable: true,
            chrome: PreviewChrome::System,
            backdrop: PreviewBackdrop::None,
            level: WindowLevel::Normal,
            activates: true,
            in_task_switcher: true,
            visible: true,
            capture_behind: false,
            position: None,
            style: TitleBarStyle::native(),
        }
    }

    /// This window, no larger than `room` with its title bar, down to its minimum size.
    #[must_use]
    pub fn fitting(mut self, room: Size) -> Self {
        let bar = match (self.chrome, self.style) {
            (PreviewChrome::System, TitleBarStyle::Windows) => WIN_BUTTON.height,
            (PreviewChrome::System, TitleBarStyle::Mac) => MAC_BAR,
            _ => 0.0,
        };
        self.size = self.clamp(Size::new(
            self.size.width.min(room.width),
            self.size.height.min(room.height - bar),
        ));
        self
    }

    /// `size` within the minimum size (and at least 1 point).
    pub fn clamp(&self, size: Size) -> Size {
        Size::new(
            size.width.max(self.min_size.width).max(1.0),
            size.height.max(self.min_size.height).max(1.0),
        )
    }
}

/// Puts `env.window_preview` on the subtree, with the state of the previewed window.
#[derive(Clone, Debug)]
struct WindowPreviewScope {
    resizable: bool,
}

impl Primitive for WindowPreviewScope {
    fn name(&self) -> &'static str {
        "windowPreview"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.window_preview = true;
        env.window = veka_foundation::WindowInfo {
            maximized: false,
            fullscreen: false,
            active: true,
            resizable: self.resizable,
        };
        true
    }
}

/// The resize handle of a window preview: it takes clicks while a `.source_picker` picks.
#[derive(Clone, Debug)]
struct PreviewGrip;

impl Primitive for PreviewGrip {
    fn name(&self) -> &'static str {
        "windowPreviewGrip"
    }

    fn passes_source_picking(&self) -> bool {
        true
    }
}

/// The height of the title bar of macOS, in points.
const MAC_BAR: f32 = 28.0;

/// The side of the resize handle at the bottom right corner of a previewed window, in points.
const PREVIEW_GRIP: f32 = 14.0;

/// `content` in a window drawn as it shows on the platform of `window.style`: the title bar and buttons of
/// the system for `PreviewChrome::System`, the traffic lights of macOS for `Hidden`, nothing more for
/// `Custom` and `Transparent` (the app draws its own), with the background a window of the app gets. The
/// window is centered in the place given. Its title bar, drag areas and buttons act on nothing.
///
/// A resizable window has a handle at its bottom right corner: the window follows it within the minimum
/// size, and `on_resize` gets the new content size on release (keep it and give it back as `window.size`).
pub fn WindowPreview(window: PreviewWindow, content: Element, on_resize: impl Fn(Size) + 'static) -> Element {
    let on_resize: std::rc::Rc<dyn Fn(Size)> = std::rc::Rc::new(on_resize);
    crate::element::component(move || window_preview(&window, &content, &on_resize))
}

fn window_preview(
    window: &PreviewWindow,
    content: &Element,
    on_resize: &std::rc::Rc<dyn Fn(Size)>,
) -> Element {
    use crate::views::{CornerRadius, RoundedRectangle};
    use veka_colora::Token;
    // The size while the handle is dragged.
    let live = crate::State::new(None::<Size>);
    let base = window.clamp(window.size);
    let size = live.get().map_or(base, |s| window.clamp(s));
    let style = window.style;
    let radius: f32 = match style {
        TitleBarStyle::Mac => 10.0,
        TitleBarStyle::Windows => 8.0,
    };
    let transparent = window.chrome == PreviewChrome::Transparent;
    let mut body = content.clone();
    // As `veka-app` does: the ambient background of the app, or the window color behind a material.
    if !transparent {
        body = if window.backdrop == PreviewBackdrop::None {
            body.window_ambient_background()
        } else {
            body.background(Token::WindowBackground)
        };
    }
    // A window shows nothing beyond its edges: content larger than it goes under them, not over its bar.
    let body = body.frame(size.width, size.height).clipped();
    let lights = || {
        stack(
            Axis::Horizontal,
            Some(0.0),
            vec![
                WindowControlsPreview(style, |_| {}),
                Element::new(Spacer { min_length: 0.0 }, vec![]),
            ],
        )
        .padding_hv(12.0, 0.0)
    };
    let bar_height = match style {
        TitleBarStyle::Windows => WIN_BUTTON.height,
        TitleBarStyle::Mac => MAC_BAR,
    };
    let framed = match (window.chrome, style) {
        (PreviewChrome::System, _) => {
            let bar = match style {
                TitleBarStyle::Windows => stack(
                    Axis::Horizontal,
                    Some(0.0),
                    vec![
                        Text(window.title.clone()).padding_hv(12.0, 0.0),
                        Element::new(Spacer { min_length: 0.0 }, vec![]),
                        WindowControlsPreview(style, |_| {}),
                    ],
                ),
                TitleBarStyle::Mac => stack(Axis::Depth, None, vec![Text(window.title.clone()), lights()]),
            };
            let bar = Element::new(TitleBarPrim { style }, vec![bar])
                .frame(size.width, bar_height)
                .background(Token::WindowBackground);
            stack(Axis::Vertical, Some(0.0), vec![bar, body])
        }
        // The traffic lights stay over the content, at the place of the bar.
        (PreviewChrome::Hidden, TitleBarStyle::Mac) => stack(
            Axis::Depth,
            None,
            vec![
                body,
                stack(
                    Axis::Vertical,
                    Some(0.0),
                    vec![
                        lights().frame_height(bar_height),
                        Element::new(Spacer { min_length: 0.0 }, vec![]),
                    ],
                ),
            ],
        ),
        _ => body,
    };
    let mut framed = if transparent {
        framed
    } else {
        framed
            .corner_radius(CornerRadius::Points(radius))
            .overlay(RoundedRectangle(radius).stroke(Token::Separator, 1.0))
    };
    if window.resizable {
        let (w, on_resize) = (window.clone(), on_resize.clone());
        // The window is centered: it grows on both sides, and its corner (the handle) follows the pointer
        // when it grows by twice the move. The handle reports the move from where it is now drawn, which
        // has moved by half of the growth since the press (`size`, the size of the drawn window).
        let resized = move |v: &crate::views::DragValue| {
            let moved = |t: f32, drawn: f32, base: f32| 2.0 * (t + (drawn - base) / 2.0);
            w.clamp(Size::new(
                base.width + moved(v.translation.x, size.width, base.width),
                base.height + moved(v.translation.y, size.height, base.height),
            ))
        };
        let grip = crate::views::Rectangle()
            .foreground(Color::Clear)
            .frame(PREVIEW_GRIP, PREVIEW_GRIP)
            .cursor(veka_foundation::Cursor::ResizeNwse)
            .gesture(
                crate::views::DragGesture::new()
                    .minimum_distance(0.0)
                    .on_changed({
                        let resized = resized.clone();
                        move |v| live.set(Some(resized(&v)))
                    })
                    .on_ended(move |v| {
                        let size = resized(&v);
                        live.set(None);
                        on_resize(size);
                    }),
            );
        let grip = Element::new(PreviewGrip, vec![grip]);
        let corner = stack(
            Axis::Vertical,
            Some(0.0),
            vec![
                Element::new(Spacer { min_length: 0.0 }, vec![]),
                stack(
                    Axis::Horizontal,
                    Some(0.0),
                    vec![Element::new(Spacer { min_length: 0.0 }, vec![]), grip],
                ),
            ],
        );
        framed = framed.overlay(corner);
    }
    Element::new(
        WindowPreviewScope {
            resizable: window.resizable,
        },
        vec![framed],
    )
    .frame_flex(
        crate::layout::Flex::new().max(f32::INFINITY),
        crate::layout::Flex::new().max(f32::INFINITY),
    )
}
