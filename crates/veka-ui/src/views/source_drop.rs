//! Dropping on the declarations of a previewed `.vk` file: `on_source_drop` takes the drags of some kinds
//! over the preview, outlines the declaration under the pointer with an insertion line at the edge where the
//! drop goes, and gives that place to its handler. The previewed app never sees the drag.

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::{Point, Rect};
use veka_graphics::{CornerRadii, Shape};

use super::{DragItem, DropEvent, Payload, SourcePos};
use crate::element::{Action, Element};
use crate::primitive::{EventCx, EventResult, PaintCx, Primitive};

/// Where a drop goes, next to the declaration it is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropEdge {
    /// Before it, in its parent stack (above in a `VStack`, to the left in an `HStack`).
    Before,
    /// After it.
    After,
    /// Inside it: an empty container (a stack, a `List`, a `Form`…).
    Inside,
}

impl DropEdge {
    /// `"before"`, `"after"` or `"inside"`.
    pub fn as_str(self) -> &'static str {
        match self {
            DropEdge::Before => "before",
            DropEdge::After => "after",
            DropEdge::Inside => "inside",
        }
    }
}

/// The place of a drop on a preview: the chain of the declarations under the pointer (the deepest first,
/// then each one that contains it, as `source_picker_chain` gives), and the edge of the first one. An empty
/// chain: no declaration there (the drop goes `Inside` the preview).
#[derive(Clone, Debug, PartialEq)]
pub struct SourceDrop {
    pub chain: Vec<SourcePos>,
    pub edge: DropEdge,
}

/// The target of a drag over the preview: its place, the rect of its declaration, and whether its parent
/// stack is horizontal (the insertion line is then vertical).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceDropTarget {
    pub(crate) place: SourceDrop,
    pub(crate) rect: Option<Rect>,
    pub(crate) horizontal: bool,
}

type SourceDropFn = Rc<RefCell<dyn FnMut(Vec<DragItem>, SourceDrop)>>;

/// The primitive of [`Element::on_source_drop`].
#[derive(Clone)]
pub struct SourceDropPrim {
    pub kinds: Vec<Rc<str>>,
    on_drop: SourceDropFn,
}

impl std::fmt::Debug for SourceDropPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SourceDrop({:?})", self.kinds)
    }
}

/// The state of a [`SourceDropPrim`]: the target under the pointer while a drag it takes is over it (set
/// by the surface, which sees the declarations).
#[derive(Default)]
pub(crate) struct SourceDropState {
    pub(crate) target: Option<SourceDropTarget>,
}

impl Primitive for SourceDropPrim {
    fn name(&self) -> &'static str {
        "sourceDrop"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<SourceDropState>::default()
    }

    fn accepts_drop(&self, _cx: &EventCx<'_>, payload: &Payload, _at: Point) -> bool {
        !payload.of_kinds(&self.kinds).is_empty()
    }

    fn drop_event(&self, cx: &mut EventCx<'_>, event: DropEvent, payload: &Payload) -> EventResult {
        let st = cx.state::<SourceDropState>();
        let target = match event {
            DropEvent::Over(_) => None,
            DropEvent::Exited => {
                st.target = None;
                None
            }
            DropEvent::Dropped(_) => st.target.take(),
        };
        let action = target.map(|t| {
            let items = payload.of_kinds(&self.kinds);
            let f = self.on_drop.clone();
            Action::new(move || {
                if let Ok(mut f) = f.try_borrow_mut() {
                    f(items.clone(), t.place.clone());
                }
            })
        });
        EventResult {
            handled: true,
            repaint: true,
            action,
            ..Default::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        cx.paint_children();
        let Some(SourceDropTarget {
            place,
            rect: Some(rect),
            horizontal,
        }) = cx.state::<SourceDropState>().target.clone()
        else {
            return;
        };
        let accent = cx.env().accent.clone();
        // The view the drop goes next to (or into), outlined as `source_picker` outlines the selection.
        cx.list().stroke(
            Shape::RoundedRectangle(CornerRadii::all(3.0)),
            rect.inset(veka_foundation::Insets::all(-1.0)),
            accent.clone(),
            2.0,
        );
        // The insertion line at the edge where it goes.
        const T: f32 = 3.0;
        let line = match (place.edge, horizontal) {
            (DropEdge::Inside, _) => return,
            (DropEdge::Before, false) => Rect::new(rect.x(), rect.y() - T / 2.0 - 2.0, rect.width(), T),
            (DropEdge::After, false) => Rect::new(rect.x(), rect.max_y() - T / 2.0 + 2.0, rect.width(), T),
            (DropEdge::Before, true) => Rect::new(rect.x() - T / 2.0 - 2.0, rect.y(), T, rect.height()),
            (DropEdge::After, true) => Rect::new(rect.max_x() - T / 2.0 + 2.0, rect.y(), T, rect.height()),
        };
        cx.list()
            .fill(Shape::RoundedRectangle(CornerRadii::all(T / 2.0)), line, accent);
    }
}

impl Element {
    /// Drops of `kinds` on a previewed `.vk` file (empty `kinds`: any): while a drag is over the
    /// subtree, the declaration under the pointer (`source_mark`) is outlined, with an insertion line at the
    /// edge where the drop goes, and a drop gives `f` the items and the [`SourceDrop`] place. The views of the
    /// preview never see the drag (their own drop destinations neither).
    pub fn on_source_drop(
        self,
        kinds: &[&str],
        f: impl FnMut(Vec<DragItem>, SourceDrop) + 'static,
    ) -> Element {
        self.wrap(SourceDropPrim {
            kinds: kinds.iter().map(|k| Rc::from(*k)).collect(),
            on_drop: Rc::new(RefCell::new(f)),
        })
    }
}
