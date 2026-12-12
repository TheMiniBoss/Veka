//! `.alignment_guide`, as in SwiftUI: moves the point by which a view is aligned in a stack.

use std::rc::Rc;

use crate::element::Element;
use crate::layout::{Alignment, Axis};
use crate::primitive::Primitive;
use crate::tree::{NodeId, Tree};

/// The size of a view and its text baselines, given to an alignment guide (SwiftUI's `ViewDimensions`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewDimensions {
    pub width: f32,
    pub height: f32,
    /// From the top; the height when the view has no text.
    pub first_text_baseline: f32,
    pub last_text_baseline: f32,
}

impl ViewDimensions {
    /// Where the alignment falls without a guide, along `axis` (`Horizontal`: from the leading edge,
    /// `Vertical`: from the top).
    pub fn default_guide(&self, axis: Axis, alignment: Alignment) -> f32 {
        let len = if axis == Axis::Horizontal {
            self.width
        } else {
            self.height
        };
        match alignment {
            Alignment::Leading => 0.0,
            Alignment::Center => len * 0.5,
            Alignment::Trailing => len,
            Alignment::FirstTextBaseline if axis == Axis::Vertical => self.first_text_baseline,
            Alignment::LastTextBaseline if axis == Axis::Vertical => self.last_text_baseline,
            Alignment::FirstTextBaseline => 0.0,
            Alignment::LastTextBaseline => len,
        }
    }
}

/// The function of an alignment guide.
pub type GuideFn = Rc<dyn Fn(ViewDimensions) -> f32>;

/// The primitive of `.horizontal_alignment_guide` and `.vertical_alignment_guide`.
#[derive(Clone)]
pub struct AlignmentGuide {
    /// `Horizontal`: an x guide (used by a `VStack`); `Vertical`: a y guide (used by a `HStack`).
    pub axis: Axis,
    pub alignment: Alignment,
    pub compute: GuideFn,
}

impl std::fmt::Debug for AlignmentGuide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AlignmentGuide")
            .field("axis", &self.axis)
            .field("alignment", &self.alignment)
            .finish()
    }
}

impl PartialEq for AlignmentGuide {
    fn eq(&self, other: &Self) -> bool {
        self.axis == other.axis
            && self.alignment == other.alignment
            && Rc::ptr_eq(&self.compute, &other.compute)
    }
}

impl Primitive for AlignmentGuide {
    fn name(&self) -> &'static str {
        "alignmentGuide"
    }

    fn alignment_guide(&self, axis: Axis, alignment: Alignment) -> Option<GuideFn> {
        (self.axis == axis && self.alignment == alignment).then(|| self.compute.clone())
    }
}

/// The guide a view gives for `alignment` along `axis`: on it, or on the modifiers around its content.
pub(crate) fn guide_of(t: &Tree, mut id: NodeId, axis: Axis, alignment: Alignment) -> Option<GuideFn> {
    loop {
        let node = &t.nodes[id];
        if let Some(g) = node.prim.alignment_guide(axis, alignment) {
            return Some(g);
        }
        let modifier = node.prim.name().starts_with(|c: char| c.is_ascii_lowercase());
        match (modifier, node.children.as_slice()) {
            (true, [only]) => id = *only,
            _ => return None,
        }
    }
}

impl Element {
    /// Moves the x point by which the view is aligned in a `VStack` (or a `ZStack`) for `alignment`:
    /// `f` gives it from the view's dimensions, from its leading edge.
    pub fn horizontal_alignment_guide(
        self,
        alignment: Alignment,
        f: impl Fn(ViewDimensions) -> f32 + 'static,
    ) -> Element {
        self.wrap(AlignmentGuide {
            axis: Axis::Horizontal,
            alignment,
            compute: Rc::new(f),
        })
    }

    /// Moves the y point by which the view is aligned in a `HStack` (or a `ZStack`) for `alignment`
    /// (`Leading`: top, `Trailing`: bottom, or a baseline): `f` gives it from the view's top.
    pub fn vertical_alignment_guide(
        self,
        alignment: Alignment,
        f: impl Fn(ViewDimensions) -> f32 + 'static,
    ) -> Element {
        self.wrap(AlignmentGuide {
            axis: Axis::Vertical,
            alignment,
            compute: Rc::new(f),
        })
    }
}
