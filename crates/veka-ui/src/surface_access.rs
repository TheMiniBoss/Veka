//! The tree of the window for screen readers, and what they ask, in [`Surface`].

use std::collections::HashMap;

use accesskit::{
    Action as AkAction, ActionData, ActionRequest, Affine, CustomAction, Node, NodeId as AkId,
    Rect as AkRect, Role, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use slotmap::{Key as _, KeyData};

use super::Surface;
use crate::access::{AccessInfo, AccessRequest};
use crate::tree::NodeId;
use crate::views::{
    AccessibilityAdjustmentDirection, AccessibilityChildBehavior, AccessibilityPrim, AccessibilityTraits,
    HitTestingPrim, PickerPrim, PickerStyle, TapGesture,
};

fn ak_id(id: NodeId) -> AkId {
    AkId(id.data().as_ffi())
}

fn of(s: &Surface, id: NodeId) -> Option<&AccessibilityPrim> {
    (s.tree.nodes[id].prim.as_ref() as &dyn std::any::Any).downcast_ref::<AccessibilityPrim>()
}

/// What is built while walking the tree.
struct Build {
    nodes: Vec<(AkId, Node)>,
    /// The views made elements (the view under the modifiers).
    emitted: HashMap<NodeId, AkId>,
}

impl Surface {
    /// The whole tree of the window for screen readers, as AccessKit takes it (the platform layer gives it
    /// to VoiceOver or Narrator). Each view says what it is (`Primitive::accessibility`), changed by its
    /// `.accessibility_…` modifiers; the views that say nothing are read through.
    pub fn accessibility_update(&self) -> TreeUpdate {
        let mut b = Build {
            nodes: Vec::new(),
            emitted: HashMap::new(),
        };
        let mut children = Vec::new();
        for c in self.tree.live_children_iter(self.root).collect::<Vec<_>>() {
            self.access_walk(c, &mut b, &mut children);
        }
        let mut root = Node::new(Role::Window);
        root.set_transform(Affine::scale(self.scale as f64));
        root.set_bounds(ak_rect(veka_foundation::Rect::new(
            0.0,
            0.0,
            self.size.width,
            self.size.height,
        )));
        let mut children = sorted(children);
        // Each announcement is a new element that speaks by itself, even with the text of the last one.
        let (said, _, before) = &self.announced;
        for (i, a) in said.iter().enumerate() {
            let id = AkId(u64::MAX - (before + i as u64) % 1_000_000);
            let mut n = Node::new(Role::Status);
            n.set_label(a.text.clone());
            n.set_live(match a.priority {
                crate::access::AnnouncementPriority::Default => accesskit::Live::Polite,
                crate::access::AnnouncementPriority::High => accesskit::Live::Assertive,
            });
            b.nodes.push((id, n));
            children.push(id);
        }
        root.set_children(children);
        let root_id = ak_id(self.root);
        b.nodes.push((root_id, root));
        let focus = self
            .tree
            .focused
            .and_then(|f| {
                std::iter::successors(Some(f), |&n| self.tree.nodes.get(n).and_then(|n| n.parent))
                    .find_map(|n| b.emitted.get(&n).copied())
            })
            .unwrap_or(root_id);
        let mut info = TreeInfo::new(root_id);
        info.toolkit_name = Some("Veka".into());
        info.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
        TreeUpdate {
            nodes: b.nodes,
            tree: Some(info),
            tree_id: TreeId::ROOT,
            focus,
        }
    }

    /// A modifier of the look or the behavior (a padding, a tint, a shortcut) that says nothing itself: the
    /// accessibility modifiers around it are those of its view, as in SwiftUI.
    fn access_plain(&self, id: NodeId) -> bool {
        let node = &self.tree.nodes[id];
        node.prim.name().starts_with(|c: char| c.is_ascii_lowercase())
            && !node.prim.is_overlay()
            && of(self, id).is_none()
            && self.tree.live_children_iter(id).count() == 1
            && !self.access_says(id)
    }

    /// The `.on_tap` of the element `view`, under or over it through plain modifiers and accessibility ones:
    /// what a screen reader's press runs.
    fn access_tap(&self, view: NodeId) -> Option<crate::Action> {
        let any = |n: NodeId| self.tree.nodes[n].prim.as_ref() as &dyn std::any::Any;
        let down = std::iter::successors(Some(view), |&n| {
            self.access_plain(n)
                .then(|| self.tree.live_children_iter(n).next())
                .flatten()
        });
        let up = std::iter::successors(self.tree.nodes[view].parent, |&n| self.tree.nodes[n].parent)
            .take_while(|&n| of(self, n).is_some() || self.access_plain(n));
        let mut tap = None;
        for n in down.chain(up) {
            if any(n).downcast_ref::<HitTestingPrim>().is_some_and(|h| !h.allows) {
                return None;
            }
            if tap.is_none() {
                tap = any(n).downcast_ref::<TapGesture>().map(|t| t.action.clone());
            }
        }
        tap
    }

    fn access_says(&self, id: NodeId) -> bool {
        let node = &self.tree.nodes[id];
        node.prim.accessibility(node.state.as_ref(), &node.env).is_some()
    }

    /// The view that the accessibility modifiers starting at `id` are about: the one right under them, or
    /// the control further down, through plain modifiers. `accessibility_element` makes an element of its
    /// own, right there.
    fn access_view(&self, id: NodeId) -> NodeId {
        let mut element = false;
        let mut under = id;
        while let Some(a) = of(self, under) {
            element |= a.element.is_some();
            match self.tree.live_children_iter(under).next() {
                Some(c) => under = c,
                None => return under,
            }
        }
        if under == id || element {
            return under;
        }
        let mut view = under;
        loop {
            if self.access_says(view) {
                return view;
            }
            let through = match of(self, view) {
                Some(a) => a.element.is_none(),
                None => self.access_plain(view),
            };
            match self.tree.live_children_iter(view).next() {
                Some(c) if through && !self.access_skipped(c) => view = c,
                _ => return under,
            }
        }
    }

    /// The modifiers on the view `view` (see [`Self::access_view`]), added up.
    fn access_mods(&self, view: NodeId) -> AccessibilityPrim {
        let mut chain = Vec::new();
        let says = self.access_says(view);
        let (mut element, mut through) = (false, false);
        let mut n = self.tree.nodes[view].parent;
        while let Some(p) = n {
            match of(self, p) {
                Some(a) if through && a.element.is_some() => break,
                Some(a) => {
                    element |= a.element.is_some();
                    chain.push(a);
                }
                None if says && !element && self.access_plain(p) => through = true,
                None => break,
            }
            n = self.tree.nodes[p].parent;
        }
        let mut m = AccessibilityPrim::default();
        for a in chain {
            m.merge_outer(a);
        }
        m
    }

    /// A view that is drawn, and read (not inside a closed sheet, popover or menu).
    fn access_skipped(&self, id: NodeId) -> bool {
        let node = &self.tree.nodes[id];
        node.leaving
            || (node.prim.is_overlay() && node.rect.width() <= 0.0 && node.rect.height() <= 0.0)
            || self.tree.unshown_variant(id)
    }

    fn access_walk(&self, id: NodeId, b: &mut Build, out: &mut Vec<(AkId, f64)>) {
        if self.access_skipped(id) {
            return;
        }
        // The modifiers, then the view under them.
        let view = self.access_view(id);
        let mods = if view == id {
            AccessibilityPrim::default()
        } else {
            self.access_mods(view)
        };
        if mods.hidden == Some(true) {
            return;
        }
        let node = &self.tree.nodes[view];
        // An image says nothing without a label: a decoration (SwiftUI reads its name, Veka has none).
        let info = node
            .prim
            .accessibility(node.state.as_ref(), &node.env)
            .filter(|i| i.role != Role::Image || mods.label.is_some() || i.label.is_some())
            // The lines of a menu are right in it, not in the view that scrolls them.
            .filter(|i| {
                let up = node
                    .parent
                    .map(|p| self.tree.nodes[p].prim.as_ref() as &dyn std::any::Any);
                i.role != Role::ScrollView || !up.is_some_and(|p| p.is::<crate::views::MenuPrim>())
            });
        let modified = mods.label.is_some()
            || mods.value.is_some()
            || mods.add_traits != AccessibilityTraits::NONE
            || mods.element.is_some()
            || !mods.actions.is_empty()
            || mods.adjustable.is_some()
            || mods.identifier.is_some()
            || mods.heading.is_some()
            || mods.focused.is_some();
        if info.is_none() && !modified {
            for c in self.tree.live_children_iter(view).collect::<Vec<_>>() {
                self.access_walk(c, b, out);
            }
            return;
        }
        let info = info.unwrap_or_else(|| AccessInfo::new(Role::GenericContainer));
        let (ak, children_behavior) = self.access_node(view, info, &mods);
        let me = ak_id(view);
        b.emitted.insert(view, me);
        let mut ak = ak;
        if let Some(picker) = self.access_picker(view) {
            self.access_picker_parts(view, picker, &mods, &mut ak, b);
        } else if children_behavior == AccessibilityChildBehavior::Contain {
            let mut kids = Vec::new();
            for c in self.tree.live_children_iter(view).collect::<Vec<_>>() {
                self.access_walk(c, b, &mut kids);
            }
            ak.set_children(sorted(kids));
        }
        b.nodes.push((me, ak));
        out.push((me, mods.sort_priority.unwrap_or(0.0)));
    }

    fn access_picker(&self, id: NodeId) -> Option<&PickerPrim> {
        (self.tree.nodes[id].prim.as_ref() as &dyn std::any::Any).downcast_ref::<PickerPrim>()
    }

    /// A picker's children are its label, a text for each choice, the chevron and the menu: the label
    /// names it, the segments are radio buttons and a menu picker says its choice.
    fn access_picker_parts(
        &self,
        view: NodeId,
        picker: &PickerPrim,
        mods: &AccessibilityPrim,
        ak: &mut Node,
        b: &mut Build,
    ) {
        let kids: Vec<NodeId> = self.tree.live_children_iter(view).collect();
        let [label, choices @ .., _chevron, menu] = kids.as_slice() else {
            return;
        };
        if mods.label.is_none() {
            let name = self.access_texts(*label).join(" ");
            if !name.is_empty() {
                ak.set_label(name);
            }
        }
        let current = (picker.index.get)();
        let mut parts = Vec::new();
        if picker.style == PickerStyle::Segmented {
            let disabled = self.tree.nodes[view].env.disabled;
            for (i, &c) in choices.iter().enumerate() {
                let mut n = Node::new(Role::RadioButton);
                n.set_bounds(ak_rect(self.tree.window_rect(c)));
                n.set_label(self.access_texts(c).join(" "));
                let chosen = current == Some(i);
                n.set_selected(chosen);
                n.set_toggled(if chosen { Toggled::True } else { Toggled::False });
                if disabled {
                    n.set_disabled();
                } else {
                    n.add_action(AkAction::Click);
                }
                let id = ak_id(c);
                b.nodes.push((id, n));
                parts.push((id, 0.0));
            }
        } else {
            if mods.value.is_none()
                && let Some(&c) = current.and_then(|i| choices.get(i))
            {
                ak.set_value(self.access_texts(c).join(" "));
            }
            // The menu, when it is open.
            self.access_walk(*menu, b, &mut parts);
        }
        ak.set_children(sorted(parts));
    }

    /// The node of a view, and what becomes of the views inside it.
    fn access_node(
        &self,
        view: NodeId,
        info: AccessInfo,
        mods: &AccessibilityPrim,
    ) -> (Node, AccessibilityChildBehavior) {
        let node = &self.tree.nodes[view];
        let traits = AccessibilityTraits(mods.add_traits.0 & !mods.remove_traits.0);
        let removed = mods.remove_traits;
        let mut role = info.role;
        if traits.contains(AccessibilityTraits::IS_HEADER) || mods.heading.is_some() {
            role = Role::Heading;
        } else if traits.contains(AccessibilityTraits::IS_BUTTON) {
            role = Role::Button;
        } else if traits.contains(AccessibilityTraits::IS_LINK) {
            role = Role::Link;
        } else if traits.contains(AccessibilityTraits::IS_IMAGE) {
            role = Role::Image;
        } else if traits.contains(AccessibilityTraits::IS_SEARCH_FIELD) {
            role = Role::SearchInput;
        } else if traits.contains(AccessibilityTraits::IS_TOGGLE) && info.toggled.is_none() {
            role = Role::Switch;
        }
        if (removed.contains(AccessibilityTraits::IS_BUTTON) && role == Role::Button)
            || (removed.contains(AccessibilityTraits::IS_LINK) && role == Role::Link)
            || (removed.contains(AccessibilityTraits::IS_HEADER) && role == Role::Heading)
        {
            role = Role::GenericContainer;
        }
        let behavior = match mods.element {
            Some(b) => b,
            None if info.leaf => AccessibilityChildBehavior::Combine,
            None => AccessibilityChildBehavior::Contain,
        };
        let mut n = Node::new(role);
        n.set_bounds(ak_rect(self.tree.window_rect(view)));
        let label = mods.label.clone().or(info.label.clone()).or_else(|| {
            (behavior == AccessibilityChildBehavior::Combine)
                .then(|| self.access_texts(view).join(" "))
                .filter(|t| !t.is_empty())
        });
        // A text says itself in its value: a heading made of a text keeps it as its label.
        if role == Role::Label {
            // Its label replaces its text, and a value set by `.accessibility_value` follows it.
            let text = match (mods.label.clone(), mods.value.clone()) {
                (Some(l), Some(v)) => Some(format!("{l}, {v}")),
                (Some(l), None) => Some(l),
                (None, v) => v.or(info.value.clone()).or(label.clone()),
            };
            if let Some(t) = text {
                n.set_value(t);
            }
        } else {
            if let Some(l) = label.or_else(|| (role == Role::Heading).then(|| info.value.clone()).flatten()) {
                n.set_label(l);
            }
            if let Some(v) = mods.value.clone().or(info.value.clone()) {
                n.set_value(v);
            }
        }
        if let Some(h) = &mods.hint {
            n.set_description(h.clone());
        }
        if let Some(id) = &mods.identifier {
            n.set_author_id(id.clone());
        }
        if let Some(level) = mods.heading.filter(|l| l.number() > 0) {
            n.set_level(level.number());
        }
        if let Some(t) = info.toggled {
            n.set_toggled(t);
        } else if traits.contains(AccessibilityTraits::IS_TOGGLE) {
            // A switch of one's own is on with `.isSelected`.
            let on = traits.contains(AccessibilityTraits::IS_SELECTED);
            n.set_toggled(if on { Toggled::True } else { Toggled::False });
        }
        if let Some((v, lo, hi, step)) = info.numeric {
            n.set_numeric_value(v);
            n.set_min_numeric_value(lo);
            n.set_max_numeric_value(hi);
            n.set_numeric_value_step(step);
        }
        let selected = info.selected.unwrap_or(false)
            || (traits.contains(AccessibilityTraits::IS_SELECTED)
                && !traits.contains(AccessibilityTraits::IS_TOGGLE));
        if selected || info.selected.is_some() {
            n.set_selected(selected);
        }
        if let Some(e) = info.expanded {
            n.set_expanded(e);
        }
        if let Some(p) = &info.placeholder {
            n.set_placeholder(p.clone());
        }
        if info.read_only {
            n.set_read_only();
        }
        if traits.contains(AccessibilityTraits::IS_MODAL) {
            n.set_modal();
        }
        if node.env.disabled {
            n.set_disabled();
        } else {
            for a in &info.actions {
                n.add_action(*a);
            }
            if self.access_tap(view).is_some() {
                n.add_action(AkAction::Click);
            }
            if mods.adjustable.is_some() {
                n.add_action(AkAction::Increment);
                n.add_action(AkAction::Decrement);
            }
            if !mods.actions.is_empty() {
                n.add_action(AkAction::CustomAction);
                n.set_custom_actions(
                    mods.actions
                        .iter()
                        .enumerate()
                        .map(|(i, (name, _))| CustomAction {
                            id: i as i32,
                            description: name.clone(),
                        })
                        .collect::<Vec<_>>(),
                );
            }
        }
        if self.can_focus(view) {
            n.add_action(AkAction::Focus);
        }
        (n, behavior)
    }

    /// The texts inside a view that are read (for a label made of them).
    fn access_texts(&self, id: NodeId) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if self.access_skipped(n) || of(self, n).is_some_and(|a| a.hidden == Some(true)) {
                continue;
            }
            if let Some(a) = of(self, n).filter(|a| a.label.is_some()) {
                out.push(a.label.clone().unwrap_or_default());
                continue;
            }
            let node = &self.tree.nodes[n];
            if let Some(t) =
                (node.prim.as_ref() as &dyn std::any::Any).downcast_ref::<crate::views::TextPrim>()
            {
                out.push(t.content.clone());
            }
            let kids: Vec<NodeId> = self.tree.live_children_iter(n).collect();
            stack.extend(kids.into_iter().rev());
        }
        out
    }

    /// Does what a screen reader asks: click, focus, increase, set a value, run a named action. Returns
    /// `true` if a new frame is needed.
    pub fn perform_accessibility_action(&mut self, request: ActionRequest) -> bool {
        let _active = crate::undo::activate(self.id);
        let id = NodeId::from(KeyData::from_ffi(request.target_node.0));
        if !self.tree.nodes.contains_key(id) {
            return false;
        }
        if self.needs_layout || crate::state::has_dirty(self.id) {
            self.frame();
        }
        let mods = self.access_mods(id);
        let node = &self.tree.nodes[id];
        let prim = node.prim.clone();
        let req = match (request.action, &request.data) {
            (AkAction::Click, _) => {
                let own = prim
                    .accessibility(node.state.as_ref(), &node.env)
                    .is_some_and(|i| i.actions.contains(&AkAction::Click));
                if !own && let Some(a) = self.access_tap(id) {
                    if node.env.disabled {
                        return false;
                    }
                    crate::undo::for_surface(self.id).group("", || a.call());
                    self.tree.layout_all = true;
                    self.needs_layout = true;
                    return true;
                }
                // A line scrolled out of its menu is shown first: it is pressed where it is.
                if self.in_menu(id) {
                    let rect = node.layout_rect;
                    self.reveal_from(id, rect, None, false);
                }
                let p = self.tree.to_window(id).apply(self.tree.nodes[id].rect.center());
                let button = crate::PointerButton::Primary;
                self.handle(crate::InputEvent::PointerMoved { position: p });
                self.handle(crate::InputEvent::PointerDown { position: p, button });
                return self.handle(crate::InputEvent::PointerUp { position: p, button });
            }
            (AkAction::Focus, _) => {
                if self.can_focus(id) {
                    self.set_focus(Some(id));
                }
                if let Some(f) = &mods.focused {
                    (f.0.set)(true);
                }
                return true;
            }
            (AkAction::Blur, _) => {
                if let Some(f) = &mods.focused {
                    (f.0.set)(false);
                }
                return true;
            }
            (AkAction::CustomAction, Some(ActionData::CustomAction(i))) => {
                if let Some((_, a)) = mods.actions.get(*i as usize) {
                    a.call();
                }
                return true;
            }
            (AkAction::Increment | AkAction::Decrement, _) if mods.adjustable.is_some() => {
                let dir = if request.action == AkAction::Increment {
                    AccessibilityAdjustmentDirection::Increment
                } else {
                    AccessibilityAdjustmentDirection::Decrement
                };
                (mods.adjustable.as_ref().expect("adjustable").0)(dir);
                return true;
            }
            (AkAction::Increment, _) => AccessRequest::Increment,
            (AkAction::Decrement, _) => AccessRequest::Decrement,
            (AkAction::SetValue, Some(ActionData::Value(v))) => AccessRequest::SetValue(v.to_string()),
            (AkAction::SetValue, Some(ActionData::NumericValue(v))) => AccessRequest::SetNumber(*v),
            _ => return false,
        };
        match prim.accessibility_request(node.state.as_ref(), &req) {
            Some(a) => {
                let undo = crate::undo::for_surface(self.id);
                undo.group("", || a.call());
                self.tree.layout_all = true;
                self.needs_layout = true;
                true
            }
            None => false,
        }
    }
}

fn ak_rect(r: veka_foundation::Rect) -> AkRect {
    AkRect {
        x0: r.x() as f64,
        y0: r.y() as f64,
        x1: r.max_x() as f64,
        y1: r.max_y() as f64,
    }
}

/// The children in the order of their `.accessibility_sort_priority` (the higher first), then of the tree.
fn sorted(mut children: Vec<(AkId, f64)>) -> Vec<AkId> {
    children.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    children.into_iter().map(|(id, _)| id).collect()
}
