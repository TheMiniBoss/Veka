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

use veka_foundation::{Color, Rect, RegionKind, Size, Transform2D, WindowAction, WindowControl};
use veka_graphics::{DrawCommand, Shape};

use crate::element::{Action, Element};
use crate::env::{Environment, Font};
use crate::layout::{Axis, Spacer};
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowRequest {
    /// `open_window("Reglages")` : l'ouvre, ou la passe devant si elle est déjà ouverte.
    Open(String),
    /// `dismiss_window_id("Reglages")` : la ferme si elle est ouverte.
    Dismiss(String),
}

thread_local! {
    static FORCE_CLOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
            if st.tracking && inside {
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
                    action = Some(self.act(c));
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

    fn update_env(&self, env: &mut Environment) -> bool {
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
    let title = title.into();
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
