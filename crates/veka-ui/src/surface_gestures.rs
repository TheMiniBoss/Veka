//! The gestures in [`Surface`]: the presses several gestures follow, hover, the wheel and pinches on a
//! view, geometry changes.

use veka_foundation::{Insets, Point, Rect, ScrollPhase, Transform2D, Vector};

use super::Surface;
use crate::primitive::{EventCx, PointerEvent};
use crate::tree::{NodeId, Tree};
use crate::views::{
    ContentShapePrim, GeometryChangePrim, GesturePrim, GesturePriority, GestureState, HitTestingPrim,
    HoverPrim, ScrollWheelPrim,
};

fn downcast<T: 'static>(tree: &Tree, id: NodeId) -> Option<&T> {
    (tree.nodes[id].prim.as_ref() as &dyn std::any::Any).downcast_ref::<T>()
}

/// Whether all that is in `id` is out of the pointer's way (`.allowsHitTesting(false)`, whatever modifiers are
/// around it): what is behind it is found through it.
pub(crate) fn refuses_pointer(tree: &Tree, id: NodeId) -> bool {
    let node = &tree.nodes[id];
    if downcast::<HitTestingPrim>(tree, id).is_some_and(|h| !h.allows) {
        return true;
    }
    if node.prim.hit_shape().is_some() || downcast::<HoverPrim>(tree, id).is_some() {
        return false;
    }
    let mut kids = tree.live_children_iter(id).peekable();
    kids.peek().is_some() && kids.all(|c| refuses_pointer(tree, c))
}

/// What the gesture part of a `Surface` remembers.
#[derive(Default)]
pub(crate) struct Gestures {
    /// The gestures following the press besides `captured`, asked in this order.
    pub(crate) followers: Vec<NodeId>,
    /// Where the views moved by an `.offset` around them were when pressed: a drag that moves its own view
    /// keeps the same coordinates until the release.
    pressed_from: Vec<(NodeId, Transform2D)>,
    /// The views `.on_hover` under the pointer, and where it was.
    hovering: Vec<NodeId>,
    hover_at: Option<Point>,
    /// The view taking the pinch in progress.
    magnify_latch: Option<NodeId>,
    /// The last rectangle given to each `.on_geometry_change`; `watching`: there are some.
    geometry: std::collections::HashMap<NodeId, Rect>,
    /// The last rectangle given to each `SourcePicker::on_frame`.
    picked: std::collections::HashMap<NodeId, Option<Rect>>,
    watching: bool,
}

impl Gestures {
    /// `id` receives a press while the views around it draw it through `t`.
    pub(crate) fn press_from(&mut self, id: NodeId, t: Transform2D) {
        self.pressed_from.retain(|(n, _)| *n != id);
        self.pressed_from.push((id, t));
    }
}

impl Surface {
    /// The point `p` of the window in the coordinates of `id`: those of its press until the release.
    pub(super) fn pointer_in(&self, id: NodeId, p: Point) -> Point {
        let follows = self.captured == Some(id) || self.gestures.followers.contains(&id);
        let pressed = self
            .gestures
            .pressed_from
            .iter()
            .find(|(n, _)| follows && *n == id);
        match pressed.and_then(|(_, t)| t.inverse()) {
            Some(t) => t.apply(p),
            None => self.tree.local_point(id, p),
        }
    }

    fn alive(&self, id: NodeId) -> bool {
        self.tree.nodes.get(id).is_some_and(|n| !n.leaving)
    }

    fn priority(&self, id: NodeId) -> Option<GesturePriority> {
        self.tree.nodes[id].prim.gesture_priority()
    }

    /// `hit`, or when it is a `.content_shape`, the deepest view inside it under `p`: the gestures and
    /// wheel handlers between them are found from there.
    pub(super) fn through_content_shape(&self, hit: Option<NodeId>, p: Point) -> Option<NodeId> {
        let h = hit?;
        if downcast::<ContentShapePrim>(&self.tree, h).is_none() {
            return hit;
        }
        let deep = self.deepest_at(p)?;
        let inside = std::iter::successors(Some(deep), |&n| self.tree.nodes[n].parent).any(|n| n == h);
        Some(if inside { deep } else { h })
    }

    /// The free space on each side of `id`, up to the window's edges and the matter or controls beside it:
    /// an elastic surface deforms no further (VG-MATERIAL-06). What is behind it, around it or inside it is
    /// not beside it, nor is a member of its own group, which it fuses with.
    fn room_around(&self, id: NodeId) -> Insets {
        // As far as an elastic surface can grow on a side.
        const NEAR: f32 = 16.0;
        let group = |id| {
            std::iter::successors(Some(id), |&n| self.tree.nodes[n].parent)
                .find(|&n| downcast::<crate::views::MaterialGroup>(&self.tree, n).is_some())
        };
        let (r, own_group) = (self.tree.nodes[id].rect, group(id));
        let mut room = Insets {
            top: r.y(),
            leading: r.x(),
            bottom: self.size.height - r.max_y(),
            trailing: self.size.width - r.max_x(),
        };
        let mut stack = vec![self.root];
        while let Some(at) = stack.pop() {
            stack.extend(self.tree.live_children_iter(at));
            let other = self.tree.nodes[at].rect;
            // Matter, and what takes the pointer: buttons, fields, menus.
            let solid = downcast::<crate::views::MaterialPrim>(&self.tree, at).is_some()
                || self.tree.nodes[at].prim.hit_shape().is_some();
            if !solid
                || other.width() <= 0.0
                || other.height() <= 0.0
                || r.intersection(&other).is_some()
                || (own_group.is_some() && group(at) == own_group)
            {
                continue;
            }
            if other.y() < r.max_y() + NEAR && other.max_y() > r.y() - NEAR {
                if other.x() >= r.max_x() {
                    room.trailing = room.trailing.min(other.x() - r.max_x());
                }
                if other.max_x() <= r.x() {
                    room.leading = room.leading.min(r.x() - other.max_x());
                }
            }
            if other.x() < r.max_x() + NEAR && other.max_x() > r.x() - NEAR {
                if other.y() >= r.max_y() {
                    room.bottom = room.bottom.min(other.y() - r.max_y());
                }
                if other.max_y() <= r.y() {
                    room.top = room.top.min(r.y() - other.max_y());
                }
            }
        }
        room
    }

    /// The press at `position`: the view under it, then the gestures around that follow it too.
    pub(super) fn press(&mut self, hit: Option<NodeId>, position: Point, actions: &mut Vec<crate::Action>) {
        self.gestures.followers.clear();
        self.gestures.pressed_from.clear();
        let Some(hit) = self.through_content_shape(hit, position) else {
            return;
        };
        let mut chain = Vec::new();
        let taken = self.send(hit, PointerEvent::Down { position }, actions);
        if taken {
            chain.push(hit);
        }
        // A control (button, slider…) keeps its press for itself, except a button from a view that drags it
        // when the pointer moves (`.draggable`, as a row with a button in it) and from an elastic surface
        // around it, which only deforms; a gesture shares it with those around.
        let is_row = |tree: &Tree, id| downcast::<crate::views::ListRowPrim>(tree, id).is_some();
        // A row of a list shares its press with the gestures around the list; a gesture inside a row leaves it
        // chosen by the press. Only the row nearest to the pointer.
        let mut row = is_row(&self.tree, hit);
        let on_row = row && taken;
        let shared = !taken || on_row || self.priority(hit).is_some();
        let button = downcast::<crate::views::ButtonPrim>(&self.tree, hit).is_some();
        let mut at = self.tree.nodes[hit].parent;
        while let Some(id) = at {
            // A material takes a press only when elastic (it has a gesture priority then).
            let follows = shared
                || (button
                    && (downcast::<crate::views::DraggablePrim>(&self.tree, id).is_some()
                        || downcast::<crate::views::MaterialPrim>(&self.tree, id).is_some()));
            let around = !row && is_row(&self.tree, id);
            row |= around;
            let gesture = self.priority(id).is_some()
                && !(on_row && downcast::<crate::views::MaterialPrim>(&self.tree, id).is_some());
            if follows && (gesture || around) && self.send(id, PointerEvent::Down { position }, actions) {
                chain.push(id);
            }
            at = self.tree.nodes[id].parent;
        }
        for &id in &chain {
            if downcast::<crate::views::MaterialPrim>(&self.tree, id).is_some() {
                let room = self.room_around(id);
                crate::views::MaterialPrim::set_room(self.tree.nodes[id].state.as_mut(), room);
            }
        }
        // High priority gestures are asked before those inside them.
        chain.sort_by_key(|&id| u8::from(self.priority(id) != Some(GesturePriority::High)));
        let mut chain = chain.into_iter();
        self.captured = chain.next();
        self.gestures.followers = chain.collect();
        // A gesture may recognize at the press (a drag from 0 points).
        if let Some(winner) = self.claimed_by.take() {
            self.cancel_others(winner);
        }
    }

    /// A press of the right or middle button: the gestures under the pointer that take it follow it.
    /// Returns `true` if one does.
    pub(super) fn press_button(
        &mut self,
        hit: Option<NodeId>,
        position: Point,
        button: crate::PointerButton,
        actions: &mut Vec<crate::Action>,
    ) -> bool {
        self.gestures.followers.clear();
        self.gestures.pressed_from.clear();
        let Some(hit) = hit.or_else(|| self.deepest_at(position)) else {
            return false;
        };
        self.button = button;
        let mut chain = Vec::new();
        let mut at = Some(hit);
        while let Some(id) = at {
            if self.tree.nodes[id].prim.takes_button(button)
                && self.send(id, PointerEvent::Down { position }, actions)
            {
                chain.push(id);
            }
            at = self.tree.nodes[id].parent;
        }
        if chain.is_empty() {
            self.button = crate::PointerButton::Primary;
            return false;
        }
        chain.sort_by_key(|&id| u8::from(self.priority(id) != Some(GesturePriority::High)));
        let mut chain = chain.into_iter();
        self.captured = chain.next();
        self.gestures.followers = chain.collect();
        if let Some(winner) = self.claimed_by.take() {
            self.cancel_others(winner);
        }
        true
    }

    /// Sends a move or a release to the views following the press, in order. Returns those still
    /// following.
    pub(super) fn follow(&mut self, position: Point, up: bool, actions: &mut Vec<crate::Action>) {
        let nodes: Vec<NodeId> = self
            .captured
            .into_iter()
            .chain(self.gestures.followers.iter().copied())
            .collect();
        for id in nodes {
            let still = self.captured == Some(id) || self.gestures.followers.contains(&id);
            if !still || !self.tree.nodes.contains_key(id) {
                continue;
            }
            let inside = self.inside(id, position);
            let event = if up {
                PointerEvent::Up { position, inside }
            } else {
                PointerEvent::Move { position, inside }
            };
            self.send(id, event, actions);
            if let Some(winner) = self.claimed_by.take() {
                self.cancel_others(winner);
            }
        }
        if up {
            self.captured = None;
            self.gestures.followers.clear();
            self.gestures.pressed_from.clear();
            self.button = crate::PointerButton::Primary;
        }
    }

    /// `winner` recognized the press: the others stop following it, except simultaneous gestures (and
    /// all of them when the winner is one).
    fn cancel_others(&mut self, winner: NodeId) {
        if self.priority(winner) == Some(GesturePriority::Simultaneous) {
            return;
        }
        let nodes: Vec<NodeId> = self
            .captured
            .into_iter()
            .chain(self.gestures.followers.iter().copied())
            .filter(|&id| id != winner && self.tree.nodes.contains_key(id))
            .filter(|&id| self.priority(id) != Some(GesturePriority::Simultaneous))
            .collect();
        for id in &nodes {
            self.cancel(*id);
        }
        if self.captured.is_some_and(|c| nodes.contains(&c)) {
            self.captured = None;
        }
        self.gestures.followers.retain(|id| !nodes.contains(id));
        if self.captured.is_none() && !self.gestures.followers.is_empty() {
            self.captured = Some(self.gestures.followers.remove(0));
        }
    }

    fn cancel(&mut self, id: NodeId) {
        let focused = self.tree.focused == Some(id);
        let node = &mut self.tree.nodes[id];
        let prim = node.prim.clone();
        let env = node.env.clone();
        prim.cancel_pointer(&mut EventCx {
            state: node.state.as_mut(),
            rect: node.rect,
            text: &mut self.text,
            focused,
            env: &env,
            now: self.now,
            modifiers: self.modifiers,
            button: self.button,
        });
    }

    /// The views `.on_hover` under `p` (the deepest view there and its parents, outside what does not
    /// take the pointer).
    fn hover_chain(&self, p: Point) -> Vec<NodeId> {
        fn walk(tree: &Tree, id: NodeId, p: Point, window: Point, out: &mut Vec<NodeId>) -> bool {
            if !tree.reaches(id, p) {
                return false;
            }
            let node = &tree.nodes[id];
            // Views moved out of their parent are found too, as for a click.
            let here = node.rect.contains(p);
            if (!here && node.prim.clips_hits())
                || downcast::<HitTestingPrim>(tree, id).is_some_and(|h| !h.allows)
            {
                return false;
            }
            if here && downcast::<HoverPrim>(tree, id).is_some() {
                out.push(id);
            }
            for c in tree.live_children_top_first(id) {
                let mark = out.len();
                // A layer is over the window, whatever moves the views around it.
                let at = if tree.nodes[c].prim.is_overlay() {
                    window
                } else {
                    tree.content_point(id, p)
                };
                if walk(tree, c, at, window, out) {
                    return true;
                }
                out.truncate(mark);
            }
            here && !refuses_pointer(tree, id)
        }
        let mut out = Vec::new();
        walk(&self.tree, self.root, p, p, &mut out);
        out
    }

    /// The pointer moved (or left, or the views moved under it): `.on_hover` callbacks.
    pub(super) fn update_hover(&mut self, actions: &mut Vec<crate::Action>) {
        let p = self.pointer;
        let now = match p {
            Some(p) => self.hover_chain(p),
            None => Vec::new(),
        };
        if now.is_empty() && self.gestures.hovering.is_empty() {
            return;
        }
        let moved = p != self.gestures.hover_at;
        let before = std::mem::replace(&mut self.gestures.hovering, now.clone());
        self.gestures.hover_at = p;
        for id in before.iter().filter(|id| !now.contains(id)) {
            if self.tree.nodes.contains_key(*id)
                && let Some(h) = downcast::<HoverPrim>(&self.tree, *id)
            {
                actions.extend(h.hover(self.tree.nodes[*id].rect, None, false));
            }
        }
        for id in &now {
            let entered = !before.contains(id);
            if (entered || moved)
                && let Some(h) = downcast::<HoverPrim>(&self.tree, *id)
            {
                let p = p.map(|p| self.tree.local_point(*id, p));
                actions.extend(h.hover(self.tree.nodes[*id].rect, p, entered));
            }
        }
    }

    /// The wheel over a view with `.on_scroll_wheel` (it, or a parent): `true` if one took it.
    pub(super) fn wheel(
        &mut self,
        chain: &[NodeId],
        position: Point,
        delta: Vector,
        phase: ScrollPhase,
        actions: &mut Vec<crate::Action>,
    ) -> Option<NodeId> {
        for &id in chain {
            if let Some(w) = downcast::<ScrollWheelPrim>(&self.tree, id) {
                let position = self.tree.local_point(id, position);
                actions.push(w.wheel(self.tree.nodes[id].rect, position, delta, phase, self.modifiers));
                return Some(id);
            }
        }
        None
    }

    /// A pinch at `position`: the `MagnifyGesture` under it (or the one already pinched).
    pub(super) fn magnify(
        &mut self,
        position: Point,
        delta: f32,
        phase: ScrollPhase,
        actions: &mut Vec<crate::Action>,
    ) {
        let latched = self
            .gestures
            .magnify_latch
            .filter(|&n| self.alive(n) && phase != ScrollPhase::Began);
        let target = latched.or_else(|| {
            let start = self
                .through_content_shape(self.hit_test(position), position)
                .or_else(|| self.deepest_at(position))?;
            std::iter::successors(Some(start), |&n| self.tree.nodes[n].parent)
                .find(|&n| downcast::<GesturePrim>(&self.tree, n).is_some_and(GesturePrim::is_magnify))
        });
        let Some(id) = target else {
            self.gestures.magnify_latch = None;
            return;
        };
        let position = self.tree.local_point(id, position);
        let node = &mut self.tree.nodes[id];
        let rect = node.rect;
        let local = Point::new(position.x - rect.x(), position.y - rect.y());
        let prim = node.prim.clone();
        let g = (prim.as_ref() as &dyn std::any::Any)
            .downcast_ref::<GesturePrim>()
            .expect("a magnify gesture");
        let st = node
            .state
            .downcast_mut::<GestureState>()
            .expect("the state of a gesture");
        actions.extend(g.magnify(st, local, delta, phase));
        self.gestures.magnify_latch =
            (!matches!(phase, ScrollPhase::Ended | ScrollPhase::Wheel)).then_some(id);
    }

    /// `.on_geometry_change`: the views whose rectangle changed since the last call.
    pub(super) fn geometry_changes(&mut self, all: bool) -> Vec<crate::Action> {
        if !all && !self.gestures.watching {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut present = std::collections::HashSet::new();
        for id in self.tree.marked(self.root, crate::tree::marks::GEOMETRY) {
            // `.scroll_position(id:)`: the view at the start changed by scrolling.
            if let Some(p) = downcast::<crate::views::ScrollViewPrim>(&self.tree, id)
                && let Some(pos) = p.position.clone()
            {
                present.insert(id);
                let vertical = p.axes.vertical;
                if let Some(st) = self.tree.nodes[id]
                    .state
                    .downcast_mut::<crate::views::ScrollState>()
                    && let Some(k) = st.take_position_change(vertical)
                {
                    let set = pos.set.clone();
                    out.push(crate::Action::new(move || set(k.clone())));
                }
            }
            // `.on_scroll_visibility_change`: against its nearest scroll view.
            if let Some(v) = downcast::<crate::views::ScrollVisibilityPrim>(&self.tree, id) {
                present.insert(id);
                let rect = self.tree.nodes[id].rect;
                let mut n = self.tree.nodes[id].parent;
                let mut viewport = None;
                while let Some(p) = n {
                    if self.tree.nodes[p].state.is::<crate::views::ScrollState>() {
                        viewport = Some(self.tree.nodes[p].rect);
                        break;
                    }
                    n = self.tree.nodes[p].parent;
                }
                let visible = v.visible(rect, viewport.unwrap_or(self.tree.nodes[self.root].rect));
                let action = v.changed(visible);
                if let Some(st) = self.tree.nodes[id].state.downcast_mut::<Option<bool>>() {
                    let before = st.replace(visible);
                    // The first time, only when it is visible.
                    if before.map_or(visible, |b| b != visible) {
                        out.push(action);
                    }
                }
                continue;
            }
            if let Some(f) =
                downcast::<crate::views::ScrollViewPrim>(&self.tree, id).and_then(|p| p.on_geometry.clone())
            {
                present.insert(id);
                let node = &mut self.tree.nodes[id];
                if let Some(st) = node.state.downcast_mut::<crate::views::ScrollState>() {
                    let g = st.geometry();
                    if st.take_geometry_change(g) {
                        out.push(crate::Action::new(move || f(g)));
                    }
                }
                continue;
            }
            if let Some(p) = downcast::<crate::views::SourcePicker>(&self.tree, id)
                && let Some(on_frame) = p.on_frame.clone()
            {
                present.insert(id);
                let rect = p.selected.and_then(|pos| self.tree.source_rect(id, pos));
                if self.gestures.picked.insert(id, rect) != Some(rect) {
                    out.push(crate::Action::new(move || (on_frame.0)(rect)));
                }
            }
            if let Some(g) = downcast::<GeometryChangePrim>(&self.tree, id) {
                present.insert(id);
                let rect = self.tree.nodes[id].rect;
                if self.gestures.geometry.insert(id, rect) != Some(rect) {
                    out.push(g.changed(rect));
                }
            }
        }
        self.gestures.geometry.retain(|id, _| present.contains(id));
        self.gestures.picked.retain(|id, _| present.contains(id));
        self.gestures.watching = !present.is_empty();
        out
    }

    /// Forgets the views that left.
    pub(super) fn revalidate_gestures(&mut self) {
        let alive = |tree: &Tree, h: &NodeId| tree.nodes.get(*h).is_some_and(|n| !n.leaving);
        self.gestures.followers.retain(|h| alive(&self.tree, h));
        self.gestures
            .hovering
            .retain(|h| self.tree.nodes.contains_key(*h));
    }
}
