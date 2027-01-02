//! `.cursor(…)` and `.cursor_at(…)`: the mouse cursor over a view, or over parts of it (the handles of a
//! gizmo drawn in a `Canvas`).

use std::any::Any;
use std::rc::Rc;

use veka_foundation::{Cursor, Point, Rect};

use crate::element::Element;
use crate::primitive::Primitive;

/// The primitive of `.cursor_at`: asks `pick` for the cursor at the pointer, in the view's own
/// coordinates (0, 0 at its top left).
#[derive(Clone)]
pub struct CursorAtPrim {
    pub pick: Rc<dyn Fn(Point) -> Option<Cursor>>,
}

impl Primitive for CursorAtPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        (new as &dyn std::any::Any).is::<Self>()
    }

    fn name(&self) -> &'static str {
        "cursorAt"
    }

    fn cursor_at(&self, _state: &dyn Any, rect: Rect, p: Point) -> Option<Cursor> {
        if !rect.contains(p) {
            return None;
        }
        (self.pick)(Point::new(p.x - rect.x(), p.y - rect.y()))
    }
}

impl Element {
    /// The cursor shown while the pointer is over this view (unless a view inside asks for another one).
    pub fn cursor(self, cursor: Cursor) -> Element {
        self.cursor_at(move |_| Some(cursor))
    }

    /// The cursor at each point of this view: `pick` gets the pointer in the view's own coordinates (0, 0
    /// at its top left, as in a `Canvas`) and returns a cursor, or `None` for the one the views around ask
    /// for (the arrow by default). For a gizmo: a hand over the rotation ring, left-right arrows over the X
    /// handle, and so on. It is asked again each time the pointer moves.
    pub fn cursor_at(self, pick: impl Fn(Point) -> Option<Cursor> + 'static) -> Element {
        self.wrap(CursorAtPrim { pick: Rc::new(pick) })
    }
}
