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
    let c = rect.center();
    let list = cx.list();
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
                    background.unwrap_or(env.color(&env.background)),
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
        paint_mac_glyph(cx, rect, control, env);
    }
}

/// Le symbole sombre qu'affiche un feu de macOS au survol : ×, −, ou les deux flèches du plein écran.
fn paint_mac_glyph(cx: &mut PaintCx<'_>, rect: Rect, control: WindowControl, env: &Environment) {
    let ink = env.adjusted(Color::Black.with_alpha(0.55));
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
            // Deux coins pleins, en haut à gauche et en bas à droite, comme les flèches d'Apple.
            let k = 3.2 * s;
            let g = 0.6 * s;
            for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, 1.0)] {
                let ox = if dx < 0.0 { c.x - g - k } else { c.x + g };
                let oy = if dy < 0.0 { c.y - g - k } else { c.y + g };
                let corner_x = if dx < 0.0 { ox } else { ox + k - 1.2 * s };
                let corner_y = if dy < 0.0 { oy } else { oy + k - 1.2 * s };
                list.fill(Shape::Rectangle, Rect::new(ox, corner_y, k, 1.2 * s), ink);
                list.fill(Shape::Rectangle, Rect::new(corner_x, oy, 1.2 * s, k), ink);
            }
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
                Text(title).padding_hv(12.0, 0.0),
                Element::new(Spacer { min_length: 0.0 }, vec![]),
                WindowButtonWith(WindowControl::Minimize, style),
                WindowButtonWith(WindowControl::Maximize, style),
                WindowButtonWith(WindowControl::Close, style),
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
                        WindowButtonWith(WindowControl::Close, style),
                        WindowButtonWith(WindowControl::Minimize, style),
                        // Le feu vert de macOS passe en plein écran (⌥ pour agrandir viendra avec le clavier).
                        WindowButtonWith(WindowControl::Fullscreen, style),
                        Element::new(Spacer { min_length: 0.0 }, vec![]),
                    ],
                )
                .padding_hv(12.0, 0.0),
            ],
        ),
    };
    Element::new(TitleBarPrim { style }, vec![content])
}
