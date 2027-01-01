//! Drag and drop and tooltips in [`Surface`].

use veka_foundation::{DropOffer, DropOperation, DropOperations, Point, Rect, Size, Transform2D};
use veka_graphics::{CornerRadii, DrawCommand, Shape};

use super::Surface;
use crate::primitive::EventCx;
use crate::tree::{NodeId, Tree};
use crate::views::{
    DragEndedFn, DropEvent, DropHint, HELP_DELAY, HelpContent, HelpPrim, HitTestingPrim, Payload,
    SourceDropPrim, SourceDropState, with_drop_operation,
};

/// A drag in progress.
pub(crate) struct DragSession {
    pub(crate) payload: Payload,
    /// The view dragged (`None`: from another app).
    source: Option<NodeId>,
    /// Where the drag started, and where the pointer is.
    start: Point,
    at: Point,
    /// The drop destination under the pointer that takes the payload.
    target: Option<NodeId>,
    /// What the destination under the pointer says (`.drop_hint`).
    hint: Option<DropHint>,
    /// What the source lets a drop do, and what the keys ask for (read again at each move in the window).
    offer: DropOffer,
    /// `.on_drag_ended` of the source.
    ended: Option<DragEndedFn>,
}

impl DragSession {
    /// A drag from another app.
    fn external(payload: Payload, at: Point, offer: DropOffer) -> Self {
        Self {
            payload,
            source: None,
            start: at,
            at,
            target: None,
            hint: None,
            offer,
            ended: None,
        }
    }
}

/// A drop destination that takes a drag, and what a drop does there.
type Target = (NodeId, DropOperation);

/// A tooltip: the `.help` view under the pointer, since when the pointer rests on it, and whether it shows.
#[derive(Default)]
pub(crate) struct Help {
    node: Option<NodeId>,
    since: f64,
    shown: bool,
    /// A press hid it: not again until the pointer leaves the view.
    suppressed: bool,
}

/// What a drag from another app did.
#[derive(Clone, Debug, PartialEq)]
pub enum ExternalDrag {
    /// Came over the window with these items, or moved over it.
    Over { position: Point, payload: Payload },
    /// Left the window, or was cancelled.
    Exited,
    /// Dropped at `position`.
    Dropped { position: Point, payload: Payload },
}

fn downcast<T: 'static>(tree: &Tree, id: NodeId) -> Option<&T> {
    (tree.nodes[id].prim.as_ref() as &dyn std::any::Any).downcast_ref::<T>()
}

impl Surface {
    /// The views under `p`, deepest first (outside what does not take the pointer).
    fn under(&self, p: Point) -> Vec<NodeId> {
        fn walk(tree: &Tree, id: NodeId, p: Point, window: Point, out: &mut Vec<NodeId>) -> bool {
            let node = &tree.nodes[id];
            let here = node.rect.contains(p);
            if (!here && !tree.moves_content(id))
                || downcast::<HitTestingPrim>(tree, id).is_some_and(|h| !h.allows)
            {
                return false;
            }
            if here {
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
            here && !super::gestures::refuses_pointer(tree, id)
        }
        let mut out = Vec::new();
        walk(&self.tree, self.root, p, p, &mut out);
        out.reverse();
        out
    }

    fn event_cx<R>(
        &mut self,
        id: NodeId,
        f: impl FnOnce(&dyn crate::primitive::Primitive, &mut EventCx<'_>) -> R,
    ) -> R {
        let focused = self.tree.focused == Some(id);
        let node = &mut self.tree.nodes[id];
        let prim = node.prim.clone();
        let env = node.env.clone();
        let mut cx = EventCx {
            state: node.state.as_mut(),
            rect: node.rect,
            text: &mut self.text,
            focused,
            env: &env,
            now: self.now,
            modifiers: self.modifiers,
            button: self.button,
        };
        f(prim.as_ref(), &mut cx)
    }

    /// What the drag in progress offers now.
    fn offer(&self) -> DropOffer {
        let Some(d) = &self.drag else {
            return DropOffer::default();
        };
        match d.source {
            Some(_) => DropOffer {
                requested: DropOperation::requested(self.modifiers),
                ..d.offer
            },
            None => d.offer,
        }
    }

    /// What a drop does on `id`, and whether it takes the drag at `p` (in its coordinates), with its label.
    fn ask(
        &mut self,
        id: NodeId,
        payload: &Payload,
        p: Point,
        offer: DropOffer,
    ) -> (Option<DropOperation>, Option<DropHint>) {
        self.event_cx(id, |prim, cx| {
            let operation = prim.drop_operation(cx, payload, p, offer);
            // The label can name the operation.
            with_drop_operation(operation.unwrap_or_default(), || {
                (
                    operation.filter(|_| prim.accepts_drop(cx, payload, p)),
                    prim.drop_hint(cx, payload, p),
                )
            })
        })
    }

    /// The drop destination under `p` that takes `payload`, and the label next to the pointer: the
    /// target's, or the reason of a destination above it that refuses the drag.
    fn drop_target_hint(&mut self, p: Point, payload: &Payload) -> (Option<Target>, Option<DropHint>) {
        let under = self.under(p);
        let offer = self.offer();
        // A drop on the declarations of a preview (`on_source_drop`) comes before the previewed views:
        // the outermost one that takes the drag wins.
        for &id in under.iter().rev() {
            if downcast::<SourceDropPrim>(&self.tree, id).is_some()
                && !self.tree.nodes[id].env.disabled
                && let (Some(operation), _) = self.ask(id, payload, p, offer)
            {
                return (Some((id, operation)), None);
            }
        }
        for id in under {
            if self.tree.nodes[id].env.disabled {
                continue;
            }
            let p = self.tree.local_point(id, p);
            let (operation, hint) = self.ask(id, payload, p, offer);
            if let Some(operation) = operation {
                return (
                    Some((id, operation)),
                    hint.filter(|h| matches!(h, DropHint::Label(_))),
                );
            }
            if let Some(h @ DropHint::Refused(_)) = hint {
                return (None, Some(h));
            }
        }
        (None, None)
    }

    fn send_drop(
        &mut self,
        id: NodeId,
        event: DropEvent,
        operation: DropOperation,
        payload: &Payload,
        actions: &mut Vec<crate::Action>,
    ) {
        if !self.tree.nodes.contains_key(id) {
            return;
        }
        // The surface sees the declarations: it tells an `on_source_drop` where the drag is.
        if downcast::<SourceDropPrim>(&self.tree, id).is_some()
            && let DropEvent::Over(p) | DropEvent::Dropped(p) = event
        {
            let target = self.source_drop_target(id, p);
            if let Some(st) = self.tree.nodes[id].state.downcast_mut::<SourceDropState>() {
                st.target = Some(target);
            }
        }
        let event = match event {
            DropEvent::Over(p) => DropEvent::Over(self.tree.local_point(id, p)),
            DropEvent::Dropped(p) => DropEvent::Dropped(self.tree.local_point(id, p)),
            e => e,
        };
        let r = with_drop_operation(operation, || {
            self.event_cx(id, |prim, cx| prim.drop_event(cx, event, payload))
        });
        self.apply(id, r, actions);
    }

    /// `source` started dragging `payload` (its `EventResult::drag`).
    pub(super) fn start_drag(&mut self, source: NodeId, payload: Payload) {
        let at = self.pointer.unwrap_or_default();
        self.hide_help();
        let env = &self.tree.nodes[source].env;
        let offer = DropOffer {
            allowed: env.drag_operations.unwrap_or(DropOperation::Copy.into()),
            requested: None,
        };
        self.drag = Some(DragSession {
            source: Some(source),
            ended: env.drag_ended.clone(),
            ..DragSession::external(payload, at, offer)
        });
        self.needs_paint = true;
    }

    /// The keys held changed: they can change what a drop does.
    pub(super) fn drag_again(&mut self, actions: &mut Vec<crate::Action>) {
        if let Some(at) = self.drag.as_ref().filter(|d| d.source.is_some()).map(|d| d.at) {
            self.drag_moved(at, actions);
        }
    }

    /// The pointer moved during a drag: the destination under it, or out of the window.
    pub(super) fn drag_moved(&mut self, p: Point, actions: &mut Vec<crate::Action>) -> Option<DropOperation> {
        let payload = self.drag.as_ref().map(|d| d.payload.clone())?;
        let inside = Rect::from_origin_size(Point::ZERO, self.size).contains(p);
        if !inside && self.drag.as_ref().is_some_and(|d| d.source.is_some()) {
            // Out of the window: the system carries the text and files on (to another app).
            let ended = self.drag.as_mut().and_then(|d| d.ended.take());
            let allowed = self.offer().allowed;
            self.end_drag(actions);
            let out = Payload {
                items: payload
                    .items
                    .iter()
                    .filter(|i| matches!(&*i.kind, crate::views::TEXT_KIND | crate::views::FILE_KIND))
                    .cloned()
                    .collect(),
            };
            if !out.items.is_empty() {
                self.external_out = Some(out);
                self.external_operations = allowed;
                self.external_ended = ended;
            } else if let Some(f) = ended {
                actions.push(f.action(None));
            }
            self.captured = None;
            self.gestures.followers.clear();
            return None;
        }
        let (target, hint) = self.drop_target_hint(p, &payload);
        let before = self.drag.as_ref().and_then(|d| d.target);
        if before != target.map(|t| t.0)
            && let Some(b) = before
        {
            self.send_drop(b, DropEvent::Exited, DropOperation::Copy, &payload, actions);
        }
        if let Some((t, operation)) = target {
            self.send_drop(t, DropEvent::Over(p), operation, &payload, actions);
        }
        if let Some(d) = &mut self.drag {
            d.at = p;
            d.target = target.map(|t| t.0);
            d.hint = hint;
        }
        self.needs_paint = true;
        target.map(|t| t.1)
    }

    /// The pointer was released: dropped on the destination under it, if any.
    pub(super) fn drag_released(
        &mut self,
        p: Point,
        actions: &mut Vec<crate::Action>,
    ) -> Option<DropOperation> {
        let payload = self.drag.as_ref().map(|d| d.payload.clone())?;
        let target = self.drop_target_hint(p, &payload).0;
        let d = self.drag.take()?;
        if let Some(b) = d.target.filter(|b| Some(*b) != target.map(|t| t.0)) {
            self.send_drop(b, DropEvent::Exited, DropOperation::Copy, &payload, actions);
        }
        if let Some((t, operation)) = target {
            self.send_drop(t, DropEvent::Dropped(p), operation, &payload, actions);
        }
        if let Some(f) = d.ended {
            actions.push(f.action(target.map(|t| t.1)));
        }
        self.needs_paint = true;
        target.map(|t| t.1)
    }

    /// Stops the drag in progress without dropping.
    fn end_drag(&mut self, actions: &mut Vec<crate::Action>) {
        if let Some(d) = self.drag.take() {
            if let Some(t) = d.target {
                self.send_drop(t, DropEvent::Exited, DropOperation::Copy, &d.payload, actions);
            }
            if let Some(f) = d.ended {
                actions.push(f.action(None));
            }
        }
        self.needs_paint = true;
    }

    /// Cancels the drag started in this window, if one is in progress: nothing is dropped, the destination
    /// under the pointer learns that it left (`targeted(false)`). Escape does it too. Returns `true` if a
    /// drag stopped.
    pub fn cancel_drag(&mut self) -> bool {
        let mut actions = Vec::new();
        let stopped = self.cancel_drag_into(&mut actions);
        for a in actions {
            a.call();
        }
        stopped
    }

    pub(super) fn cancel_drag_into(&mut self, actions: &mut Vec<crate::Action>) -> bool {
        if self.drag.as_ref().is_none_or(|d| d.source.is_none()) {
            return false;
        }
        self.end_drag(actions);
        true
    }

    /// Whether a drag started in this window is in progress.
    pub fn is_dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.source.is_some())
    }

    /// A drag that left the window with text or files: the platform carries it to other apps (taken
    /// once).
    pub fn take_external_drag(&mut self) -> Option<Payload> {
        self.external_out.take()
    }

    /// What a drop can do with the drag of [`take_external_drag`](Self::take_external_drag).
    pub fn external_drag_operations(&self) -> DropOperations {
        self.external_operations
    }

    /// The drag of [`take_external_drag`](Self::take_external_drag) is over: what the drop did in the other app,
    /// or `None` when it was cancelled or refused (`.on_drag_ended` learns it).
    pub fn external_drag_ended(&mut self, operation: Option<DropOperation>) {
        if let Some(f) = self.external_ended.take() {
            f.action(operation).call();
        }
    }

    /// A drag from another app over the window, that a drop copies. Returns `true` if a view takes it there.
    pub fn external_drag(&mut self, event: ExternalDrag) -> bool {
        self.external_drag_offer(event, DropOffer::default()).is_some()
    }

    /// As [`external_drag`](Self::external_drag), with what the source allows and what the keys ask for. Returns
    /// what a drop does there (the platform shows its cursor), or `None` if no view takes the drag.
    pub fn external_drag_offer(&mut self, event: ExternalDrag, offer: DropOffer) -> Option<DropOperation> {
        if self.needs_layout || crate::state::has_dirty(self.id) {
            self.frame();
        }
        let mut actions = Vec::new();
        let taken = match event {
            ExternalDrag::Over { position, payload } => {
                match &mut self.drag {
                    Some(d) if d.source.is_none() => d.offer = offer,
                    _ => {
                        self.end_drag(&mut actions);
                        self.drag = Some(DragSession::external(payload, position, offer));
                    }
                }
                self.drag_moved(position, &mut actions)
            }
            ExternalDrag::Exited => {
                self.end_drag(&mut actions);
                None
            }
            ExternalDrag::Dropped { position, payload } => {
                match &mut self.drag {
                    Some(d) => {
                        d.payload = payload;
                        d.offer = offer;
                    }
                    None => self.drag = Some(DragSession::external(payload, position, offer)),
                }
                self.drag_released(position, &mut actions)
            }
        };
        for a in actions {
            a.call();
        }
        taken
    }

    /// The dragged view, in transparency under the pointer, and the label of the destination.
    pub(super) fn paint_drag(&mut self) {
        self.paint_drag_view();
        self.paint_drop_hint();
    }

    /// The label of the drop destination next to the pointer (`.drop_hint`).
    fn paint_drop_hint(&mut self) {
        let Some((hint, at)) = self.drag.as_ref().and_then(|d| Some((d.hint.clone()?, d.at))) else {
            return;
        };
        let env = self.tree.nodes[self.root].env.clone();
        let (text, token) = match hint {
            DropHint::Label(t) => (t, veka_colora::Token::Foreground),
            DropHint::Refused(t) => (t, veka_colora::Token::Red),
        };
        let mut style = env.text_style();
        style.size = 12.0;
        style.color = env.color(&veka_colora::Paint::from(token));
        let layout = self.text.layout(&text, &style, Some(280.0));
        let pad = (8.0, 5.0);
        let size = Size::new(layout.size.width + 2.0 * pad.0, layout.size.height + 2.0 * pad.1);
        let window = Rect::from_origin_size(Point::ZERO, self.size);
        let rect = crate::views::help_rect(at, size, window);
        let shape = Shape::RoundedRectangle(CornerRadii::all(crate::views::corners::SMALL));
        let bg = env.color(&veka_colora::Paint::from(veka_colora::Token::WindowBackground));
        let line = env.color(&veka_colora::Paint::from(veka_colora::Token::Separator));
        self.list.fill(shape, rect, bg);
        self.list.stroke(shape, rect, line, 1.0);
        layout.draw(&mut self.list, Point::new(rect.x() + pad.0, rect.y() + pad.1));
    }

    /// The dragged view, in transparency under the pointer.
    fn paint_drag_view(&mut self) {
        let Some(d) = &self.drag else { return };
        let Some(source) = d.source.filter(|s| self.tree.nodes.contains_key(*s)) else {
            return;
        };
        // `.draggable_preview`: its preview, centered on the pointer.
        let preview = downcast::<crate::views::DraggablePrim>(&self.tree, source)
            .filter(|p| p.preview)
            .and_then(|_| self.tree.nodes[source].children.get(1).copied());
        if let Some(p) = preview {
            let r = self.tree.nodes[p].rect;
            let (dx, dy) = (
                d.at.x - r.width() / 2.0 - r.x(),
                d.at.y - r.height() / 2.0 - r.y(),
            );
            self.list
                .push(DrawCommand::PushTransform(Transform2D::translation(dx, dy)));
            crate::tree::paint(&self.tree, &mut self.list, p);
            self.list.push(DrawCommand::PopTransform);
            return;
        }
        let (dx, dy) = (d.at.x - d.start.x, d.at.y - d.start.y);
        self.list
            .push(DrawCommand::PushTransform(Transform2D::translation(dx, dy)));
        self.list.push(DrawCommand::PushLayer { opacity: 0.6 });
        crate::tree::paint(&self.tree, &mut self.list, source);
        self.list.push(DrawCommand::PopLayer);
        self.list.push(DrawCommand::PopTransform);
    }

    // --- Tooltips ------------------------------------------------------------------------------------

    /// The pointer moved, or a button was pressed: the tooltip waits again, hides, or changes view.
    pub(super) fn update_help(&mut self, pressed: bool) {
        let node = match self.pointer {
            Some(p) if self.drag.is_none() => self
                .under(p)
                .into_iter()
                .find(|&id| downcast::<HelpPrim>(&self.tree, id).is_some()),
            _ => None,
        };
        if node != self.help.node {
            let shown = self.help.shown;
            self.help = super::drag::Help {
                node,
                since: self.now,
                ..Default::default()
            };
            if shown {
                self.needs_paint = true;
            }
        } else if pressed {
            self.hide_help();
            self.help.suppressed = true;
        } else if !self.help.shown {
            // It shows after the pointer rests.
            self.help.since = self.now;
        }
    }

    fn hide_help(&mut self) {
        if self.help.shown {
            self.needs_paint = true;
        }
        self.help.shown = false;
    }

    /// A tooltip waits to show.
    pub(super) fn help_pending(&self) -> bool {
        self.help.node.is_some() && !self.help.shown && !self.help.suppressed && self.captured.is_none()
    }

    /// Shows the tooltip once the pointer rested long enough.
    pub(super) fn help_tick(&mut self) {
        if self.help_pending()
            && self.now - self.help.since >= HELP_DELAY
            && self.help.node.is_some_and(|n| self.tree.nodes.contains_key(n))
        {
            self.help.shown = true;
            self.needs_paint = true;
        }
    }

    /// The tooltip, over everything.
    pub(super) fn paint_help(&mut self) {
        let (Some(node), true, Some(p)) = (self.help.node, self.help.shown, self.pointer) else {
            return;
        };
        let Some(help) = self
            .tree
            .nodes
            .get(node)
            .and_then(|_| downcast::<HelpPrim>(&self.tree, node))
        else {
            return;
        };
        let content = help.content.clone();
        let env = self.tree.nodes[node].env.clone();
        let pad = (8.0, 5.0);
        let window = Rect::from_origin_size(Point::ZERO, self.size);
        let shape = Shape::RoundedRectangle(CornerRadii::all(crate::views::corners::SMALL));
        let bg = env.color(&veka_colora::Paint::from(veka_colora::Token::WindowBackground));
        let line = env.color(&veka_colora::Paint::from(veka_colora::Token::Separator));
        match content {
            HelpContent::Text(text) => {
                let mut style = env.text_style();
                style.size = 12.0;
                style.color = env.color(&veka_colora::Paint::from(veka_colora::Token::Foreground));
                let layout = self.text.layout(&text, &style, Some(280.0));
                let size = Size::new(layout.size.width + 2.0 * pad.0, layout.size.height + 2.0 * pad.1);
                let rect = crate::views::help_rect(p, size, window);
                if env.waves_controls() {
                    crate::views::waves_tooltip(&mut self.list, &env, rect);
                } else {
                    self.list.fill(shape, rect, bg);
                    self.list.stroke(shape, rect, line, 1.0);
                }
                layout.draw(&mut self.list, Point::new(rect.x() + pad.0, rect.y() + pad.1));
            }
            HelpContent::View => {
                let Some(&tip) = self.tree.live_children(node).get(1) else {
                    return;
                };
                let at = self.tree.nodes[tip].rect;
                let size = Size::new(at.width() + 2.0 * pad.0, at.height() + 2.0 * pad.1);
                let rect = crate::views::help_rect(p, size, window);
                if env.waves_controls() {
                    crate::views::waves_tooltip(&mut self.list, &env, rect);
                } else {
                    self.list.fill(shape, rect, bg);
                    self.list.stroke(shape, rect, line, 1.0);
                }
                let (dx, dy) = (rect.x() + pad.0 - at.x(), rect.y() + pad.1 - at.y());
                self.list
                    .push(DrawCommand::PushTransform(Transform2D::translation(dx, dy)));
                crate::tree::paint(&self.tree, &mut self.list, tip);
                self.list.push(DrawCommand::PopTransform);
            }
        }
    }
}

impl Surface {
    /// The label next to the pointer during a drag (`.drop_hint`).
    pub fn drop_hint_shown(&self) -> Option<DropHint> {
        self.drag.as_ref().and_then(|d| d.hint.clone())
    }
}
