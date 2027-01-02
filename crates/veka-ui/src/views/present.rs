//! `.sheet` et `.popover` : une vue présentée par-dessus la fenêtre tant qu'un état booléen est vrai, avec
//! les noms de SwiftUI.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! component(|| {
//!     let ouvert = State::new(false);
//!     Button("Réglages", move || ouvert.set(true))
//!         .sheet(ouvert, Text("Les réglages").padding(24))
//! })
//! # }
//! ```

use std::any::Any;

use veka_colora::Token;
use veka_foundation::{Color, Rect, Size};
use veka_graphics::{CornerRadii, Shape};

use crate::element::{Action, Element};
use crate::primitive::{
    DismissOverlay, EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal,
};
use crate::views::Bind;
use crate::views::controls::hide;

/// Le retrait de la feuille par rapport aux bords de la fenêtre.
const SHEET_MARGIN: f32 = 40.0;
/// The margin above and below a sheet whose content would not fit with [`SHEET_MARGIN`], in a small window.
const SHEET_TIGHT_MARGIN: f32 = 12.0;
/// L'écart entre une vue et son popover.
/// The margin a popover keeps from the window's edges.
const POPOVER_EDGE: f32 = 8.0;
const POPOVER_GAP: f32 = 6.0;
/// Les marges du contenu d'un popover.
const POPOVER_PADDING: f32 = 12.0;

/// Sous quelle forme la vue est présentée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    /// Une feuille modale au centre de la fenêtre, derrière un voile ; seul le code (ou Échap) la ferme.
    Sheet,
    /// Une bulle sous la vue ; un clic à côté ou Échap la ferme.
    Popover,
}

/// Le primitive de `.sheet` et `.popover`. Ses enfants : la vue et sa présentation.
#[derive(Clone)]
pub struct PresentPrim {
    pub kind: Presentation,
    pub presented: Bind<bool>,
    /// Its view stays in place (a tip, an alert), where another popover or sheet takes its place in Abstract Waves.
    pub beside: bool,
}

impl std::fmt::Debug for PresentPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Present({:?}, {})", self.kind, (self.presented.get)())
    }
}

/// The state of a presentation, in Abstract Waves: a popover grows out of its view, and back.
#[derive(Default)]
pub struct PresentState {
    presented: bool,
    morph: super::morph::Morph,
    anchor: Rect,
    layer: Rect,
    /// A sheet put on a large view: the control that was clicked to open it, and its place.
    clicked: Option<(crate::tree::NodeId, Rect)>,
}

/// Le message de la couche à sa vue : il faut la fermer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DismissPresentation;

/// The control that opened the sheet of `view`, over the sheet that leaves it or comes back into it at
/// `progress`: under it, the sheet's matter would bend its text.
fn paint_clicked(cx: &mut PaintCx<'_>, view: crate::tree::NodeId, panel: Rect, progress: f32) {
    let opacity = 1.0 - ((progress - 0.25) / 0.3).clamp(0.0, 1.0);
    let node = cx.tree.nodes[view].state.downcast_ref::<PresentState>();
    let Some((st, (id, _))) = node.and_then(|st| Some((st, st.clicked?))) else {
        return;
    };
    let sheet_from = super::waves_controls::sheet_from;
    let shown = cx
        .tree
        .nodes
        .get(id)
        .is_some_and(|n| !n.leaving && sheet_from(n.rect, panel).is_some());
    if opacity <= 0.0 || !shown || sheet_from(st.anchor, panel).is_some() || cx.env().reduces_motion() {
        return;
    }
    super::zoom::layered(cx, opacity, |cx| crate::tree::paint_overlay(cx.tree, cx.list, id));
}

impl PresentPrim {
    /// The view itself, `gone` (0 to 1) while its surface is out of it.
    fn paint_view(&self, cx: &mut PaintCx<'_>, gone: f32) {
        let Some(&content) = cx.children().first() else {
            return;
        };
        if gone >= 1.0 {
            // Nothing to draw.
        } else if gone > 0.0 {
            cx.list()
                .push(veka_graphics::DrawCommand::PushLayer { opacity: 1.0 - gone });
            cx.paint_child(content);
            cx.list().push(veka_graphics::DrawCommand::PopLayer);
        } else {
            cx.paint_child(content);
        }
    }

    /// The surface on its way: told to the layer while it is presented, drawn here as it shrinks back.
    fn paint_morph(&self, cx: &mut PaintCx<'_>) {
        let st = cx.state::<PresentState>();
        let (morph, anchor, layer, presented) = (st.morph, st.anchor, st.layer, st.presented);
        let out = cx.leaves(layer);
        let fade = out || cx.env().reduces_motion();
        if self.kind == Presentation::Sheet {
            // The sheet's panel, where its layer put it last (it stays there while the sheet closes).
            let Some(&l) = cx.children().get(1) else {
                return;
            };
            let panel = cx.tree.nodes[l]
                .state
                .downcast_ref::<LayerState>()
                .map_or(layer, |s| s.last_panel);
            // Out of the view the sheet is on, when it is a control, or else of the control that was clicked.
            let clicked = cx.state::<PresentState>().clicked;
            let origin = super::waves_controls::sheet_from(anchor, panel).or_else(|| {
                let (_, rect) = clicked.filter(|(id, _)| cx.tree.nodes.contains_key(*id))?;
                super::waves_controls::sheet_from(rect, panel)
            });
            // Without a control near it (closing the window, a shortcut), the sheet only fades.
            let fade = fade || origin.is_none();
            let (from, radius) = origin.unwrap_or((panel, 0.0));
            if presented {
                let time = cx.list().waves.time;
                super::morph::announce(l, from, radius, morph.progress, fade, time);
            } else {
                let m = super::morph::MorphFrame::new(from, radius, morph.progress, fade);
                super::waves_controls::sheet_ghost(cx, &m, l, layer, panel, self.beside);
                paint_clicked(cx, cx.node, panel, morph.progress);
            }
            return;
        }
        // The popover grows out of its view (its whole frame, capped to a button's roundness), and back.
        let radius = (anchor.height() * 0.5).min(14.0);
        if presented {
            if let Some(&l) = cx.children().get(1) {
                let time = cx.list().waves.time;
                super::morph::announce(l, anchor, radius, morph.progress, fade, time);
            }
        } else if let Some(&l) = cx.children().get(1).filter(|_| !out) {
            let m = super::morph::MorphFrame::new(anchor, radius, morph.progress, fade);
            super::waves_controls::popover_ghost(cx, &m, l, layer);
        }
    }
}

impl Primitive for PresentPrim {
    fn name(&self) -> &'static str {
        match self.kind {
            Presentation::Sheet => "sheet",
            Presentation::Popover => "popover",
        }
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        match cx.children().first() {
            Some(&c) => cx.measure(c, p),
            None => Size::ZERO,
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<PresentState>::default()
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let ch = cx.children();
        let (Some(&content), Some(&layer)) = (ch.first(), ch.get(1)) else {
            return;
        };
        cx.place(content, rect);
        // The variants a `ViewThatFits` does not show may share the state of the one it shows.
        let unshown = std::iter::successors(Some(cx.node), |&n| cx.tree.nodes[n].parent)
            .any(|n| cx.tree.unshown_variant(n));
        let presented = (self.presented.get)() && !unshown;
        if cx.env().waves_controls() {
            let clicked = cx.tree.clicked();
            let start = cx.state_and_text::<PresentState, _>(|st, _, _| {
                st.anchor = rect;
                let changed = st.presented != presented;
                if changed && presented {
                    st.clicked = clicked;
                }
                st.presented = presented;
                changed && st.morph.set_open(presented)
            });
            if start {
                cx.request_tick();
            }
        }
        if !presented {
            hide(cx, layer, rect.origin);
            return;
        }
        let win = cx.window_rect();
        // A popover keeps a small margin from the window's edges (its border and shadow stay whole), when
        // the window is large enough.
        let room = |w: f32| {
            if w > 2.0 * POPOVER_EDGE + 40.0 {
                POPOVER_EDGE
            } else {
                0.0
            }
        };
        let inside = |win: Rect| {
            win.inset(veka_foundation::Insets::new(
                room(win.height()),
                room(win.width()),
                room(win.height()),
                room(win.width()),
            ))
        };
        match self.kind {
            Presentation::Sheet => {
                cx.measure(layer, Proposal::exact(win.size));
                cx.place(layer, win);
                cx.state_and_text::<PresentState, _>(|st, _, _| st.layer = win);
            }
            Presentation::Popover => {
                let s = cx.measure(layer, Proposal::new(None, None));
                // Too large for the window with its margins: on the screen, if the host can.
                let edges = Size::new(
                    s.width + win.width() - inside(win).width(),
                    s.height + win.height() - inside(win).height(),
                );
                let area = cx.overlay_room(edges, rect);
                let out = area != win;
                let inner = inside(area);
                // Below the anchor; above when it does not fit below and there is more room above; then
                // moved (over the anchor if need be) so that it stays in the window, cut only if taller.
                let s = Size::new(s.width, s.height.min(inner.height()));
                let below = rect.max_y() + POPOVER_GAP;
                let above = rect.y() - POPOVER_GAP - s.height;
                let y = if below + s.height <= inner.max_y()
                    || inner.max_y() - rect.max_y() >= rect.y() - inner.y()
                {
                    below
                } else {
                    above
                };
                // Abstract Waves: the view turns into its popover, which takes its place (over it, from its
                // top), so the view does not seem to vanish.
                let y = if !out && !self.beside && cx.env().waves_controls() && !cx.env().reduces_motion() {
                    rect.y()
                } else {
                    y
                };
                let y = y.min(inner.max_y() - s.height).max(inner.y());
                let x = rect.x().min(inner.max_x() - s.width).max(inner.x());
                let r = Rect::new(x, y, s.width, s.height);
                cx.measure(layer, Proposal::exact(r.size));
                cx.place(layer, r);
                cx.state_and_text::<PresentState, _>(|st, _, _| st.layer = r);
            }
        }
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        if !cx.env().waves_controls() {
            cx.paint_children();
            return;
        }
        let st = cx.state::<PresentState>();
        let (morph, anchor, layer, presented) = (st.morph, st.anchor, st.layer, st.presented);
        // Abstract Waves: the view *becomes* what it presents (a button turns into its sheet, as Liquid
        // Glass): while the surface grows out of it, the view fades away at once, and comes back only as
        // the surface shrinks into it.
        // A sheet over a large view does not grow out of it (it grows in the middle of the window): the
        // view stays, as behind an alert.
        let from_view = match (self.kind, cx.children().get(1)) {
            (Presentation::Sheet, Some(&l)) => {
                let panel = cx.tree.nodes[l]
                    .state
                    .downcast_ref::<LayerState>()
                    .map_or(layer, |s| s.last_panel);
                super::waves_controls::sheet_from(anchor, panel).is_some()
            }
            _ => true,
        };
        let out = cx.leaves(layer);
        let gone = if !self.beside && !out && from_view && morph.visible() && !cx.env().reduces_motion() {
            (morph.progress / 0.18).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Closing, the surface shrinks under the view, which comes back over it: above, its matter would
        // bend the view's text and show it twice.
        let closing = morph.visible() && !presented;
        if !closing {
            self.paint_view(cx, gone);
        }
        for &c in cx.children().iter().skip(1) {
            cx.paint_child(c);
        }
        if closing {
            // Over the views around, which are drawn after this one; a sheet put on a large view leaves that
            // view where it is.
            if !from_view {
                self.paint_view(cx, gone);
            }
            crate::tree::paint_above(cx, |cx| {
                self.paint_morph(cx);
                if from_view {
                    self.paint_view(cx, gone);
                }
            });
        } else if morph.visible() {
            self.paint_morph(cx);
        } else if let Some(&l) = cx.children().get(1) {
            // Back in its view: what it drew is of no more use.
            cx.tree.nodes[l].kept.take();
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let (response, damping) = {
            let t = super::waves_controls::tune(
                cx.env(),
                if self.kind == Presentation::Sheet {
                    crate::ControlKind::Sheet
                } else {
                    crate::ControlKind::Popover
                },
            );
            (t.response, t.damping)
        };
        let st = cx.state::<PresentState>();
        let active = st.morph.moving() && st.morph.step_with(now, response, damping);
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let _ = cx;
        // Un clic à côté ferme un popover ; une feuille ne se ferme que par `DismissPresentation`.
        let close = message.is::<DismissPresentation>()
            || (self.kind == Presentation::Popover && message.is::<DismissOverlay>());
        if !close {
            return EventResult::default();
        }
        let set = self.presented.set.clone();
        EventResult {
            handled: true,
            repaint: true,
            relayout: true,
            action: Some(Action::new(move || set(false))),
            ..Default::default()
        }
    }
}

/// La couche d'une présentation : le voile et la feuille, ou la bulle.
#[derive(Clone, Debug, PartialEq)]
pub struct PresentationLayer {
    pub kind: Presentation,
    /// As [`PresentPrim::beside`]: for a sheet, an alert or a confirmation.
    pub beside: bool,
}

/// Où est le panneau, posé au layout.
#[derive(Default)]
pub struct LayerState {
    panel: Rect,
    /// The last panel of an open sheet: a closing sheet shrinks from there.
    last_panel: Rect,
}

impl Primitive for PresentationLayer {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(match self.kind {
            Presentation::Sheet => accesskit::Role::Dialog,
            Presentation::Popover => accesskit::Role::Group,
        }))
    }

    fn name(&self) -> &'static str {
        match self.kind {
            Presentation::Sheet => "Sheet",
            Presentation::Popover => "Popover",
        }
    }

    fn is_overlay(&self) -> bool {
        true
    }

    // A sheet or a popover has a toolbar of its own, not the window's.
    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.toolbar_depth = 0;
        true
    }

    // Closed, it has no size: what overflows it (a fixed-width panel) takes no clicks.
    fn clips_hits(&self) -> bool {
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<LayerState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        if let (Some(w), Some(h)) = (p.width, p.height)
            && w.is_finite()
            && h.is_finite()
        {
            return Size::new(w, h);
        }
        let s = match cx.children().first() {
            Some(&c) => cx.measure(c, Proposal::new(None, None)),
            None => Size::ZERO,
        };
        Size::new(s.width + 2.0 * POPOVER_PADDING, s.height + 2.0 * POPOVER_PADDING)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let Some(&c) = cx.children().first() else {
            return;
        };
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            hide(cx, c, rect.origin);
            cx.state_and_text::<LayerState, _>(|st, _, _| st.panel = Rect::new(0.0, 0.0, 0.0, 0.0));
            return;
        }
        let panel = match self.kind {
            Presentation::Sheet => {
                let max = Proposal::new(
                    Some((rect.width() - 2.0 * SHEET_MARGIN).max(0.0)),
                    Some((rect.height() - 2.0 * SHEET_MARGIN).max(0.0)),
                );
                // A sheet takes its content's ideal width (a flexible control inside does not stretch it
                // into a band across the window), within the window's margins.
                let ideal = cx.measure(c, Proposal::new(None, None)).width;
                let width = match max.width {
                    Some(m) if ideal.is_finite() && ideal > 0.0 => ideal.min(m),
                    other => other.unwrap_or(ideal),
                };
                // In a short window, the margins give way before the content is squeezed (an alert's title
                // would reach its panel's edge).
                let natural = cx.measure(c, Proposal::new(Some(width), None)).height;
                let height = if natural <= rect.height() - 2.0 * SHEET_TIGHT_MARGIN {
                    max.height.map(|m| m.max(natural))
                } else {
                    max.height
                };
                let s = cx.measure(c, Proposal::new(Some(width), height));
                let max = Proposal::new(max.width, height);
                let s = Size::new(
                    s.width.min(max.width.unwrap_or(s.width)),
                    s.height.min(max.height.unwrap_or(s.height)),
                );
                rect.centered(s)
            }
            Presentation::Popover => rect.inset(veka_foundation::Insets::all(POPOVER_PADDING)),
        };
        cx.measure(c, Proposal::exact(panel.size));
        cx.place(c, panel);
        cx.state_and_text::<LayerState, _>(|st, _, _| {
            st.last_panel = panel;
            st.panel = match self.kind {
                Presentation::Sheet => panel,
                Presentation::Popover => rect,
            }
        });
    }

    fn hit_shape(&self) -> Option<Shape> {
        // Une feuille prend tous les clics (elle est modale) ; une bulle, ceux de son rectangle.
        Some(match self.kind {
            Presentation::Sheet => Shape::Rectangle,
            Presentation::Popover => Shape::RoundedRectangle(CornerRadii::all(10.0)),
        })
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let env = cx.env().clone();
        let panel = cx.state::<LayerState>().panel;
        if self.kind == Presentation::Popover && env.waves_controls() {
            super::waves_controls::popover(cx, panel);
            return;
        }
        if self.kind == Presentation::Sheet && env.waves_controls() {
            super::waves_controls::sheet(cx, rect, panel, self.beside);
            if let Some(view) = cx.tree.nodes[cx.node].parent {
                let st = cx.tree.nodes[view].state.downcast_ref::<PresentState>();
                if let Some(p) = st.filter(|st| st.morph.visible()).map(|st| st.morph.progress) {
                    crate::tree::paint_above(cx, |cx| paint_clicked(cx, view, panel, p));
                }
            }
            return;
        }
        if self.kind == Presentation::Sheet {
            cx.list()
                .fill(Shape::Rectangle, rect, Color::Black.with_alpha(0.3));
        }
        let shape = Shape::RoundedRectangle(CornerRadii::all(10.0));
        cx.list().fill(
            shape,
            panel.inset(veka_foundation::Insets::all(-8.0)),
            Color::Black.with_alpha(0.06),
        );
        cx.list().fill(
            shape,
            panel.inset(veka_foundation::Insets::all(-1.0)),
            Color::Black.with_alpha(0.22),
        );
        let mut bg = env.color(&veka_colora::Paint::from(Token::MenuBackground));
        if bg.a == 0.0 {
            bg = env.color(&veka_colora::Paint::from(Token::Background));
        }
        cx.list().fill(shape, panel, bg);
        cx.paint_children();
    }

    fn pointer(&self, _cx: &mut EventCx<'_>, _event: PointerEvent) -> EventResult {
        EventResult {
            handled: true,
            ..Default::default()
        }
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        // A layer that is not shown (no room: its presentation is closed) takes no key: Escape goes on to a
        // `.keyboard_shortcut(.escape)` of the window.
        let shown = cx.rect.width() > 0.0 && cx.rect.height() > 0.0;
        if shown && event.key == veka_foundation::Key::Escape {
            return EventResult {
                handled: true,
                message: Some(std::rc::Rc::new(DismissPresentation)),
                ..Default::default()
            };
        }
        EventResult::default()
    }
}

impl Element {
    fn present(
        mut self,
        kind: Presentation,
        presented: Bind<bool>,
        content: Element,
        beside: bool,
    ) -> Element {
        let key = self.key.take();
        let layer = Element::new(PresentationLayer { kind, beside }, vec![content]);
        let mut e = Element::new(
            PresentPrim {
                kind,
                presented,
                beside,
            },
            vec![self, layer],
        );
        e.key = key;
        e
    }

    /// Une feuille modale au centre de la fenêtre tant que `presented` est vrai, comme `.sheet` de
    /// SwiftUI. Échap la ferme (en mettant l'état à faux).
    pub fn sheet(self, presented: impl Into<Bind<bool>>, content: Element) -> Element {
        self.present(Presentation::Sheet, presented.into(), content, false)
    }

    /// The sheet of an alert or a confirmation dialog: it asks about its view, which stays in place.
    pub(crate) fn dialog_sheet(self, presented: Bind<bool>, content: Element) -> Element {
        self.present(Presentation::Sheet, presented, content, true)
    }

    /// Une bulle sous la vue tant que `presented` est vrai, comme `.popover` de SwiftUI. Un clic à côté ou
    /// Échap la ferme (en mettant l'état à faux).
    pub fn popover(self, presented: impl Into<Bind<bool>>, content: Element) -> Element {
        self.present(Presentation::Popover, presented.into(), content, false)
    }

    /// A popover that never takes the place of its view: a tip points at what it is about.
    pub(crate) fn popover_beside(self, presented: Bind<bool>, content: Element) -> Element {
        self.present(Presentation::Popover, presented, content, true)
    }
}

/// The primitive of `.interactive_dismiss_disabled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteractiveDismissDisabled(pub bool);

impl Primitive for InteractiveDismissDisabled {
    fn name(&self) -> &'static str {
        "interactiveDismissDisabled"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.interactive_dismiss_disabled = self.0;
        true
    }
}

impl Element {
    /// Put on the content of a sheet or popover: Escape and a click beside it no longer close it, only the
    /// code (its state set to false), like SwiftUI's `.interactiveDismissDisabled`.
    pub fn interactive_dismiss_disabled(self, disabled: bool) -> Element {
        self.wrap(InteractiveDismissDisabled(disabled))
    }
}
