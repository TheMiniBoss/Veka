//! L'API d'extension : tout composant de Veka (piles, texte, bouton…) est un [`Primitive`], et un
//! utilisateur peut en écrire de nouveaux exactement de la même façon.

use std::any::Any;
use std::rc::Rc;

use veka_foundation::{Point, Rect, Size, Transform2D};
use veka_graphics::{DrawList, Shape};
use veka_text::TextSystem;

use crate::element::Action;
use crate::env::Environment;
use crate::tree::{NodeId, Tree};

/// Taille proposée par un parent. `None` sur un axe = « prends ta taille idéale ».
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Proposal {
    pub width: Option<f32>,
    pub height: Option<f32>,
}

impl Proposal {
    pub const IDEAL: Proposal = Proposal {
        width: None,
        height: None,
    };

    pub const fn new(width: Option<f32>, height: Option<f32>) -> Self {
        Self { width, height }
    }

    pub fn exact(size: Size) -> Self {
        Self::new(Some(size.width), Some(size.height))
    }
}

/// Un bloc de base de l'interface : il se mesure, place ses enfants, se dessine et réagit au pointeur.
///
/// Toutes les méthodes ont un comportement par défaut « transparent » (prend la taille de ses enfants,
/// les place sur son propre rectangle, les dessine).
pub trait Primitive: Any {
    /// Nom dans le schéma (`"VStack"`, `"Text"`, `"padding"`…).
    fn name(&self) -> &'static str;

    /// Modifie l'environnement transmis aux enfants (police, couleur…). Renvoie `true` si modifié.
    fn update_env(&self, _env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        false
    }

    /// Its size and the places it gives its children depend only on itself, its environment, its children,
    /// what it is proposed and its rectangle: not on the views around it, on the time, nor on a state that an
    /// event or a tick changes without asking for a layout. Veka then keeps its layout until one of these
    /// changes. Nor does it keep, at layout, a point of the window in its state: it may be moved since.
    fn local_layout(&self) -> bool {
        false
    }

    /// `new`, which takes the place of this primitive, has the same layout and gives its children the same
    /// environment (it may have another action, or another color of its own).
    fn same_layout(&self, _new: &dyn Primitive) -> bool {
        false
    }

    /// What it draws stays within a few points of its rectangle (a focus ring, a small shadow), and it draws
    /// its children where they are laid out, moved at most by [`content_transform`](Self::content_transform):
    /// out of the visible part of a scroll view, it is not drawn at all.
    fn paints_near(&self) -> bool {
        self.local_layout()
    }

    /// Taille voulue pour cette proposition.
    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, proposal: Proposal) -> Size {
        let mut size = Size::ZERO;
        for child in cx.children() {
            let s = cx.measure(child, proposal);
            size = Size::new(size.width.max(s.width), size.height.max(s.height));
        }
        size
    }

    /// Place les enfants dans `rect` (coordonnées de la fenêtre).
    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for child in cx.children() {
            cx.place(child, rect);
        }
    }

    /// Dessine (par défaut : seulement les enfants).
    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        cx.paint_children();
    }

    /// Forme qui reçoit le pointeur, ou `None` si ce primitive n'en reçoit pas.
    fn hit_shape(&self) -> Option<Shape> {
        None
    }

    /// `.layout_priority`: in a stack, views of higher priority get their space first (`None`: 0).
    fn layout_priority(&self) -> Option<f32> {
        None
    }

    /// The `.alignment_guide` this primitive gives for `alignment` along `axis`.
    fn alignment_guide(
        &self,
        _axis: crate::layout::Axis,
        _alignment: crate::layout::Alignment,
    ) -> Option<crate::views::GuideFn> {
        None
    }

    /// The value this primitive gives for a `LayoutValueKey` (`.layout_value`), by the key's type.
    fn layout_value(&self, _key: std::any::TypeId) -> Option<std::rc::Rc<dyn Any>> {
        None
    }

    /// What a cell modifier of a `Grid` says (`.grid_cell_columns`…).
    fn grid_cell(&self) -> Option<crate::views::GridCell> {
        None
    }

    /// A labeled control whose first child is its label: in a `Form`, the label goes in the label column.
    fn form_label(&self) -> bool {
        false
    }

    /// A `Form` or a section of one: its children are rows of the form (they keep
    /// [`Environment::form_label_column`], which other containers of several views clear).
    fn form_container(&self) -> bool {
        false
    }

    /// `.z_index`: among its siblings, a view of higher index is drawn above (`None`: 0).
    fn z_index(&self) -> Option<f32> {
        None
    }

    /// The cursor to show when the pointer is at `p` over this primitive (`None`: the arrow, or what
    /// the views below ask for).
    fn cursor_at(&self, _state: &dyn Any, _rect: Rect, _p: Point) -> Option<veka_foundation::Cursor> {
        None
    }

    /// Host mode: this primitive takes the pointer for Veka wherever its rectangle is (a background),
    /// even without reacting to it. The pointer then does not reach the host's own scene.
    fn covers_pointer(&self) -> bool {
        false
    }

    /// Host mode: the pointer goes to the host over this primitive's rectangle (`host_passthrough`).
    fn passes_pointer_to_host(&self) -> bool {
        false
    }

    /// Réagit au pointeur (seulement si [`hit_shape`](Self::hit_shape) n'est pas `None`).
    fn pointer(&self, _cx: &mut EventCx<'_>, _event: PointerEvent) -> EventResult {
        EventResult::default()
    }

    /// A gesture (`.gesture`, `.on_tap`): it follows a press that a view inside did not take, along
    /// with the other gestures around, until one of them claims it ([`EventResult::claim`]).
    fn gesture_priority(&self) -> Option<crate::views::GesturePriority> {
        None
    }

    /// Whether the view takes a press of `button` (only the left one, unless it says so): a gesture can
    /// follow a drag with the right or middle button.
    fn takes_button(&self, button: crate::PointerButton) -> bool {
        button == crate::PointerButton::Primary
    }

    /// Another gesture claimed the press this one was following: forget it.
    fn cancel_pointer(&self, _cx: &mut EventCx<'_>) {}

    /// A drop destination: does it take `payload`?
    fn accepts_drop(
        &self,
        _cx: &EventCx<'_>,
        _payload: &crate::views::Payload,
        _at: veka_foundation::Point,
    ) -> bool {
        false
    }

    /// A drop destination: what a drop of `payload` does there, among what `offer` allows (`None`: it cannot).
    /// Asked before [`accepts_drop`](Self::accepts_drop).
    fn drop_operation(
        &self,
        _cx: &EventCx<'_>,
        _payload: &crate::views::Payload,
        _at: veka_foundation::Point,
        offer: veka_foundation::DropOffer,
    ) -> Option<veka_foundation::DropOperation> {
        offer.allowed.iter().next()
    }

    /// A drop destination: the label it shows next to the pointer while `payload` is over it.
    fn drop_hint(
        &self,
        _cx: &EventCx<'_>,
        _payload: &crate::views::Payload,
        _at: veka_foundation::Point,
    ) -> Option<crate::views::DropHint> {
        None
    }

    /// A drag it accepts is over it, left, or dropped on it.
    fn drop_event(
        &self,
        _cx: &mut EventCx<'_>,
        _event: crate::views::DropEvent,
        _payload: &crate::views::Payload,
    ) -> EventResult {
        EventResult::default()
    }

    /// How it moves what is in it when it draws it (`.offset`, `.scaleEffect`, `.rotationEffect`): the pointer
    /// and screen readers find its content there too. `None`: in its place.
    fn content_transform(&self, _rect: Rect) -> Option<Transform2D> {
        None
    }

    /// Si `false`, les enfants ne reçoivent jamais le pointeur : ce primitive le prend pour eux
    /// (un bouton de fenêtre qui contient une icône, par exemple).
    fn hit_children(&self) -> bool {
        true
    }

    /// Ce que ce primitive représente pour la fenêtre (zone de déplacement, bouton de fenêtre).
    /// While a layer of this view is open (its menu), the view still takes the pointer in its own rect
    /// (a menu bar: the pointer goes from one title to the next).
    fn hit_with_open_layer(&self) -> bool {
        false
    }

    fn window_region(&self) -> Option<veka_foundation::RegionKind> {
        None
    }

    /// La vue peut prendre le focus du clavier (étape 9) : un clic dessus le lui donne, Tab y passe.
    fn focusable(&self) -> bool {
        false
    }

    /// A press gives it the focus (`true`). `false`: it takes the focus itself, with
    /// [`EventResult::take_focus`] (a draggable number field, once the press was not a drag).
    fn focus_on_press(&self) -> bool {
        true
    }

    /// Du texte tapé ou composé (IME), envoyé seulement à la vue qui a le focus.
    fn text_input(&self, _cx: &mut EventCx<'_>, _input: &TextInput) -> EventResult {
        EventResult::default()
    }

    /// La vue reçoit du texte quand elle a le focus (l'hôte active alors l'IME).
    /// The view took (`true`) or lost the keyboard focus.
    fn focus_changed(&self, _cx: &mut EventCx<'_>, _focused: bool) -> EventResult {
        EventResult::default()
    }

    fn accepts_text(&self) -> bool {
        false
    }

    /// The modifier keys held changed while the pointer is over this view (read them with
    /// [`EventCx::modifiers`]): ⌥ turns the zoom button into « maximize ».
    fn modifiers_changed(&self, _cx: &mut EventCx<'_>) -> EventResult {
        EventResult::default()
    }

    /// Une touche appuyée (ou répétée). Appelé sur la vue qui a le focus puis sur ses parents, jusqu'à ce
    /// qu'un primitive renvoie `handled`. Sans focus, sur toutes les vues, des plus profondes aux plus hautes.
    fn key(&self, _cx: &mut EventCx<'_>, _event: &KeyEvent) -> EventResult {
        EventResult::default()
    }

    /// Undo (or Redo) of the window that no view with the focus took: `Some` when this primitive answers it
    /// (a `TextEditor` under `.window_undo`).
    fn window_undo(&self, _cx: &mut EventCx<'_>, _redo: bool) -> Option<EventResult> {
        None
    }

    /// What this view is for screen readers (VoiceOver, Narrator): a button, a switch and its state, a text…
    /// `None`: nothing of its own (its children are read in its place).
    fn accessibility(&self, _state: &dyn Any, _env: &Environment) -> Option<crate::access::AccessInfo> {
        None
    }

    /// A change asked by a screen reader (increment a slider, set the text of a field): the action that
    /// makes it.
    fn accessibility_request(
        &self,
        _state: &dyn Any,
        _request: &crate::access::AccessRequest,
    ) -> Option<Action> {
        None
    }

    /// While it picks declarations (`.source_picker`), what a click on one does.
    fn source_picker(&self) -> Option<crate::views::SourcePickHandler> {
        None
    }

    /// A click on this subtree goes to it even while a `.source_picker` around picks (the resize handle of
    /// a `WindowPreview`, which is not part of the previewed app).
    fn passes_source_picking(&self) -> bool {
        false
    }

    /// Le raccourci clavier de ce primitive (`.keyboard_shortcut`) : il déclenche l'action principale de
    /// son contenu, de n'importe où dans la fenêtre.
    fn keyboard_shortcut(&self) -> Option<(veka_foundation::Key, veka_foundation::Modifiers)> {
        None
    }

    /// L'action principale (celle d'un bouton), lancée par un raccourci clavier.
    fn primary_action(&self) -> Option<Action> {
        None
    }

    /// Le mode clair ou sombre demandé pour toute la fenêtre (`.preferred_color_scheme`).
    fn preferred_color_scheme(&self) -> Option<veka_foundation::ColorScheme> {
        None
    }

    /// La molette ou le pavé tactile (étape 10), proposés de la vue sous le pointeur vers la racine.
    fn scroll(&self, _cx: &mut EventCx<'_>, _event: &ScrollEvent) -> ScrollResult {
        ScrollResult::Passed
    }

    /// Un message d'un descendant (voir [`EventResult::message`]). `handled` l'arrête là.
    fn message(&self, _cx: &mut EventCx<'_>, _message: &dyn Any) -> EventResult {
        EventResult::default()
    }

    /// It draws from rectangles kept at layout (the bar of a picker, the lines of a field). While an animation
    /// moves it, it is then drawn at its place, in a translation, so that all of it moves as one.
    fn paints_from_layout(&self) -> bool {
        false
    }

    /// Ce primitive est une couche au-dessus de la fenêtre (un menu ouvert) : il est dessiné après tout le
    /// reste et prend le pointeur en premier. Un clic à côté lui envoie [`DismissOverlay`] (à ses parents).
    fn is_overlay(&self) -> bool {
        false
    }

    /// In a right-to-left interface, its children are placed mirrored (leading on the right). False for
    /// a view that places them by itself in both directions, or whose children are drawn as they are
    /// (a canvas, a scroll offset).
    fn mirrors_children(&self) -> bool {
        true
    }

    /// Une image, tant que le primitive bouge tout seul (voir [`EventResult::animate`]).
    fn tick(&self, _cx: &mut EventCx<'_>) -> TickResult {
        TickResult::default()
    }

    /// Les enfants ne reçoivent le pointeur que dans le rectangle de ce primitive (une vue qui défile
    /// coupe son contenu).
    fn clips_hits(&self) -> bool {
        false
    }

    /// Ce primitive prend le pointeur en `p` avant ses enfants (la barre d'une vue qui défile).
    fn hits_before_children(&self, _state: &dyn Any, _rect: Rect, _p: Point) -> bool {
        false
    }

    /// Ce primitive crée ses enfants lui-même pendant le layout (`LazyVStack`) : la réconciliation ne
    /// les touche pas.
    fn manages_children(&self) -> bool {
        false
    }

    /// Où serait l'enfant d'identité `key` s'il n'est pas encore construit (une ligne d'une
    /// `LazyVStack` hors de la vue), en coordonnées de la fenêtre. Sert à `scroll_to`.
    fn find_key(&self, _state: &dyn Any, _rect: Rect, _key: &crate::element::Key) -> Option<Rect> {
        None
    }

    /// La partie du nœud que les `ScrollView` du dessus doivent montrer quand il prend le focus ou
    /// demande [`EventResult::reveal`] : le curseur d'un `TextEditor`. `None` : tout le nœud.
    fn reveal_rect(&self, _state: &dyn Any, _rect: Rect) -> Option<Rect> {
        None
    }

    /// État propre au nœud (survol, cache de texte…), créé une fois à l'insertion du nœud.
    fn create_state(&self) -> Box<dyn Any> {
        Box::new(())
    }

    /// Les valeurs animables (Anima) : nombres et couleurs, comme `animatableData` de SwiftUI. Quand
    /// elles changent dans une animation, Veka les interpole et dessine
    /// [`with_animatable`](Self::with_animatable). `None` : tout change d'un coup.
    ///
    /// Seules les valeurs qui ne changent pas la taille ont leur place ici : le layout, lui, s'anime
    /// de lui-même (les rectangles des nœuds).
    fn animatable(&self, _env: &Environment) -> Option<veka_anima::AnimatableData> {
        None
    }

    /// Le même primitive, avec des valeurs intermédiaires (lues dans l'ordre d'écriture).
    fn with_animatable(
        &self,
        _env: &Environment,
        _data: &veka_anima::AnimatableData,
    ) -> Option<std::rc::Rc<dyn Primitive>> {
        None
    }
}

/// For [`Primitive::same_layout`]: `new` is of the same type and equal.
pub(crate) fn same<P: Primitive + PartialEq>(old: &P, new: &dyn Primitive) -> bool {
    (new as &dyn Any).downcast_ref::<P>() == Some(old)
}

/// Contexte de mesure et de placement.
pub struct LayoutCx<'a> {
    pub(crate) tree: &'a mut Tree,
    pub(crate) text: &'a mut TextSystem,
    pub(crate) node: NodeId,
}

impl LayoutCx<'_> {
    /// Les enfants à mesurer et placer (sans ceux qui sont en train de sortir). Sur la pile jusqu'à 4 :
    /// mesurer et placer ne doit rien allouer pour les modifiers (un seul enfant).
    pub fn children(&self) -> smallvec::SmallVec<[NodeId; 4]> {
        self.tree.live_children_iter(self.node).collect()
    }

    pub fn env(&self) -> &Environment {
        &self.tree.nodes[self.node].env
    }

    /// Nom du primitive d'un enfant (sert par exemple à reconnaître les `Spacer`).
    /// Le rectangle de toute la fenêtre (pour placer un menu).
    pub fn window_rect(&self) -> Rect {
        self.tree.root_rect(self.node)
    }

    /// Where a menu or a popover of `size`, opened from `anchor`, has to stay: the window if it fits there, or the
    /// free area of the screen if the host can show it out of the window.
    pub(crate) fn overlay_room(&self, size: Size, anchor: Rect) -> Rect {
        let win = self.window_rect();
        let fits = size.width <= win.width() + 0.5
            && size.height <= win.height() + 0.5
            // The line of a menu that is itself out of the window.
            && !self.tree.leaves(win, anchor);
        self.tree.overlay_area.filter(|_| !fits).unwrap_or(win)
    }

    pub fn child_name(&self, child: NodeId) -> &'static str {
        self.tree.nodes[child].prim.name()
    }

    /// The primitive of a child (a `Form` finds its sections).
    pub(crate) fn child_prim(&self, child: NodeId) -> Rc<dyn Primitive> {
        self.tree.nodes[child].prim.clone()
    }

    /// The children of `node` (a child of this one: a `Form` lays out the rows of its sections).
    pub(crate) fn children_of(&self, node: NodeId) -> smallvec::SmallVec<[NodeId; 4]> {
        self.tree.live_children_iter(node).collect()
    }

    /// The label of the labeled control that `row` is, through its modifiers (one child each).
    pub(crate) fn form_label_of(&self, row: NodeId) -> Option<NodeId> {
        let mut id = row;
        for _ in 0..16 {
            if self.tree.nodes[id].prim.form_label() {
                return self.tree.live_children_iter(id).next();
            }
            let mut kids = self.tree.live_children_iter(id);
            let first = kids.next()?;
            if kids.next().is_some() {
                return None;
            }
            id = first;
        }
        None
    }

    /// Asks for [`Primitive::tick`] from the next frame on, as an event's `animate` does: a change seen at
    /// layout (a popover presented by a state) starts an animation.
    pub fn request_tick(&mut self) {
        let id = self.node;
        if !self.tree.tick_requests.contains(&id) {
            self.tree.tick_requests.push(id);
        }
    }

    pub fn measure(&mut self, child: NodeId, proposal: Proposal) -> Size {
        crate::tree::measure(self.tree, self.text, child, proposal)
    }

    /// Places `child` at `rect`. In a right-to-left interface, the rect is mirrored in this view's
    /// (leading is on the right), unless the view keeps its children as they are
    /// ([`Primitive::mirrors_children`]) or the child is a layer above everything (a menu).
    pub fn place(&mut self, child: NodeId, rect: Rect) {
        let node = &self.tree.nodes[self.node];
        let rect = if node.env.layout_direction == crate::LayoutDirection::RightToLeft
            && node.prim.mirrors_children()
            && !self.tree.nodes[child].prim.is_overlay()
        {
            let p = node.layout_rect;
            let x = p.origin.x + (p.origin.x + p.size.width - (rect.origin.x + rect.size.width));
            Rect {
                origin: Point::new(x, rect.origin.y),
                size: rect.size,
            }
        } else {
            rect
        };
        crate::tree::place(self.tree, self.text, child, rect);
    }

    /// Crée un enfant (à la fin de la liste) avec son environnement : pour les primitives qui gèrent
    /// leurs enfants ([`Primitive::manages_children`]).
    pub(crate) fn insert_child(&mut self, element: crate::element::Element) -> NodeId {
        let id = self.tree.insert(element, Some(self.node));
        let env = self.tree.nodes[self.node].env.clone();
        self.tree.resolve_env(id, &env);
        self.tree.add_marks(id, self.node);
        id
    }

    /// Met un enfant à jour avec un nouvel élément ; s'il n'est plus du même type, il est remplacé
    /// (le nouvel identifiant est renvoyé).
    pub(crate) fn update_child(&mut self, child: NodeId, element: crate::element::Element) -> NodeId {
        if self.tree.same_type(child, &element) {
            self.tree.update_node(child, element);
            let env = self.tree.nodes[self.node].env.clone();
            self.tree.resolve_env(child, &env);
            self.tree.add_marks(child, self.node);
            child
        } else {
            // Out of this node's list too: what reads the children next must not find it.
            self.tree.detach(child);
            self.insert_child(element)
        }
    }

    /// The state of a child (an `OverflowStack` tells its « … » button what it holds).
    pub(crate) fn child_state<S: 'static>(&mut self, child: NodeId) -> Option<&mut S> {
        self.tree.nodes.get_mut(child)?.state.downcast_mut::<S>()
    }

    /// Supprime un enfant tout de suite, sans transition.
    pub(crate) fn remove_child(&mut self, child: NodeId) {
        self.tree.remove(child);
    }

    /// Remplace la liste des enfants (dans l'ordre d'affichage).
    pub(crate) fn set_children(&mut self, children: Vec<NodeId>) {
        self.tree.nodes[self.node].children = children;
    }

    /// La vue qui défile au-dessus de ce nœud : son état, pour lire la zone visible ou corriger le
    /// décalage.
    pub(crate) fn scroll_ancestor(&mut self) -> Option<&mut crate::views::ScrollState> {
        let mut n = self.tree.nodes[self.node].parent;
        while let Some(id) = n {
            n = self.tree.nodes[id].parent;
            if self.tree.nodes[id].state.is::<crate::views::ScrollState>() {
                return self.tree.nodes[id]
                    .state
                    .downcast_mut::<crate::views::ScrollState>();
            }
        }
        None
    }

    /// The part of the window that the scroll views above this node show (their visible areas, crossed), at
    /// their last placement: `None` when no scroll view is above it.
    pub(crate) fn scroll_visible_rect(&self) -> Option<Rect> {
        let mut visible: Option<Rect> = None;
        let mut n = self.tree.nodes[self.node].parent;
        while let Some(id) = n {
            n = self.tree.nodes[id].parent;
            if let Some(st) = self.tree.nodes[id]
                .state
                .downcast_ref::<crate::views::ScrollState>()
            {
                let v = st.viewport();
                visible = Some(match visible {
                    Some(r) => r.intersection(&v).unwrap_or(Rect::new(v.x(), v.y(), 0.0, 0.0)),
                    None => v,
                });
            }
        }
        visible
    }

    /// Demande un autre passage de layout (une mesure a changé ce que le parent avait prévu).
    pub(crate) fn request_relayout(&mut self) {
        self.tree.relayout = true;
    }

    /// L'état du nœud et le système de texte, ensemble.
    pub fn state_and_text<S: 'static, R>(
        &mut self,
        f: impl FnOnce(&mut S, &mut TextSystem, &Environment) -> R,
    ) -> R {
        let node = &mut self.tree.nodes[self.node];
        let state = node
            .state
            .downcast_mut::<S>()
            .expect("state type of the primitive");
        f(state, self.text, &node.env)
    }
}

/// Contexte de dessin.
pub struct PaintCx<'a> {
    pub(crate) tree: &'a Tree,
    pub(crate) list: &'a mut DrawList,
    pub(crate) node: NodeId,
    /// While the view moves to its place, how far it is drawn from there: it paints where it is laid out,
    /// inside a translation, so what it kept from its layout moves with it.
    pub(crate) shift: (f32, f32),
}

impl PaintCx<'_> {
    /// Whether the layer at `rect` is shown out of the window ([`crate::tree::Tree::leaves`]): it fades in where it is,
    /// and does not grow out of its control, which stays in the window.
    pub(crate) fn leaves(&self, rect: Rect) -> bool {
        self.tree.leaves(self.tree.root_rect(self.node), rect)
    }

    pub fn list(&mut self) -> &mut DrawList {
        self.list
    }

    pub fn env(&self) -> &Environment {
        &self.tree.nodes[self.node].env
    }

    /// Pixels per point of the surface.
    pub fn scale(&self) -> f32 {
        self.tree.scale
    }

    /// Ce nœud a le focus du clavier.
    pub fn is_focused(&self) -> bool {
        self.tree.focused == Some(self.node)
    }

    /// This node has the focus and shows it: not after a click, as long as no key is used.
    pub fn shows_focus(&self) -> bool {
        self.is_focused() && !self.tree.focus_by_pointer
    }

    /// Ce nœud ou l'un de ses descendants a le focus (le cadre d'un `TextEditor`).
    pub fn contains_focus(&self) -> bool {
        let mut n = self.tree.focused;
        while let Some(id) = n {
            if id == self.node {
                return true;
            }
            n = self.tree.nodes.get(id).and_then(|node| node.parent);
        }
        false
    }

    pub fn state<S: 'static>(&self) -> &S {
        self.tree.nodes[self.node]
            .state
            .downcast_ref::<S>()
            .expect("state type of the primitive")
    }

    pub fn children(&self) -> smallvec::SmallVec<[NodeId; 4]> {
        self.tree.nodes[self.node].children.iter().copied().collect()
    }

    /// Where the child `child` was placed.
    pub fn rect_of(&self, child: NodeId) -> Rect {
        let r = self.tree.nodes[child].rect;
        Rect::new(r.x() - self.shift.0, r.y() - self.shift.1, r.width(), r.height())
    }

    /// The rectangle of the first view of the subtree built from the declaration at `pos` (`.source_mark`).
    pub fn source_rect(&self, pos: crate::views::SourcePos) -> Option<Rect> {
        self.tree.source_rect(self.node, pos)
    }

    /// Dessine un seul enfant (les autres restent cachés).
    pub fn paint_child(&mut self, child: NodeId) {
        self.unshifted(|cx| crate::tree::paint(cx.tree, cx.list, child));
    }

    /// Runs `f` out of the translation of a moving view: its children have a place of their own.
    fn unshifted(&mut self, f: impl FnOnce(&mut Self)) {
        let (dx, dy) = self.shift;
        if (dx, dy) == (0.0, 0.0) {
            return f(self);
        }
        let back = veka_foundation::Transform2D::translation(-dx, -dy);
        self.list.push(veka_graphics::DrawCommand::PushTransform(back));
        f(self);
        self.list.push(veka_graphics::DrawCommand::PopTransform);
    }

    /// Dessine les enfants. Ceux qui entrent ou sortent (transition en cours) passent au-dessus de
    /// leurs frères : une ligne qui glisse ne disparaît pas sous ses voisines.
    pub fn paint_children(&mut self) {
        if !self.tree.nodes[self.node].children.is_empty() {
            self.unshifted(Self::paint_all);
        }
    }

    fn paint_all(&mut self) {
        let tree = self.tree;
        let own = &tree.nodes[self.node].children;
        let sorted;
        let children: &[NodeId] = if own.iter().any(|&c| tree.z_index_of(c) != 0.0) {
            sorted = tree.in_z_order(own.clone());
            &sorted
        } else {
            own
        };
        let moving = |c: &NodeId| self.tree.anims.get(c).is_some_and(|a| a.in_transition());
        for child in children.iter().filter(|c| !moving(c)) {
            crate::tree::paint(self.tree, self.list, *child);
        }
        for child in children.iter().filter(|c| moving(c)) {
            crate::tree::paint(self.tree, self.list, *child);
        }
    }
}

/// Événement de pointeur reçu par un primitive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerEvent {
    /// Le pointeur bouge ; `inside` : il est dans la forme.
    Move {
        position: Point,
        inside: bool,
    },
    Down {
        position: Point,
    },
    /// Relâché ; `inside` : dans la forme du primitive qui a reçu l'appui.
    Up {
        position: Point,
        inside: bool,
    },
    /// Le pointeur a quitté la forme (ou la fenêtre).
    Leave,
}

/// Du texte reçu par la vue qui a le focus (étape 9).
#[derive(Clone, Debug, PartialEq)]
pub enum TextInput {
    /// Un caractère tapé (après les touches mortes).
    Char(char),
    /// Le texte en cours de composition (IME) et la place du curseur dedans (octets) ; vide : fin.
    Compose {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    /// La composition est validée avec ce texte.
    Commit(String),
}

/// Une touche reçue par un primitive (étape 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: veka_foundation::Key,
    pub modifiers: veka_foundation::Modifiers,
    /// Répétition d'une touche tenue.
    pub repeat: bool,
}

/// Contexte d'un événement.
pub struct EventCx<'a> {
    pub(crate) state: &'a mut dyn Any,
    pub(crate) rect: Rect,
    pub(crate) text: &'a mut TextSystem,
    pub(crate) focused: bool,
    pub(crate) env: &'a Environment,
    /// L'heure de l'interface, en secondes (celle de la dernière image ou du dernier événement).
    pub(crate) now: f64,
    /// Les touches de modification tenues (Maj, ⌘…), pour un clic qui étend une sélection.
    pub(crate) modifiers: veka_foundation::Modifiers,
    /// The mouse button of the press in progress.
    pub(crate) button: crate::PointerButton,
}

impl EventCx<'_> {
    pub fn state<S: 'static>(&mut self) -> &mut S {
        self.state
            .downcast_mut::<S>()
            .expect("state type of the primitive")
    }

    /// L'état du nœud et le système de texte, ensemble (un champ de texte qui se met à jour).
    pub fn state_and_text<S: 'static>(&mut self) -> (&mut S, &mut TextSystem) {
        (
            self.state
                .downcast_mut::<S>()
                .expect("state type of the primitive"),
            self.text,
        )
    }

    /// Ce nœud a le focus du clavier.
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn env(&self) -> &Environment {
        self.env
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// L'heure de l'interface, en secondes.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// The modifier keys held down.
    pub fn modifiers(&self) -> veka_foundation::Modifiers {
        self.modifiers
    }

    /// The mouse button of the press in progress (the left one outside a press).
    pub fn button(&self) -> crate::PointerButton {
        self.button
    }
}

/// Le message envoyé aux parents d'une couche (voir [`Primitive::is_overlay`]) quand on clique à côté.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DismissOverlay;

/// Résultat d'un événement.
#[derive(Default)]
pub struct EventResult {
    /// L'événement a été pris (l'appui capture alors le pointeur).
    pub handled: bool,
    /// Le primitive doit être redessiné (survol, appui…).
    pub repaint: bool,
    /// Action à lancer une fois l'événement traité.
    pub action: Option<Action>,
    /// Le primitive bouge tout seul (défilement, élan) : Veka appelle [`Primitive::tick`] à chaque
    /// image jusqu'à ce qu'il s'arrête.
    pub animate: bool,
    /// Les `ScrollView` du dessus montrent ce nœud (sa [`Primitive::reveal_rect`]) à la prochaine image.
    pub reveal: bool,
    /// Un message pour les parents (un élément de menu choisi…) : Veka le passe à
    /// [`Primitive::message`] du parent, puis du suivant, jusqu'à ce qu'un parent le prenne.
    pub message: Option<Rc<dyn Any>>,
    /// La disposition change (un menu s'ouvre) : Veka refait le layout.
    pub relayout: bool,
    /// A gesture recognized the press: the other gestures following it are cancelled (see
    /// [`Primitive::gesture_priority`]).
    pub claim: bool,
    /// Starts dragging these items (`.draggable`): Veka moves them with the pointer to a drop
    /// destination, or out of the window.
    pub drag: Option<crate::views::Payload>,
    /// The view takes the focus (a draggable number field clicked without dragging).
    pub take_focus: bool,
}

/// Un défilement reçu par un primitive (étape 10). `delta` en points, `y` positif vers le bas du contenu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollEvent {
    pub delta: veka_foundation::Vector,
    pub phase: veka_foundation::ScrollPhase,
}

/// Ce qu'un primitive fait d'un défilement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollResult {
    /// Pris : le geste reste à ce primitive jusqu'à sa fin.
    Consumed,
    /// Laissé au parent.
    Passed,
}

/// Une image d'un primitive qui bouge tout seul.
#[derive(Default)]
pub struct TickResult {
    /// La position a changé : Veka replace les enfants et redessine.
    pub moved: bool,
    /// Le dessin a changé (une barre qui s'efface…).
    pub repaint: bool,
    /// Il bouge encore : une autre image est demandée.
    pub active: bool,
    /// Action à lancer après l'image.
    pub action: Option<Action>,
}
