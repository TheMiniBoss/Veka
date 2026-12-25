//! `.transition(Transition::zoom(id))`: a panel comes out of the control that opens it, and goes back into it.
//!
//! The control is marked with `.matched_transition_source(id)`. While the panel enters, a drop of matter
//! leaves the control, stays joined to it by a neck for a moment (the shapes fuse as in a `material_group`),
//! and grows into the panel; its content comes with it, clipped to the drop. Leaving, the same way back. The
//! panel is drawn over everything on its way, so the views beside it slide under it.
//!
//! Without a control to come from (its toolbar is hidden), the panel grows a little in its own place.

use std::any::Any;

use veka_foundation::{Rect, Transform2D};
use veka_graphics::{CornerRadii, DrawCommand, GlassShape, Shape};

use super::material::{Chroma, Material};
use super::morph::{MorphFrame, content_opacity};
use crate::element::Element;
use crate::primitive::{PaintCx, Primitive};
use crate::tree::{NodeId, Tree};

/// The mark of `.matched_transition_source(id)`.
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionSourcePrim {
    pub key: u64,
}

impl Primitive for TransitionSourcePrim {
    fn name(&self) -> &'static str {
        "matchedTransitionSource"
    }
}

impl Element {
    /// The control a panel comes out of, as SwiftUI's `.matchedTransitionSource(id:in:)`: the panel has
    /// `.transition(Transition::zoom(id))`. Several controls may carry one id (a "Hide" button in the panel, a
    /// "Show" button elsewhere): the one on screen outside the panel counts.
    pub fn matched_transition_source(self, id: impl AsRef<str>) -> Element {
        self.wrap(TransitionSourcePrim {
            key: veka_anima::zoom_source(id.as_ref()),
        })
    }
}

/// Where a zoom comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zoom {
    /// The control, where it was when the zoom started.
    from: Option<(NodeId, Rect)>,
}

/// How far the drop and its control fuse, in points.
const NECK: f32 = 22.0;

fn is<P: 'static>(tree: &Tree, id: NodeId) -> Option<&P> {
    (tree.nodes[id].prim.as_ref() as &dyn Any).downcast_ref::<P>()
}

impl Zoom {
    /// The control marked `key`, for the panel `panel`: one that stays on screen, or the one that just left it.
    pub(crate) fn find(tree: &Tree, panel: NodeId, key: u64) -> Self {
        let mut left = None;
        for (id, node) in &tree.nodes {
            if is::<TransitionSourcePrim>(tree, id).is_none_or(|s| s.key != key) {
                continue;
            }
            let mut gone = false;
            let mut shown = true;
            let mut inside = false;
            for n in std::iter::successors(Some(id), |&n| tree.nodes[n].parent) {
                gone |= tree.nodes[n].leaving;
                inside |= n == panel;
                shown &= !tree.unshown_variant(n);
            }
            let rect = if gone { node.rect } else { node.layout_rect };
            if inside || !shown || rect.width() <= 0.0 || rect.height() <= 0.0 {
                continue;
            }
            if !gone {
                return Zoom {
                    from: Some((id, rect)),
                };
            }
            left = Some((id, rect));
        }
        Zoom { from: left }
    }

    /// The control's place now: the toolbar around it may still move.
    fn source(&self, tree: &Tree) -> Option<(Rect, bool)> {
        let (id, rect) = self.from?;
        let live = tree.nodes.get(id).filter(|n| {
            !n.leaving
                && n.layout_rect.width() > 0.0
                && std::iter::successors(n.parent, |&p| tree.nodes[p].parent).all(|p| !tree.nodes[p].leaving)
        });
        Some(live.map_or((rect, false), |n| (n.rect, true)))
    }
}

/// The surface of the panel `root` (its rectangle and the radius of its corners): the first shape found going
/// down through its modifiers, or the whole view, with square corners.
fn surface(cx: &PaintCx<'_>, root: NodeId) -> (Rect, f32) {
    let tree = cx.tree;
    let mut at = root;
    loop {
        let node = &tree.nodes[at];
        let radius = if let Some(r) = is::<super::CornerRadius>(tree, at) {
            Some(r.radius(cx, at, node.rect))
        } else if let Some(m) = is::<super::MaterialPrim>(tree, at) {
            Some(match m.material.shape() {
                Shape::RoundedRectangle(r) => r.top_left,
                Shape::Rectangle => 0.0,
                _ => node.rect.width().min(node.rect.height()) * 0.5,
            })
        } else if is::<super::navigation::SidebarPrim>(tree, at).is_some() && node.env.waves_controls() {
            return super::navigation::SidebarPrim::panel(node.rect);
        } else if is::<super::PanelPrim>(tree, at).is_some() {
            Some(super::PANEL_RADIUS)
        } else {
            None
        };
        if let Some(r) = radius {
            return (node.rect, r);
        }
        let next = match (&node.children[..], is::<super::Decoration>(tree, at)) {
            ([only], _) => *only,
            ([_, view], Some(d)) if d.kind == super::DecorationKind::Background => *view,
            ([view, _], Some(_)) => *view,
            _ => return (tree.nodes[root].rect, 0.0),
        };
        at = next;
    }
}

/// The drop on its way from its control to the panel's surface `to`: the edges that go out lead, and those
/// that leave the control hold on to it, so the drop stretches out of the control instead of jumping off it.
pub(crate) fn pour(m: &MorphFrame, to: Rect, to_radius: f32) -> (Rect, f32) {
    let p = m.progress.max(0.0);
    let f = m.from;
    let ease = |e: f32| if p < 1.0 { p.powf(e) } else { p };
    let holds = ease(2.4);
    // It spreads across, then pours down: the content is as wide as the drop, and uncovers from its top.
    let px = if p < 1.0 { 1.0 - (1.0 - p).powf(1.7) } else { p };
    let py = ease(1.25);
    let edge = |from: f32, to: f32, out: f32, lead: f32| {
        let way = to - from;
        from + way * if way * out > 0.0 { lead } else { holds }
    };
    let (x0, x1) = (
        edge(f.x(), to.x(), -1.0, px),
        edge(f.max_x(), to.max_x(), 1.0, px),
    );
    let (y0, y1) = (
        edge(f.y(), to.y(), -1.0, py),
        edge(f.max_y(), to.max_y(), 1.0, py),
    );
    let r = Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0));
    let radius = (m.from_radius + (to_radius - m.from_radius) * holds.min(1.0))
        .min(r.height() * 0.5)
        .min(r.width() * 0.5)
        .max(0.0);
    (r, radius)
}

/// Brings what is laid out in `to` over the drop `r`, large enough to fill it. Its top stays at the drop's top: a
/// panel uncovers from its header down, and its first rows never slide out over the window's title bar.
pub(crate) fn fill(to: Rect, r: Rect) -> Transform2D {
    let k = (r.width() / to.width()).max(r.height() / to.height());
    placed(to, r, k)
}

/// Brings what is laid out in `to` into the drop `r`, whole: nothing of it is cut on its way.
pub(crate) fn fit(to: Rect, r: Rect) -> Transform2D {
    let k = (r.width() / to.width()).min(r.height() / to.height());
    placed(to, r, k)
}

/// `to` at `k` times its size, at the top of `r` and centered across it.
fn placed(to: Rect, r: Rect, k: f32) -> Transform2D {
    Transform2D::translation(-to.center().x, -to.y())
        .then(&Transform2D::scale(k, k))
        .then(&Transform2D::translation(r.center().x, r.y()))
}

/// Draws the panel `cx.node` at `progress` of its way out of its control (0: the control, 1: in place).
pub(crate) fn paint(cx: &mut PaintCx<'_>, zoom: &Zoom, progress: f32) {
    let (to, to_radius) = surface(cx, cx.node);
    if to.width() <= 0.5 || to.height() <= 0.5 || progress <= 0.002 {
        return;
    }
    let source = zoom.source(cx.tree);
    let (from, live) = source.unwrap_or_else(|| {
        let s = veka_foundation::Size::new(to.width() * 0.9, to.height() * 0.9);
        (to.centered(s), false)
    });
    let from_radius = if source.is_some() {
        from.width().min(from.height()) * 0.5
    } else {
        to_radius
    };
    let m = MorphFrame::new(from, from_radius, progress, false);
    let (r, radius) = pour(&m, to, to_radius);
    if r.width() <= 0.5 || r.height() <= 0.5 {
        return;
    }
    let content = content_opacity(&m);
    let shape = Shape::RoundedRectangle(CornerRadii::all(radius));

    // The drop: it gives way to the panel's own surface as this one appears. Out of nowhere, it fades in.
    let drop = (1.0 - ((progress - 0.75) / 0.25).clamp(0.0, 1.0))
        * if source.is_some() {
            1.0
        } else {
            (progress / 0.4).clamp(0.0, 1.0)
        };
    if drop > 0.0 {
        // It leaves the control as clear matter, and gets the panel's body and shadow on its way.
        let body = {
            let t = (progress / 0.6).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        super::waves_controls::drop_body(cx, shape, r, body * drop);
        let mut shapes = vec![GlassShape { shape, rect: r }];
        // What stays of the control's drop, thinner as the panel leaves: the neck breaks on its own.
        let stays = 1.0 - (progress / 0.7).clamp(0.0, 1.0);
        if source.is_some() && stays > 0.05 {
            let c = from.center();
            let (w, h) = (from.width() * stays, from.height() * stays);
            shapes.push(GlassShape {
                shape: Shape::Capsule,
                rect: Rect::new(c.x - w * 0.5, c.y - h * 0.5, w, h),
            });
        }
        let matter = Material::panel().chroma(Chroma::Monochrome).blur(10.0);
        super::material::push_fused(cx, &shapes, NECK, &matter, drop);
    }
    // The control stays readable over the drop that leaves it.
    let covered = to.intersection(&from).is_some();
    if live
        && let Some((id, _)) = zoom.from
        && !(covered && progress >= 1.0)
    {
        let opacity = if covered { 1.0 - progress.max(0.0) } else { 1.0 };
        layered(cx, opacity, |cx| crate::tree::paint_overlay(cx.tree, cx.list, id));
    }
    if content <= 0.0 {
        return;
    }
    // The panel, as large as the drop, cut to it.
    let t = fill(to, r);
    cx.list().push(DrawCommand::PushClip { shape, rect: r });
    layered(cx, content, |cx| {
        cx.list().push(DrawCommand::PushTransform(t));
        crate::tree::paint_here(cx.tree, cx.list, cx.node);
        cx.list().push(DrawCommand::PopTransform);
    });
    cx.list().push(DrawCommand::PopClip);
}

pub(crate) fn layered(cx: &mut PaintCx<'_>, opacity: f32, f: impl FnOnce(&mut PaintCx<'_>)) {
    if opacity < 1.0 {
        cx.list().push(DrawCommand::PushLayer { opacity });
        f(cx);
        cx.list().push(DrawCommand::PopLayer);
    } else {
        f(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veka_foundation::Point;

    #[test]
    fn a_panel_keeps_its_header_and_a_sheet_is_never_cut() {
        let to = Rect::new(0.0, 50.0, 200.0, 600.0);
        let drop = Rect::new(8.0, 12.0, 180.0, 300.0);
        let t = fill(to, drop);
        let top = t.apply(Point::new(100.0, 50.0));
        assert!(
            (top.y - 12.0).abs() < 0.01 && (top.x - 98.0).abs() < 0.01,
            "{top:?}"
        );
        assert!(t.apply(Point::new(0.0, 50.0)).x <= 8.01, "it fills the drop");
        let t = fit(to, drop);
        let (a, b) = (t.apply(Point::new(0.0, 50.0)), t.apply(Point::new(200.0, 650.0)));
        assert!(
            a.x >= 7.99 && a.y >= 11.99 && b.x <= 188.01 && b.y <= 312.01,
            "{a:?} {b:?}"
        );
        assert_eq!(fit(to, to).apply(Point::new(3.0, 60.0)), Point::new(3.0, 60.0));
    }
}
