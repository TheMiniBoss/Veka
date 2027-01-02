//! Drag and drop, as SwiftUI's `.draggable` and `.dropDestination`, and tooltips (`.help`).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> Element {
//! VStack![
//!     Text("Sprite").draggable(Payload::new("krampus/asset", "sprites/hero.png")),
//!     Rectangle()
//!         .frame(200, 120)
//!         .drop_destination(&["krampus/asset", "file"], |items, at| {
//!             for item in items {
//!                 println!("{} at {at:?}", item.as_text().unwrap_or_default());
//!             }
//!         }),
//! ]
//! .help("Drag the sprite into the viewport")
//! # }
//! ```
//!
//! An item has a **kind** (free text, as `krampus/asset`) and bytes. Two kinds are understood by the
//! system: `"text"` (UTF-8) and `"file"` (a path, UTF-8): those go to and come from other apps (Explorer,
//! Finder, a text editor).

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::{DropOffer, DropOperation, DropOperations, Point, Rect};
use veka_graphics::Shape;

use crate::element::{Action, Element};
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};

/// The kind of a text item (UTF-8), shared with other apps.
pub const TEXT_KIND: &str = "text";
/// The kind of a file item (its path, UTF-8), shared with other apps.
pub const FILE_KIND: &str = "file";

/// One thing being dragged: a kind and bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragItem {
    pub kind: Rc<str>,
    pub data: Rc<[u8]>,
}

impl DragItem {
    pub fn new(kind: &str, data: impl AsRef<[u8]>) -> Self {
        Self {
            kind: Rc::from(kind),
            data: Rc::from(data.as_ref()),
        }
    }

    /// A text, for other apps too.
    pub fn text(text: &str) -> Self {
        Self::new(TEXT_KIND, text)
    }

    /// A file, by its path.
    pub fn file(path: &str) -> Self {
        Self::new(FILE_KIND, path)
    }

    /// The bytes as UTF-8 text (a text, a file's path), if they are.
    pub fn as_text(&self) -> Option<&str> {
        std::str::from_utf8(&self.data).ok()
    }
}

/// What a `.draggable` view gives: one or more items.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Payload {
    pub items: Vec<DragItem>,
}

impl Payload {
    /// One item of `kind`.
    pub fn new(kind: &str, data: impl AsRef<[u8]>) -> Self {
        Self {
            items: vec![DragItem::new(kind, data)],
        }
    }

    /// A text, for other apps too.
    pub fn text(text: &str) -> Self {
        Self {
            items: vec![DragItem::text(text)],
        }
    }

    /// Files, by their paths.
    pub fn files<S: AsRef<str>>(paths: impl IntoIterator<Item = S>) -> Self {
        Self {
            items: paths.into_iter().map(|p| DragItem::file(p.as_ref())).collect(),
        }
    }

    /// One more item.
    pub fn with(mut self, item: DragItem) -> Self {
        self.items.push(item);
        self
    }

    /// The items of one of `kinds` (all of them when `kinds` is empty).
    pub fn of_kinds(&self, kinds: &[Rc<str>]) -> Vec<DragItem> {
        self.items
            .iter()
            .filter(|i| kinds.is_empty() || kinds.contains(&i.kind))
            .cloned()
            .collect()
    }
}

thread_local! {
    static CANCEL_DRAG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Cancels the drag in progress (started in a window of the app), as Escape does: nothing is dropped and the
/// destination under the pointer gets `targeted(false)`. Call it from an action or a drop callback; it takes
/// effect at the end of the current event.
pub fn cancel_drag() {
    CANCEL_DRAG.with(|c| c.set(true));
}

/// Takes the request of [`cancel_drag`].
pub(crate) fn take_drag_cancel() -> bool {
    CANCEL_DRAG.with(|c| c.replace(false))
}

thread_local! {
    static DROP_OPERATION: std::cell::Cell<DropOperation> = const { std::cell::Cell::new(DropOperation::Copy) };
}

/// What the drop does (a copy, a move, a link): read it in the function of `.drop_destination`, in
/// `.drop_hint` (to name the result) and in `.on_drop_move`.
pub fn drop_operation() -> DropOperation {
    DROP_OPERATION.with(|o| o.get())
}

/// Runs `f` with `operation` as [`drop_operation`].
pub(crate) fn with_drop_operation<R>(operation: DropOperation, f: impl FnOnce() -> R) -> R {
    let before = DROP_OPERATION.with(|o| o.replace(operation));
    let r = f();
    DROP_OPERATION.with(|o| o.set(before));
    r
}

/// A drag over a drop destination.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropEvent {
    /// The drag came over the view, or moved on it (location in window coordinates).
    Over(Point),
    /// It left, or was cancelled.
    Exited,
    /// Dropped here.
    Dropped(Point),
}

/// How far the pointer moves before a drag starts, in points.
const DRAG_START: f32 = 4.0;

// --- `.draggable` -----------------------------------------------------------------------------------

/// The primitive of `.draggable(payload)` and `.draggable_preview(payload, preview)`.
#[derive(Clone, Debug)]
pub struct DraggablePrim {
    pub payload: Payload,
    /// The second child is the view that follows the pointer during the drag (laid out at its ideal size,
    /// parked out of sight until then); `false`: the view itself follows it, in transparency.
    pub preview: bool,
}

#[derive(Default)]
pub struct DraggableState {
    down: Option<Point>,
}

impl Primitive for DraggablePrim {
    fn name(&self) -> &'static str {
        "draggable"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<DraggableState>::default()
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, proposal: Proposal) -> veka_foundation::Size {
        match cx.children().first() {
            Some(&c) => cx.measure(c, proposal),
            None => veka_foundation::Size::ZERO,
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let children = cx.children();
        if let Some(&c) = children.first() {
            cx.place(c, rect);
        }
        if self.preview
            && let Some(&p) = children.get(1)
        {
            let size = cx.measure(p, Proposal::IDEAL);
            cx.place(p, Rect::new(HELP_PARKED, HELP_PARKED, size.width, size.height));
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        // The preview shows only during the drag (drawn by the surface, under the pointer).
        if let Some(&c) = cx.children().first() {
            cx.paint_child(c);
        }
    }

    fn gesture_priority(&self) -> Option<crate::views::GesturePriority> {
        Some(crate::views::GesturePriority::Normal)
    }

    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        cx.state::<DraggableState>().down = None;
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let st = cx.state::<DraggableState>();
        match event {
            PointerEvent::Down { position } => {
                st.down = Some(position);
                EventResult {
                    handled: true,
                    ..Default::default()
                }
            }
            PointerEvent::Move { position, .. } => {
                let Some(d) = st.down else {
                    return EventResult::default();
                };
                if (position.x - d.x).hypot(position.y - d.y) < DRAG_START {
                    return EventResult {
                        handled: true,
                        ..Default::default()
                    };
                }
                st.down = None;
                EventResult {
                    handled: true,
                    claim: true,
                    drag: Some(self.payload.clone()),
                    ..Default::default()
                }
            }
            PointerEvent::Up { .. } | PointerEvent::Leave => {
                st.down = None;
                EventResult::default()
            }
        }
    }
}

// --- `.drop_destination` ----------------------------------------------------------------------------

type DropFn = Rc<RefCell<dyn FnMut(Vec<DragItem>, Point)>>;
type TargetedFn = Rc<RefCell<dyn FnMut(bool)>>;

/// The primitive of `.drop_destination(kinds, f)`.
#[derive(Clone)]
pub struct DropDestinationPrim {
    pub kinds: Vec<Rc<str>>,
    on_drop: DropFn,
    on_targeted: Option<TargetedFn>,
}

impl std::fmt::Debug for DropDestinationPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DropDestination({:?})", self.kinds)
    }
}

#[derive(Default)]
pub struct DropState {
    targeted: bool,
}

impl Primitive for DropDestinationPrim {
    fn name(&self) -> &'static str {
        "dropDestination"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<DropState>::default()
    }

    fn accepts_drop(&self, cx: &EventCx<'_>, payload: &Payload, at: Point) -> bool {
        let items = payload.of_kinds(&self.kinds);
        if items.is_empty() {
            return false;
        }
        if let Some(DropHint::Refused(_)) = self.drop_hint(cx, payload, at) {
            return false;
        }
        match &cx.env().drop_accepts {
            Some(f) => {
                let rect = cx.rect();
                (f.0)(&items, Point::new(at.x - rect.x(), at.y - rect.y()))
            }
            None => true,
        }
    }

    fn drop_operation(
        &self,
        cx: &EventCx<'_>,
        payload: &Payload,
        at: Point,
        offer: DropOffer,
    ) -> Option<DropOperation> {
        let items = payload.of_kinds(&self.kinds);
        if items.is_empty() {
            return None;
        }
        let Some(f) = &cx.env().drop_operation else {
            // A destination that says nothing copies: a source must not lose what it gave.
            return Some(DropOperation::Copy).filter(|o| offer.allowed.contains(*o));
        };
        let rect = cx.rect();
        (f.0)(&DropProposal {
            items: &items,
            location: Point::new(at.x - rect.x(), at.y - rect.y()),
            offer,
        })
        .filter(|o| offer.allowed.contains(*o))
    }

    fn drop_hint(&self, cx: &EventCx<'_>, payload: &Payload, at: Point) -> Option<DropHint> {
        let f = cx.env().drop_hint.clone()?;
        let items = payload.of_kinds(&self.kinds);
        if items.is_empty() {
            return None;
        }
        let rect = cx.rect();
        (f.0)(&items, Point::new(at.x - rect.x(), at.y - rect.y()))
    }

    fn drop_event(&self, cx: &mut EventCx<'_>, event: DropEvent, payload: &Payload) -> EventResult {
        let rect = cx.rect();
        let st = cx.state::<DropState>();
        let targeted = matches!(event, DropEvent::Over(_));
        let operation = drop_operation();
        let mut actions = Vec::new();
        if targeted != st.targeted {
            st.targeted = targeted;
            if let Some(f) = self.on_targeted.clone() {
                actions.push(Action::new(move || {
                    if let Ok(mut f) = f.try_borrow_mut() {
                        f(targeted);
                    }
                }));
            }
        }
        if let DropEvent::Over(p) = event
            && let Some(f) = cx.env().drop_move.clone()
        {
            let items = payload.of_kinds(&self.kinds);
            let at = Point::new(p.x - rect.x(), p.y - rect.y());
            actions.push(Action::new(move || {
                if let Ok(mut f) = f.0.try_borrow_mut() {
                    with_drop_operation(operation, || f(items.clone(), at));
                }
            }));
        }
        if let DropEvent::Dropped(p) = event {
            let items = payload.of_kinds(&self.kinds);
            let at = Point::new(p.x - rect.x(), p.y - rect.y());
            let f = self.on_drop.clone();
            actions.push(Action::new(move || {
                if let Ok(mut f) = f.try_borrow_mut() {
                    with_drop_operation(operation, || f(items.clone(), at));
                }
            }));
        }
        EventResult {
            handled: true,
            action: chain(actions),
            ..Default::default()
        }
    }
}

/// Actions after each other.
pub(crate) fn chain(actions: Vec<Action>) -> Option<Action> {
    match actions.len() {
        0 => None,
        1 => actions.into_iter().next(),
        _ => Some(Action::new(move || {
            for a in &actions {
                a.call();
            }
        })),
    }
}

// --- `.drop_accepts` --------------------------------------------------------------------------------

/// `.drop_accepts(f)`: `f(items, location)` says whether a drop destination inside takes a drag there.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct DropAccepts(pub Rc<dyn Fn(&[DragItem], Point) -> bool>);

impl PartialEq for DropAccepts {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for DropAccepts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DropAccepts")
    }
}

/// The primitive of `.drop_accepts(f)`.
#[derive(Clone, Debug)]
pub struct DropAcceptsPrim(pub DropAccepts);

impl Primitive for DropAcceptsPrim {
    fn name(&self) -> &'static str {
        "dropAccepts"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.drop_accepts = Some(self.0.clone());
        true
    }
}

// --- `.drop_hint` ----------------------------------------------------------------------------------

/// What a drop destination says next to the pointer while a drag is over it.
#[derive(Clone, Debug, PartialEq)]
pub enum DropHint {
    /// It takes the drag, and says what the drop will do ("Attach Lamp to Room").
    Label(String),
    /// It refuses the drag there, and says why (in red; no highlight, no drop).
    Refused(String),
}

/// `.drop_hint(f)`: `f(items, location)` gives the label of the drop destinations inside.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct DropHintFn(pub Rc<dyn Fn(&[DragItem], Point) -> Option<DropHint>>);

impl PartialEq for DropHintFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for DropHintFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DropHint")
    }
}

/// The primitive of `.drop_hint(f)`.
#[derive(Clone, Debug)]
pub struct DropHintPrim(pub DropHintFn);

impl Primitive for DropHintPrim {
    fn name(&self) -> &'static str {
        "dropHint"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.drop_hint = Some(self.0.clone());
        true
    }
}

// --- `.drop_operation`, `.drag_operations`, `.on_drag_ended` -----------------------------------------

/// A drag over a drop destination, for `.drop_operation`.
#[derive(Clone, Copy, Debug)]
pub struct DropProposal<'a> {
    /// The items of the kinds the destination takes.
    pub items: &'a [DragItem],
    /// Where the pointer is in the destination.
    pub location: Point,
    /// What the source allows, and what the keys held ask for.
    pub offer: DropOffer,
}

/// `.drop_operation(f)`: `f(proposal)` says what a drop does on the drop destinations inside.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct DropOperationFn(pub Rc<dyn Fn(&DropProposal<'_>) -> Option<DropOperation>>);

impl PartialEq for DropOperationFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for DropOperationFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DropOperation")
    }
}

/// The primitive of `.drop_operation(f)`.
#[derive(Clone, Debug)]
pub struct DropOperationPrim(pub DropOperationFn);

impl Primitive for DropOperationPrim {
    fn name(&self) -> &'static str {
        "dropOperation"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.drop_operation = Some(self.0.clone());
        true
    }
}

/// `.on_drag_ended(f)`: `f(operation)` when a drag that started inside is over.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct DragEndedFn(pub Rc<RefCell<dyn FnMut(Option<DropOperation>)>>);

impl DragEndedFn {
    pub(crate) fn action(&self, operation: Option<DropOperation>) -> Action {
        let f = self.0.clone();
        Action::new(move || {
            if let Ok(mut f) = f.try_borrow_mut() {
                f(operation);
            }
        })
    }
}

impl PartialEq for DragEndedFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for DragEndedFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DragEnded")
    }
}

/// The primitive of `.drag_operations(operations)` and `.on_drag_ended(f)`.
#[derive(Clone, Debug)]
pub enum DragSourcePrim {
    Operations(DropOperations),
    Ended(DragEndedFn),
}

impl Primitive for DragSourcePrim {
    fn name(&self) -> &'static str {
        match self {
            DragSourcePrim::Operations(_) => "dragOperations",
            DragSourcePrim::Ended(_) => "onDragEnded",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            DragSourcePrim::Operations(o) => env.drag_operations = Some(*o),
            DragSourcePrim::Ended(f) => env.drag_ended = Some(f.clone()),
        }
        true
    }
}

// --- `.on_drop_move` --------------------------------------------------------------------------------

/// `.on_drop_move(f)`: `f(items, location)` each time a drag the drop destinations inside take moves over
/// them.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct DropMoveFn(pub Rc<RefCell<dyn FnMut(Vec<DragItem>, Point)>>);

impl PartialEq for DropMoveFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for DropMoveFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DropMove")
    }
}

/// The primitive of `.on_drop_move(f)`.
#[derive(Clone, Debug)]
pub struct DropMovePrim(pub DropMoveFn);

impl Primitive for DropMovePrim {
    fn name(&self) -> &'static str {
        "onDropMove"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.drop_move = Some(self.0.clone());
        true
    }
}

// --- `.help` ----------------------------------------------------------------------------------------

/// What a tooltip shows.
#[derive(Clone, Debug, PartialEq)]
pub enum HelpContent {
    Text(String),
    /// The view's second child (an image, a text with a shortcut…), laid out at its ideal size.
    View,
}

/// The primitive of `.help(text)` and `.help_view(view)`: a tooltip after a short hover.
#[derive(Clone, Debug, PartialEq)]
pub struct HelpPrim {
    pub content: HelpContent,
}

/// Where the view of a tooltip waits, away from the pointer, until it shows.
pub(crate) const HELP_PARKED: f32 = -1.0e6;

impl Primitive for HelpPrim {
    fn name(&self) -> &'static str {
        "help"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, proposal: Proposal) -> veka_foundation::Size {
        match cx.children().first() {
            Some(&c) => cx.measure(c, proposal),
            None => veka_foundation::Size::ZERO,
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let children = cx.children();
        if let Some(&c) = children.first() {
            cx.place(c, rect);
        }
        if let Some(&tip) = children.get(1) {
            let size = cx.measure(tip, Proposal::IDEAL);
            cx.place(tip, Rect::new(HELP_PARKED, HELP_PARKED, size.width, size.height));
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        if let Some(&c) = cx.children().first() {
            cx.paint_child(c);
        }
    }
}

/// How long the pointer must rest on a view before its tooltip shows, in seconds.
pub const HELP_DELAY: f64 = 0.7;

/// Where a tooltip of `size` goes for a pointer at `p` in a window of `window`: under the pointer,
/// moved up or left when it would leave the window.
pub fn help_rect(p: Point, size: veka_foundation::Size, window: Rect) -> Rect {
    let mut x = p.x - 8.0;
    let mut y = p.y + 22.0;
    if y + size.height > window.max_y() - 4.0 {
        y = p.y - 10.0 - size.height;
    }
    x = x.min(window.max_x() - 4.0 - size.width).max(window.x() + 4.0);
    y = y.max(window.y() + 4.0);
    Rect::new(x, y, size.width, size.height)
}

impl Element {
    /// The view can be dragged with `payload` (into a `.drop_destination`, or out to other apps for
    /// text and files). The view follows the pointer in transparency.
    pub fn draggable(self, payload: Payload) -> Element {
        self.wrap(DraggablePrim {
            payload,
            preview: false,
        })
    }

    /// As [`draggable`](Self::draggable), with `preview` under the pointer during the drag instead of the
    /// view itself (at its ideal size, centered on the pointer), like SwiftUI's `.draggable(_:preview:)`.
    pub fn draggable_preview(self, payload: Payload, preview: Element) -> Element {
        Element::new(
            DraggablePrim {
                payload,
                preview: true,
            },
            vec![self, preview],
        )
    }

    /// `f(items, location)` when items of one of `kinds` are dropped on the view (location in the view;
    /// empty `kinds`: any).
    pub fn drop_destination(self, kinds: &[&str], f: impl FnMut(Vec<DragItem>, Point) + 'static) -> Element {
        self.wrap(DropDestinationPrim {
            kinds: kinds.iter().map(|k| Rc::from(*k)).collect(),
            on_drop: Rc::new(RefCell::new(f)),
            on_targeted: None,
        })
    }

    /// As [`drop_destination`](Self::drop_destination), and `targeted(true)` while a drag it accepts is
    /// over the view (to highlight it), `targeted(false)` when it leaves or drops.
    pub fn drop_destination_targeted(
        self,
        kinds: &[&str],
        f: impl FnMut(Vec<DragItem>, Point) + 'static,
        targeted: impl FnMut(bool) + 'static,
    ) -> Element {
        self.wrap(DropDestinationPrim {
            kinds: kinds.iter().map(|k| Rc::from(*k)).collect(),
            on_drop: Rc::new(RefCell::new(f)),
            on_targeted: Some(Rc::new(RefCell::new(targeted))),
        })
    }

    /// The drop destinations of the view look at a drag before taking it: `f(items, location)` gets the
    /// items of their kinds (kind and bytes) and the location in the destination, while the drag is over
    /// it; `false` refuses it there (no highlight, no drop). Put it after `.drop_destination`.
    pub fn drop_accepts(self, f: impl Fn(&[DragItem], Point) -> bool + 'static) -> Element {
        self.wrap(DropAcceptsPrim(DropAccepts(Rc::new(f))))
    }

    /// A label next to the pointer while a drag is over the drop destinations of the view:
    /// `f(items, location)` gives [`DropHint::Label`] ("Attach Lamp to Room") when they take it, or
    /// [`DropHint::Refused`] with the reason, which also refuses the drag there. `None`: no label.
    /// Put it after `.drop_destination`.
    pub fn drop_hint(self, f: impl Fn(&[DragItem], Point) -> Option<DropHint> + 'static) -> Element {
        self.wrap(DropHintPrim(DropHintFn(Rc::new(f))))
    }

    /// What a drop can do with the draggable views of the view, here or in another app: a copy (the default),
    /// a move, a link. After a move, [`on_drag_ended`](Self::on_drag_ended) takes the item away from where it
    /// was. Put it after `.draggable`.
    pub fn drag_operations(self, operations: &[DropOperation]) -> Element {
        self.wrap(DragSourcePrim::Operations(operations.iter().copied().collect()))
    }

    /// `f(operation)` when a drag of a draggable view of the view is over: what the drop did, in the window or
    /// in another app, or `None` when it was cancelled or refused. After a `Move`, take the item away (a file
    /// is already moved: the app that receives it moves it). Put it after `.draggable`.
    pub fn on_drag_ended(self, f: impl FnMut(Option<DropOperation>) + 'static) -> Element {
        self.wrap(DragSourcePrim::Ended(DragEndedFn(Rc::new(RefCell::new(f)))))
    }

    /// What a drop does on the drop destinations of the view: the operation asked with the keys held if it is
    /// one of `operations` and the source allows it, or the first of them that the source allows. Without it,
    /// a drop copies. The function of the destination reads it with
    /// [`drop_operation()`](crate::views::drop_operation). Put it after `.drop_destination`.
    pub fn drop_operations(self, operations: &[DropOperation]) -> Element {
        let ours = operations.to_vec();
        self.drop_operation(move |p| {
            let fits = |o: &DropOperation| ours.contains(o) && p.offer.allowed.contains(*o);
            p.offer
                .requested
                .filter(fits)
                .or_else(|| ours.iter().copied().find(fits))
        })
    }

    /// As [`drop_operations`](Self::drop_operations), chosen for each drag by `f(proposal)` (its items, the
    /// location, what the source allows, what the keys ask for): a file manager moves on the same disk and
    /// copies to another one. `None`, or an operation the source does not allow, refuses the drag there.
    pub fn drop_operation(self, f: impl Fn(&DropProposal<'_>) -> Option<DropOperation> + 'static) -> Element {
        self.wrap(DropOperationPrim(DropOperationFn(Rc::new(f))))
    }

    /// `f(items, location)` each time a drag that the drop destinations of the view take moves over them
    /// (location in the destination), like `dropUpdated` of SwiftUI's `DropDelegate`: the items are there
    /// to draw a preview of the drop (an asset placed in a viewport). The drag left or was cancelled when
    /// `targeted(false)` comes. Put it after `.drop_destination`.
    pub fn on_drop_move(self, f: impl FnMut(Vec<DragItem>, Point) + 'static) -> Element {
        self.wrap(DropMovePrim(DropMoveFn(Rc::new(RefCell::new(f)))))
    }

    /// A tooltip: `text` shows after the pointer rests on the view a moment, like `.help` of SwiftUI.
    pub fn help(self, text: impl Into<String>) -> Element {
        self.wrap(HelpPrim {
            content: HelpContent::Text(crate::localization::localized(text.into())),
        })
    }

    /// A tooltip that shows a view (an image, a text with its shortcut…) at its ideal size, in the same
    /// bubble as [`help`](Self::help).
    pub fn help_view(self, tip: Element) -> Element {
        Element::new(
            HelpPrim {
                content: HelpContent::View,
            },
            vec![self, tip],
        )
    }
}
