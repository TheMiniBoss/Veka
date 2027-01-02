//! Experimental: Abstract Waves on custom views, as SwiftUI's Liquid Glass on custom views. In a
//! `material_group`, views can share one shape (`.material_union`), and a view that comes or goes can grow
//! out of its neighbour and back into it (`.material_id`, `.material_transition`). The API may change.
//! A group whose views carry none of these marks is drawn as before.
//!
//! Each member ([`super::material::MaterialPrim`]) [`register`]s its marks and how present its transition
//! leaves it; the group [`take`]s them and [`arrange`]s its shapes and their content.

use std::any::Any;
use std::cell::RefCell;
use std::hash::Hash;

use veka_foundation::{Point, Rect, Transform2D};
use veka_graphics::{
    BackdropEffect, CornerRadii, DrawCommand, DrawList, MAX_SURFACE_SHAPES, Shape, SurfaceShape,
};

use crate::element::Element;
use crate::primitive::{PaintCx, Primitive};

/// How a shape of a material group enters and leaves it (`.material_transition`), when a view appears or
/// disappears under an animation. Experimental.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MaterialTransition {
    /// It grows out of the nearest shape closer than the group's smoothness, and goes back into it.
    /// Farther, it materializes.
    #[default]
    MatchedGeometry,
    /// It condenses in place, its matter fading in.
    Materialize,
    /// No motion of its own: only its content's transition.
    Identity,
}

impl MaterialTransition {
    pub const NAMES: [&'static str; 3] = ["matchedGeometry", "materialize", "identity"];

    pub fn from_name(name: &str) -> Option<MaterialTransition> {
        Some(match name {
            "matchedGeometry" => MaterialTransition::MatchedGeometry,
            "materialize" => MaterialTransition::Materialize,
            "identity" => MaterialTransition::Identity,
            _ => return None,
        })
    }
}

/// A mark on the views of a material group. It draws nothing by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MaterialMark {
    Id(u64),
    Union(u64),
    Transition(MaterialTransition),
}

impl Primitive for MaterialMark {
    fn name(&self) -> &'static str {
        "materialMark"
    }
}

/// What a group needs to know about one of its members, beyond its shape.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MemberInfo {
    id: Option<u64>,
    union: Option<u64>,
    transition: Option<MaterialTransition>,
    /// While it enters or leaves: how present it is (0 to 1, a spring may go beyond) and whether it leaves.
    presence: Option<(f32, bool)>,
    reduce_motion: bool,
    /// Where the layout puts it, whatever is animating.
    layout: Option<Rect>,
}

/// The marks of the member painted by `cx`, read from the views around it up to its `material_group`.
/// `None` without marks, or outside such a group.
pub(crate) fn member_info(cx: &PaintCx<'_>) -> Option<MemberInfo> {
    let mut info = MemberInfo {
        reduce_motion: cx.env().reduces_motion(),
        layout: Some(cx.tree.nodes[cx.node].layout_rect),
        ..MemberInfo::default()
    };
    let mut at = Some(cx.node);
    while let Some(id) = at {
        let node = &cx.tree.nodes[id];
        let prim = node.prim.as_ref() as &dyn Any;
        if prim.is::<super::material::MaterialGroup>() {
            let marked = info.id.is_some() || info.union.is_some() || info.transition.is_some();
            return marked.then_some(info);
        }
        if prim.is::<super::effects::BackdropShaderGroup>() {
            return None;
        }
        match prim.downcast_ref::<MaterialMark>() {
            Some(MaterialMark::Id(v)) => info.id = info.id.or(Some(*v)),
            Some(MaterialMark::Union(v)) => info.union = info.union.or(Some(*v)),
            Some(MaterialMark::Transition(v)) => info.transition = info.transition.or(Some(*v)),
            None => {}
        }
        if info.presence.is_none() {
            info.presence = cx.tree.anims.get(&id).and_then(|a| a.presence());
        }
        at = node.parent;
    }
    None
}

/// A marked member of the group being painted: its `Member` command and the end of its content.
pub(crate) struct Registered {
    command: usize,
    end: usize,
    info: MemberInfo,
}

thread_local! {
    static MEMBERS: RefCell<Vec<Registered>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn register(command: usize, end: usize, info: MemberInfo) {
    MEMBERS.with(|m| m.borrow_mut().push(Registered { command, end, info }));
}

/// Runs `f`, which paints in a list of its own: its members are not those of the group being painted.
pub(crate) fn apart(f: impl FnOnce()) {
    let around = MEMBERS.with(|m| std::mem::take(&mut *m.borrow_mut()));
    f();
    MEMBERS.with(|m| *m.borrow_mut() = around);
}

/// The marked members painted since the command `start`.
pub(crate) fn take(start: usize) -> Vec<Registered> {
    MEMBERS.with(|m| {
        let mut all = m.borrow_mut();
        let at = all.iter().position(|r| r.command >= start).unwrap_or(all.len());
        all.split_off(at)
    })
}

/// The shapes of a group once its marks are applied.
pub(crate) struct Arranged {
    /// The shapes that fuse in the group's matter.
    pub shapes: Vec<SurfaceShape>,
    /// The surfaces that materialize on their own, with how present they are.
    pub loose: Vec<(SurfaceShape, f32)>,
}

struct Member {
    /// Where it is laid out (the group's coordinates).
    home: SurfaceShape,
    /// The transform around it, to bring back its content's own.
    around: Transform2D,
    /// The end of its content in the draw list, and its marks.
    marks: Option<(usize, MemberInfo)>,
    command: usize,
    /// Where its shape is drawn now.
    now: Rect,
    /// With which shape.
    shape: Shape,
    loose: Option<f32>,
    /// Its shape is drawn by the view that replaces it.
    replaced: bool,
    /// It enters in place of a leaving view: its shape comes from there, not from a neighbour.
    takes_over: bool,
}

impl Member {
    fn info(&self) -> MemberInfo {
        self.marks.map(|(_, i)| i).unwrap_or_default()
    }

    fn resting(&self) -> bool {
        self.info().presence.is_none()
    }

    /// It moves in and out: it asked for it, with an id or a transition.
    fn morph(&self) -> Option<(f32, bool, MaterialTransition)> {
        let i = self.info();
        let (p, leaving) = i.presence?;
        let kind = i.transition.unwrap_or_default();
        ((i.id.is_some() || i.transition.is_some()) && kind != MaterialTransition::Identity)
            .then_some((p, leaving, kind))
    }
}

/// The distance between the edges of two rectangles (0 when they touch or overlap).
fn gap(a: Rect, b: Rect) -> f32 {
    let dx = (a.x() - b.max_x()).max(b.x() - a.max_x()).max(0.0);
    let dy = (a.y() - b.max_y()).max(b.y() - a.max_y()).max(0.0);
    dx.hypot(dy)
}

fn around_center(c: Point, w: f32, h: f32) -> Rect {
    let (w, h) = (w.max(0.0), h.max(0.0));
    Rect::new(c.x - w * 0.5, c.y - h * 0.5, w, h)
}

/// Where a drop on its way to `to` leaves `neighbour`: the point nearest to it that is still well inside, so that
/// it comes out of the near end of a long shape and not from its middle.
fn exit(neighbour: Rect, to: Rect) -> Point {
    let inset = neighbour.size.min_side() * 0.5;
    let near = |v: f32, min: f32, max: f32| v.max(min + inset).min(max - inset);
    let c = to.center();
    Point::new(
        near(c.x, neighbour.x(), neighbour.max_x()),
        near(c.y, neighbour.y(), neighbour.max_y()),
    )
}

/// The shape at `p` of the way from `from` to `to`: the corners change with the size. An ellipse has no corners:
/// the new shape is drawn from the start.
fn blend(from: SurfaceShape, to: SurfaceShape, p: f32) -> Shape {
    if from.shape == to.shape || from.shape == Shape::Ellipse || to.shape == Shape::Ellipse || p >= 1.0 {
        return to.shape;
    }
    let (a, b) = (
        from.shape.corner_radii(&from.rect),
        to.shape.corner_radii(&to.rect),
    );
    let l = |a: f32, b: f32| (a + (b - a) * p).max(0.0);
    Shape::RoundedRectangle(CornerRadii {
        top_left: l(a.top_left, b.top_left),
        top_right: l(a.top_right, b.top_right),
        bottom_right: l(a.bottom_right, b.bottom_right),
        bottom_left: l(a.bottom_left, b.bottom_left),
    })
}

/// The surfaces that draw `shapes`, which fuse within `smoothness` points: one, or several when there are more than
/// a surface takes. Shapes that fuse stay in the same one, unless they alone are too many.
pub(crate) fn surfaces(shapes: Vec<SurfaceShape>, smoothness: f32) -> Vec<Vec<SurfaceShape>> {
    if shapes.len() <= MAX_SURFACE_SHAPES {
        return if shapes.is_empty() {
            Vec::new()
        } else {
            vec![shapes]
        };
    }
    let mut fused: Vec<Vec<SurfaceShape>> = Vec::new();
    for s in shapes {
        let touches = |g: &Vec<SurfaceShape>| g.iter().any(|o| gap(o.rect, s.rect) <= smoothness);
        let (near, apart): (Vec<_>, Vec<_>) = fused.into_iter().partition(touches);
        fused = apart;
        fused.push(near.into_iter().flatten().chain([s]).collect());
    }
    let mut out: Vec<Vec<SurfaceShape>> = Vec::new();
    for part in fused.iter().flat_map(|g| g.chunks(MAX_SURFACE_SHAPES)) {
        match out
            .iter_mut()
            .find(|o| o.len() + part.len() <= MAX_SURFACE_SHAPES)
        {
            Some(o) => o.extend_from_slice(part),
            None => out.push(part.to_vec()),
        }
    }
    out
}

/// A drop leaving a neighbour at `from` for its place `to`: at `p` 0 small, hidden inside it.
fn emerge(from: Point, to: Rect, p: f32) -> Rect {
    let c = to.center();
    let at = Point::new(from.x + (c.x - from.x) * p, from.y + (c.y - from.y) * p);
    let size = (0.1 + 0.9 * p).max(0.1);
    around_center(at, to.width() * size, to.height() * size)
}

fn travel(from: Rect, to: Rect, p: f32) -> Rect {
    let l = |a: f32, b: f32| a + (b - a) * p;
    Rect::new(
        l(from.x(), to.x()),
        l(from.y(), to.y()),
        l(from.width(), to.width()).max(0.0),
        l(from.height(), to.height()).max(0.0),
    )
}

/// Takes the `Member` shapes out of `list` (from `start`), places them after their marks, and moves
/// their content with them. `spacing`: the group's smoothness.
pub(crate) fn arrange(
    list: &mut DrawList,
    start: usize,
    registered: Vec<Registered>,
    spacing: f32,
) -> Arranged {
    let mut members = read(&list.commands, start, registered);
    replace(&mut members);
    place(&mut members, spacing);
    move_content(list, start, &members);
    fuse(&members)
}

fn read(commands: &[DrawCommand], start: usize, registered: Vec<Registered>) -> Vec<Member> {
    let mut stack = vec![Transform2D::IDENTITY];
    let mut out = Vec::new();
    for (i, cmd) in commands.iter().enumerate().skip(start) {
        match cmd {
            DrawCommand::PushTransform(m) => {
                let t = *stack.last().expect("stack");
                stack.push(m.then(&t));
            }
            DrawCommand::PopTransform if stack.len() > 1 => {
                stack.pop();
            }
            DrawCommand::Backdrop {
                shape,
                rect,
                effect: BackdropEffect::Member,
            } => {
                let t = *stack.last().expect("stack");
                let a = t.apply(rect.origin);
                let b = t.apply(Point::new(rect.max_x(), rect.max_y()));
                let rect = Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs());
                out.push(Member {
                    home: SurfaceShape { shape: *shape, rect },
                    around: t,
                    marks: registered
                        .iter()
                        .find(|r| r.command == i)
                        .map(|r| (r.end, r.info)),
                    command: i,
                    now: rect,
                    shape: *shape,
                    loose: None,
                    replaced: false,
                    takes_over: false,
                });
            }
            _ => {}
        }
    }
    out
}

/// A view leaving while another with its id enters: the shape travels from the first to the second.
fn replace(members: &mut [Member]) {
    for i in 0..members.len() {
        let Some((p, false, _)) = members[i].morph() else {
            continue;
        };
        let info = members[i].info();
        if info.id.is_none() || info.reduce_motion {
            continue;
        }
        let old = members.iter().position(|m| {
            !m.replaced && m.info().id == info.id && m.info().presence.is_some_and(|(_, leaving)| leaving)
        });
        if let Some(j) = old {
            let (from, to) = (members[j].home, members[i].home);
            members[i].now = travel(from.rect, to.rect, p);
            members[i].shape = blend(from, to, p);
            members[i].takes_over = true;
            members[j].replaced = true;
            members[j].now = members[i].now;
        }
    }
}

/// Where the entering and leaving shapes are now.
fn place(members: &mut [Member], spacing: f32) {
    for i in 0..members.len() {
        let m = &members[i];
        let Some((p, _, kind)) = m.morph() else {
            continue;
        };
        if m.replaced || m.takes_over {
            continue;
        }
        let (info, home) = (m.info(), m.home.rect);
        if info.reduce_motion {
            members[i].loose = Some(p);
            continue;
        }
        let union = |o: &Member| info.union.is_some() && o.info().union == info.union;
        // How far apart the two are once still: judged on where they are drawn, a neighbour on its way (a
        // spring going past its place) would turn a shape growing out of it into one materializing.
        let apart = |o: &Member| {
            gap(
                info.layout.unwrap_or(home),
                o.info().layout.unwrap_or(o.home.rect),
            )
        };
        let neighbour = members
            .iter()
            .filter(|o| o.resting())
            .min_by(|a, b| union(b).cmp(&union(a)).then(apart(a).total_cmp(&apart(b))))
            .filter(|o| union(o) || apart(o) <= spacing + 0.5)
            .map(|o| exit(o.home.rect, home));
        match neighbour {
            Some(from) if kind == MaterialTransition::MatchedGeometry => {
                members[i].now = emerge(from, home, p);
            }
            _ => {
                let size = 0.85 + 0.15 * p;
                members[i].now = around_center(home.center(), home.width() * size, home.height() * size);
                members[i].loose = Some(p);
            }
        }
    }
}

/// Removes the members' commands and wraps the content of the shapes that moved in the same motion.
fn move_content(list: &mut DrawList, start: usize, members: &[Member]) {
    let mut kept = Vec::with_capacity(list.commands.len() - start);
    let mut open: Vec<usize> = Vec::new();
    let mut next = members.iter().peekable();
    for (i, cmd) in list.commands.drain(start..).enumerate() {
        let i = i + start;
        while open.last().is_some_and(|&end| end <= i) {
            open.pop();
            kept.push(DrawCommand::PopTransform);
        }
        if let Some(m) = next.next_if(|m| m.command == i) {
            let home = m.home.rect;
            let moved = m.now != home && home.width() > 0.0 && home.height() > 0.0;
            if let (true, Some((end, _)), Some(back)) = (moved, m.marks, m.around.inverse()) {
                let sx = (m.now.width() / home.width()).max(0.01);
                let sy = (m.now.height() / home.height()).max(0.01);
                let motion = Transform2D::translation(-home.x(), -home.y())
                    .then(&Transform2D::scale(sx, sy))
                    .then(&Transform2D::translation(m.now.x(), m.now.y()));
                kept.push(DrawCommand::PushTransform(m.around.then(&motion).then(&back)));
                open.push(end);
            }
            continue;
        }
        kept.push(cmd);
    }
    kept.extend(open.iter().map(|_| DrawCommand::PopTransform));
    list.commands.extend(kept);
}

/// The shapes to draw: one per union, the bounding box of its views with the shape of the first (a capsule
/// for circles).
fn fuse(members: &[Member]) -> Arranged {
    let mut shapes: Vec<(Option<u64>, SurfaceShape)> = Vec::new();
    let mut loose = Vec::new();
    for m in members.iter().filter(|m| !m.replaced) {
        let shape = SurfaceShape {
            shape: m.shape,
            rect: m.now,
        };
        if let Some(p) = m.loose {
            loose.push((shape, p.clamp(0.0, 1.0)));
            continue;
        }
        let union = m.info().union;
        match shapes.iter_mut().find(|(u, _)| union.is_some() && *u == union) {
            Some((_, s)) => {
                s.rect = s.rect.union(&shape.rect);
                // A circle only covers the middle of the box of several views: a capsule covers it.
                if s.shape == Shape::Circle {
                    s.shape = Shape::Capsule;
                }
            }
            None => shapes.push((union, shape)),
        }
    }
    Arranged {
        shapes: shapes.into_iter().map(|(_, s)| s).collect(),
        loose,
    }
}

impl Element {
    /// Experimental: in a `material_group`, the views with the same `id` make one shape, even apart (as
    /// SwiftUI's `glassEffectUnion`). Apply it after `.material`.
    pub fn material_union(self, id: impl Hash) -> Element {
        self.wrap(MaterialMark::Union(super::value_key(&id)))
    }

    /// Experimental: names the shape of a view in a `material_group` (as SwiftUI's `glassEffectID`). When it
    /// appears or disappears under an animation, its shape grows out of its neighbour and back; a view
    /// leaving while another with the same `id` enters hands it its shape. Apply it after `.material`.
    pub fn material_id(self, id: impl Hash) -> Element {
        self.wrap(MaterialMark::Id(super::value_key(&id)))
    }

    /// Experimental: how the shape of a view in a `material_group` enters and leaves it.
    pub fn material_transition(self, transition: MaterialTransition) -> Element {
        self.wrap(MaterialMark::Transition(transition))
    }
}
