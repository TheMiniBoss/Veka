//! Drag and drop, as SwiftUI's `.draggable` and `.dropDestination`, and tooltips (`.help`).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> Element {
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

use veka_foundation::{Point, Rect};
use veka_graphics::Shape;

use crate::element::{Action, Element};
use crate::primitive::{EventCx, EventResult, PointerEvent, Primitive};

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

/// The primitive of `.draggable(payload)`.
#[derive(Clone, Debug)]
pub struct DraggablePrim {
    pub payload: Payload,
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

    fn accepts_drop(&self, _cx: &EventCx<'_>, payload: &Payload) -> bool {
        !payload.of_kinds(&self.kinds).is_empty()
    }

    fn drop_event(&self, cx: &mut EventCx<'_>, event: DropEvent, payload: &Payload) -> EventResult {
        let rect = cx.rect();
        let st = cx.state::<DropState>();
        let targeted = matches!(event, DropEvent::Over(_));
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
        if let DropEvent::Dropped(p) = event {
            let items = payload.of_kinds(&self.kinds);
            let at = Point::new(p.x - rect.x(), p.y - rect.y());
            let f = self.on_drop.clone();
            actions.push(Action::new(move || {
                if let Ok(mut f) = f.try_borrow_mut() {
                    f(items.clone(), at);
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

// --- `.help` ----------------------------------------------------------------------------------------

/// The primitive of `.help(text)`: a tooltip after a short hover.
#[derive(Clone, Debug, PartialEq)]
pub struct HelpPrim {
    pub text: String,
}

impl Primitive for HelpPrim {
    fn name(&self) -> &'static str {
        "help"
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
        self.wrap(DraggablePrim { payload })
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

    /// A tooltip: `text` shows after the pointer rests on the view a moment, like `.help` of SwiftUI.
    pub fn help(self, text: impl Into<String>) -> Element {
        self.wrap(HelpPrim { text: text.into() })
    }
}
