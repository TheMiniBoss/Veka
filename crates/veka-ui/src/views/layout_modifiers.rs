//! Small layout modifiers, as in SwiftUI: `.overlay` and `.background_view` (a view in front of or behind
//! another, at its size), `.mask`, `.fixed_size`, `.layout_priority`, `.position`, `.z_index` and
//! `.frame_alignment`.

use veka_foundation::{Point, Rect, Size};
use veka_graphics::{BlendMode, DrawCommand};

use crate::element::Element;
use crate::layout::{Alignment, FlexFrame, Frame};
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};

/// An alignment on both axes, as SwiftUI's `Alignment` (`.topLeading`, `.bottom`…).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Alignment2D {
    pub horizontal: Alignment,
    pub vertical: Alignment,
}

impl Alignment2D {
    pub const TOP_LEADING: Self = Self::new(Alignment::Leading, Alignment::Leading);
    pub const TOP: Self = Self::new(Alignment::Center, Alignment::Leading);
    pub const TOP_TRAILING: Self = Self::new(Alignment::Trailing, Alignment::Leading);
    pub const LEADING: Self = Self::new(Alignment::Leading, Alignment::Center);
    pub const CENTER: Self = Self::new(Alignment::Center, Alignment::Center);
    pub const TRAILING: Self = Self::new(Alignment::Trailing, Alignment::Center);
    pub const BOTTOM_LEADING: Self = Self::new(Alignment::Leading, Alignment::Trailing);
    pub const BOTTOM: Self = Self::new(Alignment::Center, Alignment::Trailing);
    pub const BOTTOM_TRAILING: Self = Self::new(Alignment::Trailing, Alignment::Trailing);

    /// The nine alignments, in reading order (top leading first), and their `.vk` names.
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::TOP_LEADING, "topLeading"),
        (Self::TOP, "top"),
        (Self::TOP_TRAILING, "topTrailing"),
        (Self::LEADING, "leading"),
        (Self::CENTER, "center"),
        (Self::TRAILING, "trailing"),
        (Self::BOTTOM_LEADING, "bottomLeading"),
        (Self::BOTTOM, "bottom"),
        (Self::BOTTOM_TRAILING, "bottomTrailing"),
    ];

    /// `vertical` goes from the top (`Leading`) to the bottom (`Trailing`).
    pub const fn new(horizontal: Alignment, vertical: Alignment) -> Self {
        Self { horizontal, vertical }
    }

    /// The alignment named `name` (`"topLeading"`…), if there is one.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(a, _)| *a)
    }

    /// Where a view of `size` goes in `rect`.
    pub fn place(self, rect: Rect, size: Size) -> Rect {
        let x = self.horizontal.offset(rect.x(), rect.width(), size.width);
        let y = self.vertical.offset(rect.y(), rect.height(), size.height);
        Rect::from_origin_size(Point::new(x, y), size)
    }
}

impl From<Alignment> for Alignment2D {
    /// The same alignment on both axes (how frames aligned before).
    fn from(a: Alignment) -> Self {
        Self::new(a, a)
    }
}

/// The primitive of `.overlay`, `.background_view` and `.mask`: the view (first child for an overlay or a
/// mask, second for a background) sets the size, and the decoration is proposed that size and aligned in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoration {
    pub alignment: Alignment2D,
    pub kind: DecorationKind,
}

/// What a [`Decoration`] does with its second view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorationKind {
    /// In front of the view (`.overlay`).
    Overlay,
    /// Behind the view (`.background_view`): the decoration is the first child.
    Background,
    /// The view shows only where the decoration is opaque (`.mask`).
    Mask,
}

impl Decoration {
    /// (view, decoration) among the two children.
    fn parts(&self, cx: &LayoutCx<'_>) -> Option<(crate::tree::NodeId, Option<crate::tree::NodeId>)> {
        let c = cx.children();
        let (&a, b) = c.split_first()?;
        let b = b.first().copied();
        Some(match (self.kind, b) {
            (DecorationKind::Background, Some(b)) => (b, Some(a)),
            (_, b) => (a, b),
        })
    }
}

impl Primitive for Decoration {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        match self.kind {
            DecorationKind::Overlay => "overlay",
            DecorationKind::Background => "background",
            DecorationKind::Mask => "mask",
        }
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        match self.parts(cx) {
            Some((view, _)) => cx.measure(view, p),
            None => Size::ZERO,
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let Some((view, decoration)) = self.parts(cx) else {
            return;
        };
        cx.place(view, rect);
        if let Some(d) = decoration {
            let s = cx.measure(d, Proposal::exact(rect.size));
            cx.place(d, self.alignment.place(rect, s));
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        if self.kind != DecorationKind::Mask {
            cx.paint_children();
            return;
        }
        // The view in a group of its own, then the mask keeps only what lies under it.
        let children = cx.children();
        let (Some(&view), mask) = (children.first(), children.get(1).copied()) else {
            return;
        };
        cx.list().push(DrawCommand::PushGroup {
            blend: BlendMode::Normal,
            opacity: 1.0,
        });
        cx.paint_child(view);
        cx.list().push(DrawCommand::PushGroup {
            blend: BlendMode::DestinationIn,
            opacity: 1.0,
        });
        if let Some(m) = mask {
            cx.paint_child(m);
        }
        cx.list().push(DrawCommand::PopGroup);
        cx.list().push(DrawCommand::PopGroup);
    }

    fn hit_children(&self) -> bool {
        // A mask is only drawn: it never takes the pointer.
        true
    }
}

/// The primitive of `.fixed_size`: the view takes its ideal size on the chosen axes, whatever is proposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedSize {
    pub horizontal: bool,
    pub vertical: bool,
}

impl FixedSize {
    fn inner(&self, p: Proposal) -> Proposal {
        Proposal::new(
            if self.horizontal { None } else { p.width },
            if self.vertical { None } else { p.height },
        )
    }
}

impl Primitive for FixedSize {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "fixedSize"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, self.inner(p));
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        s
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            let s = cx.measure(c, self.inner(Proposal::exact(rect.size)));
            cx.place(c, Alignment2D::CENTER.place(rect, s));
        }
    }
}

/// The primitive of `.layout_priority`: stacks give the space to the views of higher priority first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutPriority(pub f32);

impl Primitive for LayoutPriority {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "layoutPriority"
    }

    fn layout_priority(&self) -> Option<f32> {
        Some(self.0)
    }
}

/// The primitive of `.position`: the view's center at (`x`, `y`) of the space proposed, which it all takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

impl Primitive for Position {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "position"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let mut s = Size::ZERO;
        for c in cx.children() {
            let m = cx.measure(c, p);
            s = Size::new(s.width.max(m.width), s.height.max(m.height));
        }
        let take = |v: Option<f32>, own: f32| v.filter(|v| v.is_finite()).unwrap_or(own);
        Size::new(take(p.width, s.width), take(p.height, s.height))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        for c in cx.children() {
            let s = cx.measure(c, Proposal::exact(rect.size));
            let center = Point::new(rect.x() + self.x, rect.y() + self.y);
            cx.place(
                c,
                Rect::new(
                    center.x - s.width * 0.5,
                    center.y - s.height * 0.5,
                    s.width,
                    s.height,
                ),
            );
        }
    }
}

/// The primitive of `.z_index`: among its siblings, a view of higher index is drawn above and takes the
/// pointer first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZIndex(pub f32);

impl Primitive for ZIndex {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn name(&self) -> &'static str {
        "zIndex"
    }

    fn z_index(&self) -> Option<f32> {
        Some(self.0)
    }
}

impl Element {
    /// A view in front of this one, at its size and aligned in it (`.overlay(alignment:content:)`).
    pub fn overlay(self, view: impl Into<Element>) -> Element {
        self.overlay_aligned(Alignment2D::CENTER, view)
    }

    /// [`overlay`](Self::overlay) with an alignment (`Alignment2D::TOP_TRAILING` for a badge).
    pub fn overlay_aligned(self, alignment: Alignment2D, view: impl Into<Element>) -> Element {
        self.decorate(view.into(), alignment, DecorationKind::Overlay)
    }

    /// A view behind this one, at its size (`.background(alignment:content:)`; `.background(paint)` fills
    /// a color).
    pub fn background_view(self, view: impl Into<Element>) -> Element {
        self.background_view_aligned(Alignment2D::CENTER, view)
    }

    /// [`background_view`](Self::background_view) with an alignment.
    pub fn background_view_aligned(self, alignment: Alignment2D, view: impl Into<Element>) -> Element {
        self.decorate(view.into(), alignment, DecorationKind::Background)
    }

    /// Shows this view only where `mask` is opaque (its alpha), `mask` being proposed this view's size.
    pub fn mask(self, mask: impl Into<Element>) -> Element {
        self.mask_aligned(Alignment2D::CENTER, mask)
    }

    /// [`mask`](Self::mask) with an alignment.
    pub fn mask_aligned(self, alignment: Alignment2D, mask: impl Into<Element>) -> Element {
        self.decorate(mask.into(), alignment, DecorationKind::Mask)
    }

    fn decorate(mut self, view: Element, alignment: Alignment2D, kind: DecorationKind) -> Element {
        let key = self.key.take();
        let children = if kind == DecorationKind::Background {
            vec![view, self]
        } else {
            vec![self, view]
        };
        let mut e = Element::new(Decoration { alignment, kind }, children);
        e.key = key;
        e
    }

    /// The view takes its ideal size on both axes, whatever its container proposes (a text that does
    /// not wrap).
    pub fn fixed_size(self) -> Element {
        self.fixed_size_axes(true, true)
    }

    /// [`fixed_size`](Self::fixed_size) on the chosen axes only.
    pub fn fixed_size_axes(self, horizontal: bool, vertical: bool) -> Element {
        self.wrap(FixedSize { horizontal, vertical })
    }

    /// In a stack, the views of higher priority get their space first; the others share what is left
    /// (0 by default).
    pub fn layout_priority(self, priority: f32) -> Element {
        self.wrap(LayoutPriority(priority))
    }

    /// Puts the view's center at (`x`, `y`) of the space its container proposes, which it all takes.
    pub fn position(self, x: f32, y: f32) -> Element {
        self.wrap(Position { x, y })
    }

    /// Among its siblings (in a `ZStack` above all), a view of higher index is drawn above the others and
    /// takes the pointer first (0 by default).
    pub fn z_index(self, index: f32) -> Element {
        self.wrap(ZIndex(index))
    }

    /// How the content is aligned in the last `.frame` (`.frame(100, 100).frame_alignment(
    /// Alignment2D::TOP_LEADING)`). Without a frame, nothing changes.
    pub fn frame_alignment(self, alignment: impl Into<Alignment2D>) -> Element {
        let alignment = alignment.into();
        match self.map_primitive(|f: Frame| Frame { alignment, ..f }) {
            Ok(e) => e,
            Err(e) => e
                .map_primitive(|f: FlexFrame| FlexFrame { alignment, ..f })
                .unwrap_or_else(|e| e),
        }
    }
}
