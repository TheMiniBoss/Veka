//! `HSplitView` et `VSplitView` : des panneaux côte à côte (ou l'un sous l'autre) séparés par une
//! poignée que l'on glisse, comme dans SwiftUI.
//!
//! ```
//! # use veka_ui::prelude::*;
//! let e = HSplitView![
//!     Text("Fichiers").frame_flex(Flex::new().min(120).ideal(200), Flex::new()),
//!     Text("Éditeur"),
//! ];
//! ```
//!
//! La taille de départ de chaque panneau est sa taille idéale ; ce qui reste va aux panneaux qui
//! peuvent grandir. Ensuite, chaque panneau garde sa **part** de la place : quand la fenêtre change de
//! taille, les panneaux suivent en proportion. Un panneau ne passe jamais sous son minimum
//! (`.frame_flex(Flex::new().min(…))`) ni au-dessus de son maximum.
//!
//! A panel that takes no room (a maximum of 0) is hidden with its handle, and keeps the states of its views:
//! it comes back with the size it had.

use std::any::Any;
use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::{Point, Rect, Size};
use veka_graphics::Shape;

use crate::element::Element;
use crate::layout::Axis;
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};
use crate::tree::NodeId;

/// L'épaisseur du filet, et de l'espace entre deux panneaux.
pub const SPLIT_HANDLE: f32 = 1.0;
/// La largeur de la zone où l'on saisit la poignée, centrée sur le filet.
const GRAB: f32 = 8.0;
/// Les écarts plus petits que ça ne comptent pas (en points).
const EPS: f32 = 0.01;
/// Au-delà, un panneau n'a pas de maximum.
const UNBOUNDED: f32 = 1.0e6;

/// Des panneaux côte à côte : `HSplitView![a, b, c]`.
#[allow(non_snake_case)]
pub fn HSplitView(children: Vec<Element>) -> Element {
    split_view(Axis::Horizontal, children)
}

/// Des panneaux l'un sous l'autre : `VSplitView![a, b]`.
#[allow(non_snake_case)]
pub fn VSplitView(children: Vec<Element>) -> Element {
    split_view(Axis::Vertical, children)
}

/// Des panneaux séparés par des poignées, sur l'axe `axis` (utilisé par les macros `HSplitView!` et
/// `VSplitView!`).
pub fn split_view(axis: Axis, children: Vec<Element>) -> Element {
    Element::new(
        SplitViewPrim {
            axis,
            fractions: None,
            on_change: None,
        },
        children,
    )
}

/// A split view whose shares are kept by the app: `fractions` (one per panel, normalized) are applied
/// each time they change, and `on_change` gets the new shares when the person releases a handle.
pub fn split_view_fractions(
    axis: Axis,
    children: Vec<Element>,
    fractions: Vec<f32>,
    on_change: impl Fn(Vec<f32>) + 'static,
) -> Element {
    Element::new(
        SplitViewPrim {
            axis,
            fractions: Some(fractions),
            on_change: Some(Rc::new(on_change)),
        },
        children,
    )
}

/// Le primitive de `HSplitView` et de `VSplitView`.
#[derive(Clone)]
pub struct SplitViewPrim {
    pub axis: Axis,
    /// The shares given by the app ([`split_view_fractions`]).
    pub fractions: Option<Vec<f32>>,
    /// Told the new shares when a handle is released.
    pub on_change: Option<Rc<dyn Fn(Vec<f32>)>>,
}

impl PartialEq for SplitViewPrim {
    fn eq(&self, other: &Self) -> bool {
        self.axis == other.axis
            && self.fractions == other.fractions
            && match (&self.on_change, &other.on_change) {
                (None, None) => true,
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl std::fmt::Debug for SplitViewPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SplitViewPrim")
            .field("axis", &self.axis)
            .field("fractions", &self.fractions)
            .finish_non_exhaustive()
    }
}

/// L'état d'une `SplitView` : la part de chaque panneau, et ce qu'il faut pour glisser les poignées.
#[derive(Default)]
pub struct SplitState {
    /// La part de chaque panneau dans la place disponible (la somme fait 1). Vide : pas encore de layout.
    fractions: Vec<f32>,
    /// Depuis le dernier layout : début et taille de chaque panneau sur l'axe, avec ses bornes.
    starts: Vec<f32>,
    sizes: Vec<f32>,
    lo: Vec<f32>,
    hi: Vec<f32>,
    /// La place disponible pour les panneaux (sans les filets).
    avail: f32,
    /// La place pour laquelle `fractions` a été calculée : elle ne change pas tant que la fenêtre est
    /// trop petite pour les minimums, et les panneaux retrouvent leur taille quand elle regrandit.
    basis: f32,
    /// Le filet qui suit chaque panneau (sauf le dernier).
    handles: Vec<Rect>,
    hover: Option<usize>,
    /// La poignée tenue, et l'écart entre le pointeur et le début du filet.
    drag: Option<(usize, f32)>,
    /// The shares given by the app, last applied (`split_view_fractions`).
    given: Option<Vec<f32>>,
}

impl SplitState {
    /// La poignée sous `p`.
    fn hit(&self, axis: Axis, p: Point) -> Option<usize> {
        self.handles
            .iter()
            .position(|h| *h != Rect::ZERO && grab_area(axis, *h).contains(p))
    }

    /// Les parts : celles d'avant, ou, au premier layout, calculées d'après les tailles idéales.
    fn fit(&mut self, avail: f32, lo: &[f32], hi: &[f32], ideal: &[f32], grows: &[u8]) -> Vec<f32> {
        let n = lo.len();
        let valid = self.fractions.len() == n
            && self.fractions.iter().all(|f| f.is_finite())
            // A panel hidden until now has no size to come back to.
            && self.fractions.iter().zip(hi).all(|(f, h)| *f > 0.0 || *h <= 0.0);
        if !valid {
            self.fractions = initial_fractions(avail, lo, hi, ideal, grows);
            self.basis = avail;
        } else if self.basis > EPS
            && (avail - self.basis).abs() > EPS
            && avail > EPS
            && lo.iter().sum::<f32>() <= avail
        {
            // Les tailles d'avant, sans les bornes qui les ont peut-être écrasées.
            let before: Vec<f32> = self.fractions.iter().map(|f| f * self.basis).collect();
            // La place a changé : ce sont les panneaux sans limite qui l'absorbent (la barre latérale
            // garde sa largeur quand la fenêtre grandit) ; sans eux, tous en proportion.
            let delta = avail - self.basis;
            let any = grows.contains(&2);
            let takes = |i: usize| !any || grows[i] == 2;
            let base: f32 = (0..n).filter(|&i| takes(i)).map(|i| before[i]).sum();
            let sizes: Vec<f32> = (0..n)
                .map(|i| {
                    if takes(i) && base > EPS {
                        (before[i] + delta * before[i] / base).max(0.0)
                    } else {
                        before[i]
                    }
                })
                .collect();
            let sum: f32 = sizes.iter().sum();
            if sum > EPS {
                self.fractions = sizes.iter().map(|s| s / sum).collect();
                self.basis = avail;
            }
        }
        fit_sizes(avail, &self.fractions, lo, hi)
    }

    /// Glisse la poignée `i` pour que le filet commence en `line` (sur l'axe).
    fn drag_to(&mut self, i: usize, line: f32) {
        // The next panel, past the hidden ones.
        let Some(next) = (i + 1..self.sizes.len()).find(|&k| self.hi[k] > 0.0) else {
            return;
        };
        if self.avail <= EPS {
            return;
        }
        let total = self.sizes[i] + self.sizes[next];
        let lo = self.lo[i].max(total - self.hi[next]);
        let hi = self.hi[i].min(total - self.lo[next]);
        if lo > hi {
            return;
        }
        let left = (line - self.starts[i]).max(lo).min(hi);
        // Les autres panneaux gardent leur taille d'à présent (même si elle était bornée).
        let mut sizes = self.sizes.clone();
        sizes[i] = left;
        sizes[next] = total - left;
        self.fractions = sizes.iter().map(|s| s / self.avail).collect();
        self.basis = self.avail;
    }
}

/// La zone où l'on saisit un filet.
fn grab_area(axis: Axis, line: Rect) -> Rect {
    let m = (GRAB - SPLIT_HANDLE) * 0.5;
    match axis {
        Axis::Vertical => Rect::new(line.x(), line.y() - m, line.width(), line.height() + 2.0 * m),
        _ => Rect::new(line.x() - m, line.y(), line.width() + 2.0 * m, line.height()),
    }
}

fn main_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Vertical { s.height } else { s.width }
}

fn main_pos(axis: Axis, p: Point) -> f32 {
    if axis == Axis::Vertical { p.y } else { p.x }
}

fn proposal(axis: Axis, main: Option<f32>, cross: Option<f32>) -> Proposal {
    if axis == Axis::Vertical {
        Proposal::new(cross, main)
    } else {
        Proposal::new(main, cross)
    }
}

/// Les parts de départ : chaque panneau a sa taille idéale, sauf ceux qui n'ont pas de limite (ils
/// partent de leur minimum) ; le surplus va aux panneaux qui peuvent grandir (voir `grows` : 2 sans limite,
/// 1 jusqu'à un maximum, 0 jamais) ; le manque est pris sur ce que les panneaux peuvent perdre.
fn initial_fractions(avail: f32, lo: &[f32], hi: &[f32], ideal: &[f32], grows: &[u8]) -> Vec<f32> {
    let n = ideal.len();
    // Un panneau sans limite n'a pas de taille de départ : il prend ce que les autres laissent.
    let mut size: Vec<f32> = (0..n)
        .map(|i| {
            if grows[i] == 2 {
                lo[i].min(ideal[i])
            } else {
                ideal[i]
            }
        })
        .collect();
    let sum: f32 = size.iter().sum();
    if sum < avail {
        let mut extra = avail - sum;
        // Le surplus va d'abord aux panneaux sans limite, puis à ceux qui peuvent grandir jusqu'à un
        // maximum, puis (s'il n'y en a pas) à tous.
        let best = grows.iter().copied().max().unwrap_or(0);
        let can: Vec<bool> = grows.iter().map(|&g| g == best).collect();
        for _ in 0..=n {
            let open: Vec<usize> = (0..n).filter(|&i| can[i] && size[i] + EPS < hi[i]).collect();
            if open.is_empty() || extra <= EPS {
                break;
            }
            let share = extra / open.len() as f32;
            for i in open {
                let add = share.min(hi[i] - size[i]);
                size[i] += add;
                extra -= add;
            }
        }
    } else if sum > avail {
        let mut deficit = sum - avail;
        for _ in 0..=n {
            let room: f32 = (0..n).map(|i| (size[i] - lo[i]).max(0.0)).sum();
            if room <= EPS || deficit <= EPS {
                break;
            }
            let take = deficit.min(room);
            for i in 0..n {
                let r = (size[i] - lo[i]).max(0.0);
                size[i] -= r / room * take;
            }
            deficit -= take;
        }
    }
    if avail > EPS {
        size.iter().map(|s| s / avail).collect()
    } else {
        vec![1.0 / n.max(1) as f32; n]
    }
}

/// Les tailles qui suivent les parts, bornées par `lo` et `hi` : ce qu'un panneau borné ne prend pas
/// est rendu aux autres.
fn fit_sizes(avail: f32, fractions: &[f32], lo: &[f32], hi: &[f32]) -> Vec<f32> {
    let n = fractions.len();
    let mut size: Vec<f32> = fractions.iter().map(|f| f * avail).collect();
    let mut locked = vec![false; n];
    for _ in 0..=n {
        for i in 0..n {
            if !locked[i] {
                let c = size[i].max(lo[i]).min(hi[i]);
                if (c - size[i]).abs() > 0.001 {
                    size[i] = c;
                    locked[i] = true;
                }
            }
        }
        let fixed: f32 = (0..n).filter(|&i| locked[i]).map(|i| size[i]).sum();
        let free: f32 = (0..n).filter(|&i| !locked[i]).map(|i| size[i]).sum();
        let target = (avail - fixed).max(0.0);
        if free <= EPS || (free - target).abs() < EPS {
            break;
        }
        let k = target / free;
        for i in (0..n).filter(|&i| !locked[i]) {
            size[i] *= k;
        }
    }
    // Un dernier passage : jamais sous le minimum.
    for i in 0..n {
        size[i] = size[i].max(lo[i]).min(hi[i]);
    }
    size
}

impl Primitive for SplitViewPrim {
    fn name(&self) -> &'static str {
        match self.axis {
            Axis::Vertical => "VSplitView",
            _ => "HSplitView",
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<SplitState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let axis = self.axis;
        let children = cx.children();
        if children.is_empty() {
            return Size::ZERO;
        }
        let (main_p, cross_p) = if axis == Axis::Vertical {
            (p.height, p.width)
        } else {
            (p.width, p.height)
        };
        let mut main = SPLIT_HANDLE * (children.len() - 1) as f32;
        let mut cross: f32 = 0.0;
        for &c in &children {
            let s = cx.measure(c, proposal(axis, None, cross_p));
            main += main_of(axis, s);
            cross = cross.max(if axis == Axis::Vertical { s.width } else { s.height });
        }
        // Comme dans SwiftUI, la vue prend toute la place qu'on lui propose.
        let main = main_p.unwrap_or(main);
        let cross = cross_p.filter(|c| c.is_finite()).unwrap_or(cross);
        if axis == Axis::Vertical {
            Size::new(cross, main)
        } else {
            Size::new(main, cross)
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let axis = self.axis;
        let children = cx.children();
        let n = children.len();
        if n == 0 {
            return;
        }
        let (total, cross_len, start, cross_start) = if axis == Axis::Vertical {
            (rect.height(), rect.width(), rect.y(), rect.x())
        } else {
            (rect.width(), rect.height(), rect.x(), rect.y())
        };
        // Ce que chaque panneau accepte : son minimum, sa taille idéale, et jusqu'où il peut grandir.
        let (mut lo, mut hi, mut ideal, mut grows) = (vec![], vec![], vec![], vec![]);
        for &c in &children {
            let measure = |cx: &mut LayoutCx<'_>, m: Option<f32>| {
                main_of(axis, cx.measure(c, proposal(axis, m, Some(cross_len))))
            };
            let (l, i, h) = (
                measure(cx, Some(0.0)),
                measure(cx, None),
                measure(cx, Some(f32::INFINITY)),
            );
            lo.push(l.min(i));
            ideal.push(i);
            // Un panneau qui ne grandit pas de lui-même (un texte) se laisse tout de même élargir à la
            // poignée ; seul un maximum posé avec `.frame_flex` le retient.
            let g = h > i + 0.5;
            grows.push(match (g, h >= UNBOUNDED) {
                (true, true) => 2,
                (true, false) => 1,
                (false, _) => 0,
            });
            hi.push(match g {
                true => h.max(i),
                // No room at all, whatever it is given: hidden.
                false if h <= 0.0 => 0.0,
                false => f32::INFINITY,
            });
        }
        let hidden: Vec<bool> = hi.iter().map(|h| *h <= 0.0).collect();
        let shown = hidden.iter().filter(|h| !**h).count();
        let avail = (total - SPLIT_HANDLE * shown.saturating_sub(1) as f32).max(0.0);
        let given = self.fractions.as_ref().filter(|f| f.len() == n);
        let sizes = cx.state_and_text::<SplitState, _>(|st, _, _| {
            if let Some(f) = given
                && st.given.as_ref() != Some(f)
            {
                let sum: f32 = f.iter().map(|x| x.max(0.0)).sum();
                if sum > EPS && f.iter().all(|x| x.is_finite()) {
                    st.fractions = f.iter().map(|x| x.max(0.0) / sum).collect();
                    st.basis = avail;
                }
                st.given = Some(f.clone());
            }
            let sizes = st.fit(avail, &lo, &hi, &ideal, &grows);
            st.avail = avail;
            st.lo = lo;
            st.hi = hi;
            sizes
        });
        let mut starts = Vec::with_capacity(n);
        let mut handles = Vec::with_capacity(n.saturating_sub(1));
        let mut pos = start;
        for (k, (&c, &size)) in children.iter().zip(&sizes).enumerate() {
            starts.push(pos);
            let r = if axis == Axis::Vertical {
                Rect::new(cross_start, pos, cross_len, size)
            } else {
                Rect::new(pos, cross_start, size, cross_len)
            };
            cx.place(c, r);
            pos += size;
            if k + 1 < n && (hidden[k] || hidden[k + 1..].iter().all(|h| *h)) {
                // Nothing to separate: a handle without a place, to keep one for each panel.
                handles.push(Rect::ZERO);
            } else if k + 1 < n {
                handles.push(if axis == Axis::Vertical {
                    Rect::new(cross_start, pos, cross_len, SPLIT_HANDLE)
                } else {
                    Rect::new(pos, cross_start, SPLIT_HANDLE, cross_len)
                });
                pos += SPLIT_HANDLE;
            }
        }
        cx.state_and_text::<SplitState, _>(|st, _, _| {
            st.starts = starts;
            st.sizes = sizes;
            st.handles = handles;
            if st.hover.is_some_and(|h| h >= st.handles.len()) {
                st.hover = None;
            }
            if st.drag.is_some_and(|(h, _)| h >= st.handles.len()) {
                st.drag = None;
            }
        });
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        cx.paint_children();
        let (handles, hover, drag) = {
            let st = cx.state::<SplitState>();
            (st.handles.clone(), st.hover, st.drag.map(|(i, _)| i))
        };
        let separator = cx.env().color(&Paint::from(Token::Separator));
        let tint = cx.env().color(&Paint::from(Token::Tint));
        for (i, h) in handles.into_iter().enumerate() {
            if h == Rect::ZERO {
                continue;
            }
            // While the panels move to their place, the handle stays between them: along the one after it, or
            // the one before when that one is only entering.
            let live = |c: &NodeId| !cx.tree.nodes[*c].leaving;
            let mut panels = cx.children().into_iter().filter(live).skip(i);
            let entering = |c: NodeId| cx.tree.anims.get(&c).is_some_and(|a| a.in_transition());
            let (before, after) = (panels.next(), panels.next());
            let moved = |c: NodeId| {
                if entering(c) {
                    let c = before.unwrap_or(c);
                    let (home, now) = (cx.tree.nodes[c].layout_rect, cx.rect_of(c));
                    (now.max_x() - home.max_x(), now.max_y() - home.max_y())
                } else {
                    let (home, now) = (cx.tree.nodes[c].layout_rect, cx.rect_of(c));
                    (now.x() - home.x(), now.y() - home.y())
                }
            };
            let (dx, dy) = after.map_or((0.0, 0.0), moved);
            // Only along the axis the panels follow.
            let h = match self.axis {
                Axis::Vertical => Rect::new(h.x(), h.y() + dy, h.width(), h.height()),
                _ => Rect::new(h.x() + dx, h.y(), h.width(), h.height()),
            };
            // The margins of a panel separate it already (`Panel`).
            let docked = |c: Option<NodeId>| c.is_some_and(|c| super::panel::is_docked(cx.tree, c));
            if !docked(before) && !docked(after) {
                cx.list().fill(Shape::Rectangle, h, separator);
            }
            // Survolée ou tenue : un trait plus épais, couleur d'accent.
            if hover == Some(i) || drag == Some(i) {
                let alpha = if drag == Some(i) { 0.7 } else { 0.4 };
                let (w, c) = (3.0, h.center());
                let thick = if self.axis == Axis::Vertical {
                    Rect::new(h.x(), c.y - w * 0.5, h.width(), w)
                } else {
                    Rect::new(c.x - w * 0.5, h.y(), w, h.height())
                };
                cx.list().fill(Shape::Rectangle, thick, tint.with_alpha(alpha));
            }
        }
    }

    fn cursor_at(&self, state: &dyn Any, rect: Rect, p: Point) -> Option<veka_foundation::Cursor> {
        let st = state.downcast_ref::<SplitState>()?;
        if !rect.contains(p) || st.hit(self.axis, p).is_none() {
            return None;
        }
        Some(match self.axis {
            Axis::Vertical => veka_foundation::Cursor::ResizeVertical,
            _ => veka_foundation::Cursor::ResizeHorizontal,
        })
    }

    /// Les poignées prennent le pointeur avant les panneaux : le reste de la vue le laisse à ses enfants.
    fn hits_before_children(&self, state: &dyn Any, rect: Rect, p: Point) -> bool {
        let Some(st) = state.downcast_ref::<SplitState>() else {
            return false;
        };
        rect.contains(p) && st.hit(self.axis, p).is_some()
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let axis = self.axis;
        let st = cx.state::<SplitState>();
        match event {
            PointerEvent::Down { position } => {
                let Some(i) = st.hit(axis, position) else {
                    return EventResult::default();
                };
                let line = main_pos(axis, st.handles[i].origin);
                st.drag = Some((i, main_pos(axis, position) - line));
                st.hover = Some(i);
                EventResult {
                    handled: true,
                    repaint: true,
                    ..Default::default()
                }
            }
            PointerEvent::Move { position, .. } => {
                if let Some((i, grab)) = st.drag {
                    st.drag_to(i, main_pos(axis, position) - grab);
                    return EventResult {
                        handled: true,
                        repaint: true,
                        relayout: true,
                        ..Default::default()
                    };
                }
                let hover = st.hit(axis, position);
                let changed = hover != st.hover;
                st.hover = hover;
                EventResult {
                    repaint: changed,
                    ..Default::default()
                }
            }
            PointerEvent::Up { position, .. } => {
                let held = st.drag.take().is_some();
                // Relâchée ailleurs que sur le filet : il n'est plus survolé.
                st.hover = st.hit(axis, position);
                if held && let Some(f) = &self.on_change {
                    f(st.fractions.clone());
                }
                EventResult {
                    handled: held,
                    repaint: true,
                    ..Default::default()
                }
            }
            PointerEvent::Leave => {
                let changed = st.drag.is_none() && st.hover.take().is_some();
                EventResult {
                    repaint: changed,
                    ..Default::default()
                }
            }
        }
    }
}
