//! The retained tree: one node per primitive or composed view. It keeps the state, the resolved environment
//! and the computed layout, and is updated only where the `Element`s changed.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use slotmap::{SlotMap, new_key_type};
use veka_foundation::{Point, Rect, Size, Transform2D};
use veka_graphics::{DrawCommand, DrawList};
use veka_text::TextSystem;

use crate::anim::NodeAnims;
use crate::element::{Element, ElementKind, Key, Props};
use crate::env::Environment;
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};
use crate::state::{self, Owner, StateKey};
use crate::views::data_flow::{EnvValues, same_values, values_above, with_values};

new_key_type! {
    /// Identifier of a node of the tree.
    pub struct NodeId;
}

pub(crate) struct ComponentData {
    pub render: Rc<dyn Fn() -> Element>,
    pub hooks: Vec<StateKey>,
    /// What it was made from, when it can be compared.
    props: Option<Props>,
    /// The environment values it was last evaluated with.
    values: EnvValues,
    /// The [`Tree::generation`] it was last evaluated in.
    generation: u32,
    /// It, or a view inside it, reads something that Veka does not watch: always evaluated again.
    outside: Cell<bool>,
}

pub(crate) struct Node {
    pub prim: Rc<dyn Primitive>,
    /// The type of the primitive, or of the composed view and its `tag`.
    pub type_id: (TypeId, u64),
    pub key: Option<Key>,
    /// The element's place as written (`.vk`), see `Element::add_site`.
    pub site: Option<u64>,
    pub component: Option<ComponentData>,
    pub children: Vec<NodeId>,
    pub parent: Option<NodeId>,
    pub state: Box<dyn Any>,
    pub env: Rc<Environment>,
    /// The environment `env` was made from: the same one again gives the same `env`.
    env_parent: Option<Rc<Environment>>,
    /// The environment of the children, when it is not `env` (the rows of a `Form`).
    child_env: Option<Rc<Environment>>,
    /// `env` must be made again: the primitive changed.
    env_dirty: bool,
    /// Something changed here or below since the last layout (see [`Tree::touch`]). The nodes around a
    /// touched node are touched too.
    touched: bool,
    /// The layout of the whole subtree depends on nothing outside it ([`Primitive::local_layout`]): as long
    /// as nothing in it is touched, its sizes and places are kept.
    pub local: bool,
    /// The subtree is laid out for `layout_rect`.
    placed: bool,
    /// From the origin of the parent to the one of this node, at the last layout: a local subtree that only
    /// moves is moved without being laid out again.
    from_parent: (f32, f32),
    /// Something changed here or below that Anima has not seen: another primitive, another place, a view
    /// that came or left.
    pub stale: bool,
    /// `reach` must be computed again.
    reach_stale: bool,
    /// What the subtree covers, in the coordinates of this node: outside of it, no view of it has its
    /// rectangle.
    pub reach: Rect,
    /// Everything in the subtree draws close to its rectangle ([`Primitive::paints_near`]).
    near: bool,
    /// The kinds of views in the subtree (see [`marks`]), to find them without visiting every node.
    marks: u16,
    /// The displayed rectangle (the one that is drawn and receives the pointer). During a layout animation,
    /// it goes from the former rectangle to `layout_rect`.
    pub rect: Rect,
    /// The rectangle computed by the last layout.
    pub layout_rect: Rect,
    /// `layout_rect` at Anima's last pass (`None`: a node just inserted).
    pub last_layout: Option<Rect>,
    /// The primitive displayed during an animation of values (otherwise: `prim`).
    pub shown: Option<Rc<dyn Primitive>>,
    /// The former primitive, if it was replaced since Anima's last pass.
    pub prev: Option<Rc<dyn Primitive>>,
    /// The node is leaving the tree: it has no place and no pointer any more, and is still drawn for the time
    /// of its transition.
    pub leaving: bool,
    /// Its sizes since the last time something in the subtree was touched.
    pub cache: Vec<(Proposal, Size)>,
    /// The declaration of a previewed source this view is built from (`.source_mark`).
    pub source: Option<crate::views::PackedSource>,
    /// What a layer (a menu, a popover, a sheet) last drew inside its surface: once closed it is gone, and its
    /// content still fades while the surface goes back into its control.
    pub kept: RefCell<Option<Rc<DrawList>>>,
}

impl Node {
    /// The primitive to draw.
    pub fn shown(&self) -> &Rc<dyn Primitive> {
        self.shown.as_ref().unwrap_or(&self.prim)
    }
}

/// The primitive of a composed view: transparent, it contains the result of the view.
struct ComponentPrim;

impl Primitive for ComponentPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "component"
    }
}

pub(crate) struct Tree {
    pub nodes: SlotMap<NodeId, Node>,
    pub surface: u32,
    /// Number of nodes created since the start (for the tests of reuse).
    pub created: usize,
    /// The running animations, by node.
    pub anims: HashMap<NodeId, NodeAnims>,
    /// The view that has the keyboard focus.
    pub focused: Option<NodeId>,
    /// The focus came from a click, and no key was used since: a `.focusable()` view shows no ring.
    pub focus_by_pointer: bool,
    /// One more layout is asked for (a `LazyVStack` measured new rows).
    pub relayout: bool,
    /// Nodes that asked for ticks during layout ([`crate::primitive::LayoutCx::request_tick`]).
    pub tick_requests: Vec<NodeId>,
    /// Pixels per point of the surface.
    pub scale: f32,
    /// The control clicked since the last layout: a sheet that opens with it comes out of it.
    pub pressed: Option<NodeId>,
    /// The environment of a node before its first layout.
    blank_env: Rc<Environment>,
    /// While drawing: the part of the coordinates in use that shows (the rectangle of the scroll view
    /// around). `None`: unknown, everything is drawn.
    pub view: std::cell::Cell<Option<Rect>>,
    /// Every node is laid out again at the next layout, touched or not.
    pub layout_all: bool,
    /// Counts the times every view had to be evaluated again ([`Tree::renew`]).
    generation: u32,
    /// What this frame draws over the window's views, under the open layers (see [`paint_above`]).
    pub above: RefCell<Vec<DrawList>>,
    /// Where a menu or a popover that does not fit in the window can go, in the window's coordinates: the free area
    /// of its screen. `None`: the host shows nothing out of the window.
    pub overlay_area: Option<Rect>,
    /// A view that asked during the layout to be shown ([`LayoutCx::reveal`](crate::primitive::LayoutCx::reveal)).
    pub reveal: Option<NodeId>,
}

impl Tree {
    /// The rectangle of the declaration at `pos` (`Element::source_mark`) in the subtree of `node`.
    pub(crate) fn source_rect(&self, node: NodeId, pos: crate::views::SourcePos) -> Option<Rect> {
        let pos = crate::views::PackedSource::new(pos)?;
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if node.source == Some(pos) && !node.leaving {
                return Some(node.rect);
            }
            stack.extend(node.children.iter().rev().copied());
        }
        None
    }
    /// The control clicked since the last layout, and its place. A line of a menu stands for the button of
    /// the menu, which closes.
    pub fn clicked(&self) -> Option<(NodeId, Rect)> {
        let id = self.pressed.filter(|&id| self.nodes.contains_key(id))?;
        let menu = std::iter::successors(Some(id), |&n| self.nodes[n].parent)
            .filter(|&n| self.nodes[n].prim.name() == "Menu" && self.nodes[n].prim.is_overlay())
            .last();
        let id = match menu {
            Some(m) => self.nodes[m].parent?,
            None => id,
        };
        Some((id, self.nodes[id].rect))
    }

    /// Every text is measured again (fonts were added).
    pub fn invalidate_text(&mut self) {
        self.layout_all = true;
        for (_, node) in self.nodes.iter_mut() {
            node.cache.clear();
            if let Some(t) = node.state.downcast_mut::<crate::views::TextState>() {
                t.clear();
            }
        }
    }

    pub fn new(surface: u32) -> Self {
        Self {
            nodes: SlotMap::with_key(),
            surface,
            created: 0,
            anims: HashMap::new(),
            focused: None,
            focus_by_pointer: false,
            relayout: false,
            tick_requests: Vec::new(),
            scale: 1.0,
            pressed: None,
            blank_env: Rc::new(Environment::default()),
            view: std::cell::Cell::new(None),
            layout_all: false,
            generation: 0,
            above: RefCell::new(Vec::new()),
            overlay_area: None,
            reveal: None,
        }
    }

    /// Whether an open layer at `rect` is shown out of the window `win`, by the host.
    pub fn leaves(&self, win: Rect, rect: Rect) -> bool {
        self.overlay_area.is_some()
            && rect.width() > 0.0
            && rect.height() > 0.0
            && !(rect.x() >= win.x() - 0.5
                && rect.y() >= win.y() - 0.5
                && rect.max_x() <= win.max_x() + 0.5
                && rect.max_y() <= win.max_y() + 0.5)
    }

    /// The rectangle of the whole window, from any of its nodes.
    pub fn root_rect(&self, mut id: NodeId) -> Rect {
        while let Some(p) = self.nodes[id].parent {
            id = p;
        }
        self.nodes[id].layout_rect
    }

    /// Creates the node of an element and its whole subtree.
    pub fn insert(&mut self, element: Element, parent: Option<NodeId>) -> NodeId {
        let key = element.key;
        let site = element.site;
        let source = element.source;
        let (prim, type_id, component, children): (Rc<dyn Primitive>, (TypeId, u64), _, Vec<Element>) =
            match element.kind {
                ElementKind::Primitive { prim, children } => {
                    let t = (prim.as_ref() as &dyn Any).type_id();
                    (prim, (t, 0), None, children)
                }
                ElementKind::Component {
                    render,
                    type_id,
                    tag,
                    given,
                    ..
                } => (
                    Rc::new(ComponentPrim),
                    (type_id, tag),
                    Some(ComponentData {
                        render,
                        hooks: Vec::new(),
                        props: given.and_then(|g| g.props),
                        values: EnvValues::default(),
                        generation: self.generation,
                        outside: Cell::new(false),
                    }),
                    Vec::new(),
                ),
            };
        let state = prim.create_state();
        let id = self.nodes.insert(Node {
            prim,
            type_id,
            key,
            site,
            component,
            children: Vec::new(),
            parent,
            state,
            env: self.blank_env.clone(),
            env_parent: None,
            child_env: None,
            env_dirty: true,
            touched: true,
            local: false,
            placed: false,
            from_parent: (0.0, 0.0),
            stale: true,
            reach_stale: true,
            reach: Rect::ZERO,
            near: false,
            marks: marks::ALL,
            rect: Rect::ZERO,
            layout_rect: Rect::ZERO,
            last_layout: None,
            shown: None,
            prev: None,
            leaving: false,
            cache: Vec::new(),
            source,
            kept: RefCell::new(None),
        });
        self.created += 1;
        if self.nodes[id].component.is_some() {
            self.rebuild(id);
        } else {
            let kids = children.into_iter().map(|c| self.insert(c, Some(id))).collect();
            self.nodes[id].children = kids;
        }
        id
    }

    /// Removes a node, its subtree and their states.
    pub fn remove(&mut self, id: NodeId) {
        self.anims.remove(&id);
        if self.focused == Some(id) {
            self.focused = None;
        }
        if let Some(node) = self.nodes.remove(id) {
            if let Some(c) = &node.component {
                state::drop_states(&c.hooks);
            }
            for child in node.children {
                self.remove(child);
            }
        }
    }

    /// `id` is laid out again at the next layout, and what is around it: its primitive, its state or its
    /// children changed.
    pub fn touch(&mut self, id: NodeId) {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|n| self.nodes.get_mut(n)) {
            if std::mem::replace(&mut node.touched, true) {
                break;
            }
            at = node.parent;
        }
        self.mark_stale(id);
        self.mark_reach(id);
    }

    /// Anima has something to see in `id`.
    pub fn mark_stale(&mut self, id: NodeId) {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|n| self.nodes.get_mut(n)) {
            if std::mem::replace(&mut node.stale, true) {
                break;
            }
            at = node.parent;
        }
    }

    /// The rectangle of `id`, or what moves its content, changed.
    pub fn mark_reach(&mut self, id: NodeId) {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|n| self.nodes.get_mut(n)) {
            if std::mem::replace(&mut node.reach_stale, true) {
                break;
            }
            at = node.parent;
        }
    }

    /// Computes again what each subtree covers, where a rectangle changed.
    pub fn update_reach(&mut self, id: NodeId) {
        if !std::mem::replace(&mut self.nodes[id].reach_stale, false) {
            return;
        }
        let mut inner: Option<Rect> = None;
        let mut i = 0;
        while let Some(&child) = self.nodes[id].children.get(i) {
            i += 1;
            self.update_reach(child);
            let c = &self.nodes[child];
            let r = if c.prim.is_overlay() && c.rect.width() > 0.0 {
                // A layer is over the window, whatever moves the views around it.
                EVERYWHERE
            } else {
                c.reach
            };
            inner = Some(inner.map_or(r, |i| union(i, r)));
        }
        let node = &self.nodes[id];
        let drawn_elsewhere = self.anims.get(&id).is_some_and(|a| a.in_transition());
        let reach = match inner {
            _ if drawn_elsewhere => EVERYWHERE,
            None => node.rect,
            Some(r) if r == EVERYWHERE => r,
            Some(r) => match node.shown().content_transform(node.rect) {
                Some(t) => union(node.rect, bounds(&t, r)),
                None => union(node.rect, r),
            },
        };
        self.nodes[id].reach = reach;
    }

    /// Whether a view of the subtree of `id` may be at `p` (in the coordinates of `id`).
    pub fn reaches(&self, id: NodeId, p: Point) -> bool {
        let node = &self.nodes[id];
        // Since the last frame, a view came or changed.
        if node.reach_stale {
            return true;
        }
        let r = node.reach;
        p.x >= r.x() - 1.0 && p.x <= r.max_x() + 1.0 && p.y >= r.y() - 1.0 && p.y <= r.max_y() + 1.0
    }

    /// The live nodes of the subtree of `id` of one of the kinds `wanted`, in the order of the tree.
    pub fn marked(&self, id: NodeId, wanted: u16) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = smallvec::SmallVec::<[NodeId; 32]>::new();
        stack.push(id);
        while let Some(id) = stack.pop() {
            let node = &self.nodes[id];
            if !node.touched && node.marks & wanted == 0 {
                continue;
            }
            if marks::of(node.prim.as_ref()) & wanted != 0 {
                out.push(id);
            }
            stack.extend(
                node.children
                    .iter()
                    .rev()
                    .copied()
                    .filter(|&c| !self.nodes[c].leaving),
            );
        }
        out
    }

    /// Whether the subtree of `id` may have a view of one of the kinds `wanted`.
    pub fn may_hold(&self, id: NodeId, wanted: u16) -> bool {
        let node = &self.nodes[id];
        node.touched || node.marks & wanted != 0
    }

    /// The subtree `id`, made during the layout of `parent`, is in the marks of the nodes around it.
    pub fn add_marks(&mut self, id: NodeId, parent: NodeId) {
        let marks = self.nodes[id].marks;
        let mut at = Some(parent);
        while let Some(node) = at.and_then(|n| self.nodes.get_mut(n)) {
            if node.marks & marks == marks {
                break;
            }
            node.marks |= marks;
            at = node.parent;
        }
    }

    /// The next placement of `id` places its children, even at the same rectangle (a scroll view that moved).
    pub fn unplace(&mut self, id: NodeId) {
        self.nodes[id].placed = false;
    }

    /// [`touch`](Self::touch), when what `id` gives its children ([`Primitive::update_env`]) changed too.
    pub fn touch_env(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.env_dirty = true;
            self.touch(id);
        }
    }

    /// Takes a node out of its parent's list, then removes it.
    pub fn detach(&mut self, id: NodeId) {
        if let Some(p) = self.nodes.get(id).and_then(|n| n.parent)
            && let Some(parent) = self.nodes.get_mut(p)
        {
            parent.children.retain(|&c| c != id);
            self.touch(p);
        }
        self.remove(id);
    }

    /// The children that are not on their way out.
    pub fn live_children(&self, id: NodeId) -> Vec<NodeId> {
        self.live_children_iter(id).collect()
    }

    /// As [`live_children`](Self::live_children), without allocating.
    pub fn live_children_iter(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes[id]
            .children
            .iter()
            .copied()
            .filter(|&c| !self.nodes[c].leaving)
    }

    /// A value a modifier gives to a view as its parent sees it (`.layout_priority`, `.z_index`): read on
    /// the node, or on the modifiers inside it (one child each, a name in lower case, as `padding`).
    fn modifier_value(
        &self,
        mut id: NodeId,
        f: impl Fn(&dyn crate::primitive::Primitive) -> Option<f32>,
    ) -> f32 {
        loop {
            let node = &self.nodes[id];
            if let Some(v) = f(node.prim.as_ref()) {
                return v;
            }
            let modifier = node.prim.name().starts_with(|c: char| c.is_ascii_lowercase());
            match (modifier, node.children.as_slice()) {
                (true, [only]) => id = *only,
                _ => return 0.0,
            }
        }
    }

    /// The `.layout_priority` of a child (0 by default).
    pub fn layout_priority_of(&self, id: NodeId) -> f32 {
        self.modifier_value(id, |p| p.layout_priority())
    }

    /// The `.z_index` of a child (0 by default).
    pub fn z_index_of(&self, id: NodeId) -> f32 {
        self.modifier_value(id, |p| p.z_index())
    }

    /// `children` in drawing order: by `.z_index`, in their order for the same index.
    pub fn in_z_order(&self, mut children: Vec<NodeId>) -> Vec<NodeId> {
        if children.iter().any(|&c| self.z_index_of(c) != 0.0) {
            children.sort_by(|&a, &b| self.z_index_of(a).total_cmp(&self.z_index_of(b)));
        }
        children
    }

    /// The live children in drawing order (the last one is above): for hit testing, walk it backwards.
    pub fn live_children_z(&self, id: NodeId) -> Vec<NodeId> {
        self.in_z_order(self.live_children(id))
    }

    /// `id` is a variant that its `ViewThatFits` doesn't show: it is laid out with no size, and is neither
    /// read by screen readers nor reached by the keyboard or the pointer.
    pub(crate) fn unshown_variant(&self, id: NodeId) -> bool {
        self.nodes[id].parent.is_some_and(|parent| {
            let parent = &self.nodes[parent];
            (parent.prim.as_ref() as &dyn Any).is::<crate::views::ViewThatFitsPrim>()
                && parent
                    .state
                    .downcast_ref::<crate::views::ViewThatFitsState>()
                    .is_some_and(|st| !st.shows(id))
        })
    }

    /// The live children from the top one down (the order of hit testing). Allocates only when a child
    /// has a `.z_index`: a hit test visits every node, many times per frame while the pointer moves.
    /// Of a `ViewThatFits`, only the variant shown: the views of the others keep a size, over it.
    pub fn live_children_top_first(&self, id: NodeId) -> TopFirst<'_> {
        let children = &self.nodes[id].children;
        if (self.nodes[id].prim.as_ref() as &dyn Any).is::<crate::views::ViewThatFitsPrim>() {
            let mut shown = self.live_children(id);
            shown.retain(|&c| !self.unshown_variant(c));
            TopFirst::Sorted(shown.into_iter().rev())
        } else if children.iter().any(|&c| self.z_index_of(c) != 0.0) {
            TopFirst::Sorted(self.live_children_z(id).into_iter().rev())
        } else {
            TopFirst::Plain(self, children.iter().rev())
        }
    }

    /// Evaluates a composed view again and updates its content.
    pub fn rebuild(&mut self, id: NodeId) {
        // A view on its way out keeps its last look: what it reads may be gone already (the view of a
        // program reloaded without it).
        if self.in_leaving(id) {
            return;
        }
        let Some(comp) = self.nodes.get_mut(id).and_then(|n| n.component.as_mut()) else {
            return;
        };
        let render = comp.render.clone();
        let hooks = std::mem::take(&mut comp.hooks);
        state::begin_frame(
            Owner {
                surface: self.surface,
                node: id,
            },
            hooks,
        );
        // The tree is not borrowed during the user's code (the environment values are copied before).
        let values = values_above(self, id);
        let (element, outside) = state::watch_outside(|| with_values(values.clone(), || render()));
        let hooks = state::end_frame();
        let generation = self.generation;
        if let Some(comp) = self.nodes[id].component.as_mut() {
            comp.hooks = hooks;
            comp.values = values;
            comp.generation = generation;
        }
        if outside {
            self.note_outside(id);
        }
        self.reconcile_children(id, vec![element]);
    }

    /// What `id` shows comes from something that Veka does not watch ([`state::reads_outside`]).
    pub fn note_outside(&self, id: NodeId) {
        let mut at = Some(id);
        while let Some(node) = at.map(|n| &self.nodes[n]) {
            if let Some(comp) = &node.component {
                comp.outside.set(true);
            }
            at = node.parent;
        }
    }

    /// What the views read may have changed without Veka knowing: each is evaluated again when what holds
    /// it is, even if it is made from the same values.
    pub fn renew(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// The composed view `id`, made again from `props`, would show what it shows already.
    fn unchanged(&self, id: NodeId, props: Option<&Props>) -> bool {
        let Some(comp) = &self.nodes[id].component else {
            return false;
        };
        comp.generation == self.generation
            && !comp.outside.get()
            && matches!((&comp.props, props), (Some(old), Some(new)) if old.same(new))
            && same_values(&comp.values, &values_above(self, id))
    }

    /// `id` or a view around it is leaving the tree (it plays its removal transition).
    fn in_leaving(&self, id: NodeId) -> bool {
        let mut at = Some(id);
        while let Some(n) = at {
            let node = &self.nodes[n];
            if node.leaving {
                return true;
            }
            at = node.parent;
        }
        false
    }

    /// The node and the element are of the same type (the node can be updated).
    pub fn same_type(&self, id: NodeId, element: &Element) -> bool {
        self.nodes[id].type_id == element_type(element)
    }

    /// Updates `id` with a new element of the same type.
    pub fn update_node(&mut self, id: NodeId, element: Element) {
        self.update(id, element);
    }

    /// Updates `id` with a new element of the same type.
    fn update(&mut self, id: NodeId, element: Element) {
        self.nodes[id].source = element.source;
        self.nodes[id].site = element.site;
        match element.kind {
            ElementKind::Primitive { prim, children } => {
                let node = &mut self.nodes[id];
                let manages = prim.manages_children();
                let same = node.prim.same_layout(prim.as_ref());
                let old = std::mem::replace(&mut node.prim, prim);
                // The first replacement since Anima's last pass keeps the former one.
                if node.prev.is_none() {
                    node.prev = Some(old);
                }
                if same {
                    self.mark_stale(id);
                } else {
                    self.touch_env(id);
                }
                if !manages {
                    self.reconcile_children(id, children);
                }
            }
            ElementKind::Component { render, given, .. } => {
                let props = given.and_then(|g| g.props);
                if self.unchanged(id, props.as_ref()) {
                    return;
                }
                if let Some(c) = self.nodes[id].component.as_mut() {
                    c.render = render;
                    c.props = props;
                }
                // The view around it was evaluated again, and what it gives this one may have changed.
                self.rebuild(id);
            }
        }
    }

    /// Reconciles the children: same type + same position (or same `.id()`) = the node is used again. A view
    /// from `.vk` is looked for by where it is written rather than by its position.
    pub fn reconcile_children(&mut self, id: NodeId, elements: Vec<Element>) {
        let all = std::mem::take(&mut self.nodes[id].children);
        // Those already on their way out no longer count: they only keep their place on screen.
        let mut leaving: smallvec::SmallVec<[(usize, NodeId); 4]> = all
            .iter()
            .enumerate()
            .filter(|&(_, &o)| self.nodes[o].leaving)
            .map(|(i, &o)| (i, o))
            .collect();
        let mut old: smallvec::SmallVec<[(usize, NodeId); 8]> = all
            .iter()
            .enumerate()
            .filter(|&(_, &o)| !self.nodes[o].leaving)
            .map(|(i, &o)| (i, o))
            .collect();
        let mut new = Vec::with_capacity(elements.len() + leaving.len());
        // How far the last view found by its site had moved: its neighbours moved as much, so that views
        // inserted before a long list do not make each of its rows search the whole list.
        let mut moved: isize = 0;
        for (i, element) in elements.into_iter().enumerate() {
            let type_id = element_type(&element);
            let found = match &element.key {
                Some(k) => old
                    .iter()
                    .position(|&(_, o)| o != NodeId::default() && self.nodes[o].key.as_ref() == Some(k)),
                None => {
                    let same = |j: usize| {
                        old.get(j)
                            .and_then(|&(_, o)| self.nodes.get(o))
                            .is_some_and(|n| n.key.is_none() && n.site == element.site)
                    };
                    match element.site {
                        None => same(i).then_some(i),
                        Some(_) => {
                            let near = i.saturating_add_signed(moved);
                            let found = if same(near) {
                                Some(near)
                            } else {
                                (0..old.len()).find(|&j| same(j))
                            };
                            if let Some(j) = found {
                                moved = j as isize - i as isize;
                            }
                            found
                        }
                    }
                }
            };
            let reuse = found.filter(|&j| self.nodes.get(old[j].1).is_some_and(|n| n.type_id == type_id));
            match reuse {
                Some(j) => {
                    let node = old[j].1;
                    // Keeps the place (the positions of the next ones): replaced by an invalid value.
                    old[j].1 = NodeId::default();
                    self.update(node, element);
                    new.push(node);
                }
                None => new.push(self.insert(element, Some(id))),
            }
        }
        // The others leave: Anima then decides whether they disappear at once or with a transition.
        for (i, o) in old {
            if o != NodeId::default() {
                self.nodes[o].leaving = true;
                leaving.push((i, o));
            }
        }
        leaving.sort_by_key(|&(i, _)| i);
        for (i, o) in leaving {
            new.insert(i.min(new.len()), o);
        }
        let changed = new != all || new.iter().any(|&c| self.nodes[c].leaving);
        self.nodes[id].children = new;
        if changed {
            self.touch(id);
        }
    }

    /// Gives each node its environment, and forgets the sizes of what has to be laid out again. A subtree
    /// whose layout depends only on itself ([`Node::local`]), in which nothing was touched, is left as it is.
    pub fn resolve_env(&mut self, id: NodeId, parent: &Rc<Environment>) {
        let all = self.layout_all;
        let node = &mut self.nodes[id];
        let same_parent = node.env_parent.as_ref().is_some_and(|p| Rc::ptr_eq(p, parent));
        if same_parent && node.local && !node.touched && !all {
            return;
        }
        if !same_parent || node.env_dirty || all {
            let mut env = crate::env::EnvironmentEdit::new(parent);
            let changed = node.shown().update_env(&mut env);
            node.env = match env.into_edited() {
                Some(env) if changed => Rc::new(env),
                _ => parent.clone(),
            };
            node.env_parent = Some(parent.clone());
            node.child_env = None;
            node.env_dirty = false;
        }
        node.touched = false;
        node.placed = false;
        node.cache.clear();
        // The rows of a `Form` see its label column; what is inside a row of several views does not.
        let env = if node.env.form_label_column && node.children.len() > 1 && !node.shown().form_container() {
            node.child_env
                .get_or_insert_with(|| {
                    let mut e = (*node.env).clone();
                    e.form_label_column = false;
                    Rc::new(e)
                })
                .clone()
        } else {
            node.env.clone()
        };
        let mut local = node.prim.local_layout();
        let mut near = node.prim.paints_near();
        let mut marks = marks::of(node.prim.as_ref());
        // By index: without copying the list of the children.
        let mut i = 0;
        while let Some(&child) = self.nodes[id].children.get(i) {
            self.resolve_env(child, &env);
            let c = &self.nodes[child];
            local &= c.local;
            near &= c.near;
            marks |= c.marks;
            i += 1;
        }
        let node = &mut self.nodes[id];
        node.local = local;
        node.near = near;
        node.marks = marks;
    }
}

/// The reach of a subtree that may be anywhere.
const EVERYWHERE: Rect = Rect::new(-1.0e9, -1.0e9, 2.0e9, 2.0e9);

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x().min(b.x()), a.y().min(b.y()));
    Rect::new(x, y, a.max_x().max(b.max_x()) - x, a.max_y().max(b.max_y()) - y)
}

/// The rectangle around `r` once moved by `t`.
fn bounds(t: &Transform2D, r: Rect) -> Rect {
    let corners = [
        Point::new(r.x(), r.y()),
        Point::new(r.max_x(), r.y()),
        Point::new(r.x(), r.max_y()),
        Point::new(r.max_x(), r.max_y()),
    ]
    .map(|p| t.apply(p));
    let (mut min, mut max) = (corners[0], corners[0]);
    for p in &corners[1..] {
        min = Point::new(min.x.min(p.x), min.y.min(p.y));
        max = Point::new(max.x.max(p.x), max.y.max(p.y));
    }
    Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
}

/// The kinds of views Veka looks for in the whole tree. Each node knows those of its subtree, so that a frame
/// or an event does not visit every node to find a few.
pub(crate) mod marks {
    use std::any::Any;

    use crate::primitive::Primitive;
    use crate::views;

    /// A layer over the window (a menu, a sheet).
    pub const OVERLAY: u16 = 1;
    /// A region of the window (`Primitive::window_region`), or a preview of a window.
    pub const REGION: u16 = 1 << 1;
    /// `.preferred_color_scheme`.
    pub const SCHEME: u16 = 1 << 2;
    /// `.focused`.
    pub const FOCUS: u16 = 1 << 3;
    /// `.on_appear`, `.on_change`.
    pub const LIFE: u16 = 1 << 4;
    /// `.on_preference_change`.
    pub const PREFERENCE: u16 = 1 << 5;
    /// What watches the places of the views ([`crate::Surface`]'s `geometry_changes`).
    pub const GEOMETRY: u16 = 1 << 6;
    /// A zone of the host, a floating window or a web page.
    pub const HOST: u16 = 1 << 7;
    /// A view that takes text.
    pub const TEXT: u16 = 1 << 8;
    /// `.on_animation_end`.
    pub const ANIMATION_END: u16 = 1 << 9;
    /// `.scroll_target_layout()`.
    pub const SCROLL_TARGETS: u16 = 1 << 10;
    /// `.keyboard_shortcut`.
    pub const SHORTCUT: u16 = 1 << 11;
    /// `.source_picker`.
    pub const SOURCE_PICKER: u16 = 1 << 12;
    /// A node not laid out yet.
    pub const ALL: u16 = u16::MAX;

    /// The kinds `prim` is of.
    pub fn of(prim: &dyn Primitive) -> u16 {
        let any = prim as &dyn Any;
        let mut m = 0;
        let mut add = |is: bool, mark: u16| {
            if is {
                m |= mark;
            }
        };
        add(prim.is_overlay(), OVERLAY);
        add(prim.window_region().is_some(), REGION);
        add(prim.preferred_color_scheme().is_some(), SCHEME);
        add(any.is::<views::FocusBinding>(), FOCUS);
        add(
            any.is::<views::OnAppearPrim>() || any.is::<views::OnChangePrim>(),
            LIFE,
        );
        add(any.is::<views::OnPreferenceChange>(), PREFERENCE);
        add(
            any.is::<views::ScrollViewPrim>()
                || any.is::<views::ScrollVisibilityPrim>()
                || any.is::<views::SourcePicker>()
                || any.is::<views::GeometryChangePrim>(),
            GEOMETRY,
        );
        add(
            any.is::<views::HostPassthroughPrim>()
                || any.is::<views::FloatingWindowPrim>()
                || any.is::<views::WebViewPrim>(),
            HOST,
        );
        add(prim.accepts_text(), TEXT);
        add(any.is::<views::AnimationEndPrim>(), ANIMATION_END);
        add(any.is::<views::ScrollTargetLayoutPrim>(), SCROLL_TARGETS);
        add(prim.keyboard_shortcut().is_some(), SHORTCUT);
        add(any.is::<views::SourcePicker>(), SOURCE_PICKER);
        m
    }
}

fn element_type(e: &Element) -> (TypeId, u64) {
    match &e.kind {
        ElementKind::Primitive { prim, .. } => ((prim.as_ref() as &dyn Any).type_id(), 0),
        ElementKind::Component { type_id, tag, .. } => (*type_id, *tag),
    }
}

/// How many sizes a node keeps.
const MEASURES_KEPT: usize = 12;

pub(crate) fn measure(tree: &mut Tree, text: &mut TextSystem, id: NodeId, proposal: Proposal) -> Size {
    if let Some(&(_, s)) = tree.nodes[id].cache.iter().find(|(p, _)| *p == proposal) {
        return s;
    }
    let prim = tree.nodes[id].prim.clone();
    let size = prim.size_that_fits(&mut LayoutCx { tree, text, node: id }, proposal);
    let cache = &mut tree.nodes[id].cache;
    // Kept from one layout to the next: a window being resized proposes a new size each time.
    if cache.len() >= MEASURES_KEPT {
        cache.remove(0);
    }
    cache.push((proposal, size));
    size
}

/// The first (or last) text baseline of `id` laid out at `size`, from its top: the first (or last) `Text`
/// inside it, in the order of the tree. The node is placed at the origin to find it (its real place comes
/// after).
pub(crate) fn text_baseline(
    tree: &mut Tree,
    text: &mut TextSystem,
    id: NodeId,
    size: Size,
    last: bool,
) -> Option<f32> {
    let saved = tree.nodes[id].layout_rect;
    // Already laid out at this size: the baselines are where they were.
    if tree.nodes[id].placed && tree.nodes[id].local && saved.size == size {
        return baseline_in(tree, id, last).map(|b| b - saved.y());
    }
    place(tree, text, id, Rect::new(0.0, 0.0, size.width, size.height));
    let b = baseline_in(tree, id, last);
    tree.nodes[id].layout_rect = saved;
    tree.nodes[id].placed = false;
    b
}

/// The first (or last) text baseline inside `id`, where it is laid out.
fn baseline_in(tree: &Tree, id: NodeId, last: bool) -> Option<f32> {
    let node = &tree.nodes[id];
    let own = || {
        let st = node.state.downcast_ref::<crate::views::TextState>()?;
        st.baselines()
            .map(|(f, l)| node.layout_rect.y() + if last { l } else { f })
    };
    let kids = tree.live_children(id);
    let found = if last {
        kids.iter().rev().find_map(|&c| baseline_in(tree, c, last))
    } else {
        kids.iter().find_map(|&c| baseline_in(tree, c, last))
    };
    if last { found.or_else(own) } else { own().or(found) }
}

pub(crate) fn place(tree: &mut Tree, text: &mut TextSystem, id: NodeId, rect: Rect) {
    let from = tree.nodes[id]
        .parent
        .and_then(|p| tree.nodes.get(p))
        .map_or(Point::ZERO, |p| p.layout_rect.origin);
    // Anima updates the displayed rectangle, right after the layout.
    let node = &mut tree.nodes[id];
    node.from_parent = (rect.x() - from.x, rect.y() - from.y);
    let kept = node.placed && node.local && node.layout_rect.size == rect.size;
    if kept && node.layout_rect.origin == rect.origin {
        return;
    }
    node.layout_rect = rect;
    node.placed = true;
    tree.mark_stale(id);
    if kept {
        move_children(tree, id);
        return;
    }
    let prim = tree.nodes[id].prim.clone();
    prim.place(&mut LayoutCx { tree, text, node: id }, rect);
}

/// Moves what is in `id` with it: only its place changed.
fn move_children(tree: &mut Tree, id: NodeId) {
    let origin = tree.nodes[id].layout_rect.origin;
    let mut i = 0;
    while let Some(&child) = tree.nodes[id].children.get(i) {
        i += 1;
        let node = &mut tree.nodes[child];
        // A view on its way out keeps its place on screen.
        if node.leaving {
            continue;
        }
        let (dx, dy) = node.from_parent;
        node.layout_rect.origin = Point::new(origin.x + dx, origin.y + dy);
        node.stale = true;
        move_children(tree, child);
    }
}

/// How far from its rectangle a view that [`Primitive::paints_near`] may draw (a shadow, a focus ring).
const NEAR: f32 = 64.0;

pub(crate) fn paint(tree: &Tree, list: &mut DrawList, id: NodeId) {
    // Nothing of it shows in the scroll view around.
    if let Some(v) = tree.view.get() {
        let node = &tree.nodes[id];
        let r = node.reach;
        if node.near
            && !node.touched
            && !node.reach_stale
            && (r.max_x() + NEAR < v.x()
                || r.x() - NEAR > v.max_x()
                || r.max_y() + NEAR < v.y()
                || r.y() - NEAR > v.max_y())
        {
            return;
        }
    }
    // A layer (a menu) is drawn apart, over everything (see `Primitive::is_overlay`).
    if tree.nodes[id].prim.is_overlay() {
        return;
    }
    paint_overlay(tree, list, id);
}

/// Draws `f` over all the views, whatever the views around `cx` clip or draw next: a surface on its way
/// between a control and what it opens.
pub(crate) fn paint_above(cx: &mut PaintCx<'_>, f: impl FnOnce(&mut PaintCx<'_>)) {
    let mut own = DrawList {
        waves: cx.list.waves,
        pointer: cx.list.pointer,
        origin: cx.list.origin,
        ..DrawList::default()
    };
    crate::views::material_motion::apart(|| {
        let shift = cx.shift;
        if shift != (0.0, 0.0) {
            own.push(DrawCommand::PushTransform(Transform2D::translation(
                shift.0, shift.1,
            )));
        }
        f(&mut PaintCx {
            tree: cx.tree,
            list: &mut own,
            node: cx.node,
            shift,
        });
        if shift != (0.0, 0.0) {
            own.push(DrawCommand::PopTransform);
        }
    });
    cx.tree.above.borrow_mut().push(own);
}

/// Adds to `list` what [`paint_above`] kept.
pub(crate) fn drain_above(tree: &Tree, list: &mut DrawList) {
    for own in tree.above.take() {
        list.append(&own);
    }
}

impl Tree {
    /// Whether `id` moves what is in it when it draws it (`.offset`).
    pub fn moves_content(&self, id: NodeId) -> bool {
        let node = &self.nodes[id];
        node.shown().content_transform(node.rect).is_some()
    }

    /// The point `p`, in the coordinates of `id`, in those of its content (the same unless it moves it).
    /// Content shrunk to nothing is nowhere.
    pub fn content_point(&self, id: NodeId, p: Point) -> Point {
        let node = &self.nodes[id];
        match node.shown().content_transform(node.rect) {
            Some(t) => match t.inverse() {
                Some(t) => t.apply(p),
                None => Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
            },
            None => p,
        }
    }

    /// From the coordinates of `id` (those of its `rect`) to the window's: what the views around it move. A
    /// layer (a menu, a popover) is drawn over the window, moved by none of them.
    pub fn to_window(&self, id: NodeId) -> Transform2D {
        let mut out = Transform2D::IDENTITY;
        let mut at = id;
        while !self.nodes[at].prim.is_overlay()
            && let Some(up) = self.nodes[at].parent
        {
            let node = &self.nodes[up];
            if let Some(t) = node.shown().content_transform(node.rect) {
                out = out.then(&t);
            }
            at = up;
        }
        out
    }

    /// Where `id` shows in the window: its `rect`, moved by the views around it.
    pub fn window_rect(&self, id: NodeId) -> Rect {
        let (r, t) = (self.nodes[id].rect, self.to_window(id));
        if t == Transform2D::IDENTITY {
            return r;
        }
        let corners = [
            Point::new(r.x(), r.y()),
            Point::new(r.max_x(), r.y()),
            Point::new(r.x(), r.max_y()),
            Point::new(r.max_x(), r.max_y()),
        ]
        .map(|p| t.apply(p));
        let min = corners
            .iter()
            .fold(corners[0], |a, p| Point::new(a.x.min(p.x), a.y.min(p.y)));
        let max = corners
            .iter()
            .fold(corners[0], |a, p| Point::new(a.x.max(p.x), a.y.max(p.y)));
        Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
    }

    /// The point `p` of the window in the coordinates of `id`.
    pub fn local_point(&self, id: NodeId, p: Point) -> Point {
        let t = self.to_window(id);
        if t == Transform2D::IDENTITY {
            return p;
        }
        match t.inverse() {
            Some(t) => t.apply(p),
            None => Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
        }
    }
}

/// Draws `id`, even if it is a layer.
pub(crate) fn paint_overlay(tree: &Tree, list: &mut DrawList, id: NodeId) {
    let node = &tree.nodes[id];
    let anims = tree.anims.get(&id);
    // On its way out of a button, or back into it.
    if let Some((zoom, progress)) = anims.and_then(|a| a.zoom()) {
        let zoom = *zoom;
        let mut cx = PaintCx {
            tree,
            list,
            node: id,
            shift: (0.0, 0.0),
        };
        paint_above(&mut cx, |cx| {
            crate::views::zoom::paint(cx, &zoom, progress);
        });
        return;
    }
    let frame = anims.and_then(|a| a.transition_frame(node.rect));
    let pops = match frame {
        Some(f) => crate::anim::push_frame(list, &f, node.rect),
        None => 0,
    };
    let geometry = anims.and_then(|a| a.geometry_transform(node.rect));
    if let Some(t) = geometry {
        list.push(DrawCommand::PushTransform(t));
    }
    paint_here(tree, list, id);
    if geometry.is_some() {
        list.push(DrawCommand::PopTransform);
    }
    crate::anim::pop(list, pops);
}

/// Draws `id` without its transition.
pub(crate) fn paint_here(tree: &Tree, list: &mut DrawList, id: NodeId) {
    let node = &tree.nodes[id];
    let (rect, home) = (node.rect, node.layout_rect.origin);
    // On its way to its place, a view draws itself there, moved: many keep what they draw from their layout.
    // A leaving view has no place any more.
    let shift = if node.leaving || !node.prim.paints_from_layout() {
        (0.0, 0.0)
    } else {
        (rect.x() - home.x, rect.y() - home.y)
    };
    let moved = shift != (0.0, 0.0);
    if moved {
        list.push(DrawCommand::PushTransform(Transform2D::translation(
            shift.0, shift.1,
        )));
    }
    let at = Rect::new(
        rect.x() - shift.0,
        rect.y() - shift.1,
        rect.width(),
        rect.height(),
    );
    // Inside what moves its content, or draws it in a way of its own, the part that shows is not known.
    let view = tree.view.get();
    let prim = node.shown();
    if moved || !prim.paints_near() || prim.content_transform(rect).is_some() {
        tree.view.set(None);
    }
    prim.paint(
        &mut PaintCx {
            tree,
            list,
            node: id,
            shift,
        },
        at,
    );
    tree.view.set(view);
    if moved {
        list.push(DrawCommand::PopTransform);
    }
}

/// See [`Tree::live_children_top_first`].
pub enum TopFirst<'a> {
    Plain(&'a Tree, std::iter::Rev<std::slice::Iter<'a, NodeId>>),
    Sorted(std::iter::Rev<std::vec::IntoIter<NodeId>>),
}

impl Iterator for TopFirst<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        match self {
            TopFirst::Plain(tree, it) => it.by_ref().copied().find(|&c| !tree.nodes[c].leaving),
            TopFirst::Sorted(it) => it.next(),
        }
    }
}
