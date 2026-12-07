//! Host mode views: `host_passthrough`, a zone where the pointer goes to the host instead of Veka.
//!
//! The view keeps its place in the layout (a game viewport, for example). Pointer events that land on
//! it are not taken by Veka, and the callback receives the rectangle on screen each time it changes,
//! to convert coordinates.

use std::rc::Rc;

use veka_foundation::Rect;

use crate::element::Element;
use crate::primitive::Primitive;

/// The callback of `host_passthrough`: the zone's rectangle in window points.
pub type ZoneHandler = Rc<dyn Fn(Rect)>;

/// The primitive of `.host_passthrough(f)`.
#[derive(Clone)]
pub struct HostPassthroughPrim {
    pub handler: ZoneHandler,
}

impl std::fmt::Debug for HostPassthroughPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostPassthroughPrim")
    }
}

impl Primitive for HostPassthroughPrim {
    fn name(&self) -> &'static str {
        "hostPassthrough"
    }

    fn passes_pointer_to_host(&self) -> bool {
        true
    }
}

impl Element {
    /// Host mode: the pointer goes to the host over this view (a game viewport). `f` is called with
    /// the view's rectangle in window points, the first time and each time it changes.
    pub fn host_passthrough(self, f: impl Fn(Rect) + 'static) -> Element {
        self.wrap(HostPassthroughPrim { handler: Rc::new(f) })
    }
}
