//! Picking the declarations of a previewed `.vk` file: each view built from the file carries the place of
//! its declaration (`source_mark`, kept on its node), and `source_picker` turns a click in the preview into that place, and
//! outlines the selected declaration.

use std::rc::Rc;

use veka_foundation::Rect;
use veka_graphics::Shape;

use crate::element::Element;
use crate::primitive::{PaintCx, Primitive};

/// Where a declaration starts in its source: line and column, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SourcePos {
    pub line: u32,
    pub col: u32,
}

/// A `SourcePos` in 8 bytes (an `Option` of it too), kept on every element and node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PackedSource(std::num::NonZeroU64);

impl PackedSource {
    pub(crate) fn new(pos: SourcePos) -> Option<Self> {
        std::num::NonZeroU64::new(u64::from(pos.line) << 32 | u64::from(pos.col)).map(Self)
    }

    pub(crate) fn pos(self) -> SourcePos {
        let v = self.0.get();
        SourcePos {
            line: (v >> 32) as u32,
            col: v as u32,
        }
    }
}

/// What a click on a declaration does: it gets the chain of the declarations under the pointer, the
/// picked one first, then the ones that contain it (its parent, then the parent's parent…).
#[derive(Clone)]
pub struct SourcePickHandler(pub Rc<SourcePickFn>);

/// The function of a [`SourcePickHandler`].
pub type SourcePickFn = dyn Fn(&[SourcePos]);

impl std::fmt::Debug for SourcePickHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SourcePickHandler")
    }
}

/// `source_picker`: the place of the subtree where clicks pick declarations.
#[derive(Clone, Debug)]
pub struct SourcePicker {
    pub picking: bool,
    pub selected: Option<SourcePos>,
    /// Declarations that something is wrong with (the findings of a design check): outlined in the
    /// warning color, with a dot at their top trailing corner.
    pub flagged: Vec<SourcePos>,
    pub on_pick: SourcePickHandler,
    /// Gets the rectangle of the selected declaration in the window, `None` when nothing is selected: for
    /// controls laid beside it.
    pub on_frame: Option<SourceFrameHandler>,
}

/// What follows the rectangle of the selected declaration ([`SourcePicker::on_frame`]).
#[derive(Clone)]
pub struct SourceFrameHandler(pub Rc<dyn Fn(Option<Rect>)>);

impl std::fmt::Debug for SourceFrameHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SourceFrameHandler")
    }
}

impl Primitive for SourcePicker {
    fn name(&self) -> &'static str {
        "sourcePicker"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        cx.paint_children();
        let warning = cx
            .env()
            .color(&veka_colora::Paint::from(veka_colora::Token::Warning));
        for &pos in &self.flagged {
            let Some(rect) = cx.source_rect(pos) else {
                continue;
            };
            cx.list().stroke(
                Shape::RoundedRectangle(veka_graphics::CornerRadii::all(3.0)),
                rect.inset(veka_foundation::Insets::all(-1.0)),
                warning,
                1.0,
            );
            let r = 4.0;
            cx.list().fill(
                Shape::Circle,
                Rect::new(rect.max_x() - r, rect.y() - r, 2.0 * r, 2.0 * r),
                warning,
            );
        }
        let Some(rect) = self.selected.and_then(|s| cx.source_rect(s)) else {
            return;
        };
        let accent = cx.env().color(&cx.env().accent);
        cx.list().stroke(
            Shape::RoundedRectangle(veka_graphics::CornerRadii::all(3.0)),
            rect.inset(veka_foundation::Insets::all(-1.0)),
            accent,
            2.0,
        );
    }

    fn source_picker(&self) -> Option<SourcePickHandler> {
        self.picking.then(|| self.on_pick.clone())
    }
}

impl Element {
    /// This view is built from the declaration at `pos` of a source (a previewed `.vk` file).
    pub fn source_mark(mut self, pos: SourcePos) -> Element {
        self.source = PackedSource::new(pos);
        self
    }

    /// While `picking`, a click in the subtree does not reach its views: it picks the innermost declaration
    /// under the pointer (`source_mark`) and gives its place to `on_pick`. A click with ⌥ (Alt on Windows)
    /// held goes to the views, to try them. The declaration at `selected` is
    /// outlined, picking or not.
    pub fn source_picker(
        self,
        picking: bool,
        selected: Option<SourcePos>,
        on_pick: impl Fn(SourcePos) + 'static,
    ) -> Element {
        self.source_picker_chain(picking, selected, move |chain| {
            if let Some(&pos) = chain.first() {
                on_pick(pos);
            }
        })
    }

    /// As [`source_picker`](Self::source_picker), and `on_pick` gets the chain of declarations under the
    /// pointer: the picked one first, then each one that contains it, up to the picker (an editor selects
    /// the parent with it). A view with no area (a `Spacer` that got no room, an empty stack) is picked
    /// within 4 points of where it is.
    pub fn source_picker_chain(
        self,
        picking: bool,
        selected: Option<SourcePos>,
        on_pick: impl Fn(&[SourcePos]) + 'static,
    ) -> Element {
        self.wrap(SourcePicker {
            picking,
            selected,
            flagged: Vec::new(),
            on_pick: SourcePickHandler(Rc::new(on_pick)),
            on_frame: None,
        })
    }

    /// As [`source_picker_chain`](Self::source_picker_chain), with the declarations at `flagged` outlined
    /// in the warning color and marked with a dot (the findings of a design check), picking or not.
    pub fn source_picker_flagged(
        self,
        picking: bool,
        selected: Option<SourcePos>,
        flagged: Vec<SourcePos>,
        on_pick: impl Fn(&[SourcePos]) + 'static,
    ) -> Element {
        self.wrap(SourcePicker {
            picking,
            selected,
            flagged,
            on_pick: SourcePickHandler(Rc::new(on_pick)),
            on_frame: None,
        })
    }

    /// As [`source_picker_flagged`](Self::source_picker_flagged), and `on_frame` gets the rectangle of the
    /// selected declaration in the window when it changes (`None`: nothing is selected).
    pub fn source_picker_framed(
        self,
        picking: bool,
        selected: Option<SourcePos>,
        flagged: Vec<SourcePos>,
        on_pick: impl Fn(&[SourcePos]) + 'static,
        on_frame: impl Fn(Option<Rect>) + 'static,
    ) -> Element {
        self.wrap(SourcePicker {
            picking,
            selected,
            flagged,
            on_pick: SourcePickHandler(Rc::new(on_pick)),
            on_frame: Some(SourceFrameHandler(Rc::new(on_frame))),
        })
    }
}
