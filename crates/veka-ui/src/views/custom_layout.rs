//! The `Layout` trait, as in SwiftUI: a container that measures and places its subviews itself, with a
//! cache, `.layout_value` keys, and `AnyLayout` to switch from one layout to another (a `HStack` to a
//! `VStack`) while the subviews keep their state and animate to their new place.

use std::any::{Any, TypeId};
use std::rc::Rc;

use veka_foundation::{Point, Rect, Size};

use crate::element::Element;
use crate::layout::{Alignment, Axis, DEFAULT_SPACING, Stack};
use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::tree::NodeId;

use super::alignment_guide::ViewDimensions;
use super::layout_modifiers::Alignment2D;

/// A value that a view gives to the layout around it (`.layout_value::<K>(v)`), read with
/// [`LayoutSubviews::value`].
pub trait LayoutValueKey: 'static {
    type Value: Clone + 'static;
    /// The value of a view that gives none.
    fn default_value() -> Self::Value;
}

/// The primitive of `.layout_value`.
#[derive(Clone)]
pub struct LayoutValue {
    pub key: TypeId,
    pub value: Rc<dyn Any>,
}

impl std::fmt::Debug for LayoutValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LayoutValue")
    }
}

impl PartialEq for LayoutValue {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && Rc::ptr_eq(&self.value, &other.value)
    }
}

impl Primitive for LayoutValue {
    fn name(&self) -> &'static str {
        "layoutValue"
    }

    fn layout_value(&self, key: TypeId) -> Option<Rc<dyn Any>> {
        (self.key == key).then(|| self.value.clone())
    }
}

/// The subviews of a layout: measure them, read what they say, place them. They are taken by index.
pub struct LayoutSubviews<'a, 'b> {
    cx: &'a mut LayoutCx<'b>,
    ids: Vec<NodeId>,
}

impl LayoutSubviews<'_, '_> {
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The size subview `i` wants for `proposal`.
    pub fn size_that_fits(&mut self, i: usize, proposal: Proposal) -> Size {
        self.cx.measure(self.ids[i], proposal)
    }

    /// Its size for `proposal` and its text baselines.
    pub fn dimensions(&mut self, i: usize, proposal: Proposal) -> ViewDimensions {
        let s = self.size_that_fits(i, proposal);
        let id = self.ids[i];
        let first = crate::tree::text_baseline(self.cx.tree, self.cx.text, id, s, false);
        let last = crate::tree::text_baseline(self.cx.tree, self.cx.text, id, s, true);
        ViewDimensions {
            width: s.width,
            height: s.height,
            first_text_baseline: first.unwrap_or(s.height),
            last_text_baseline: last.unwrap_or(s.height),
        }
    }

    /// Places subview `i`, at the size it wants for `proposal`, so that its `anchor` falls on `at`.
    pub fn place(&mut self, i: usize, at: Point, anchor: Alignment2D, proposal: Proposal) {
        let s = self.size_that_fits(i, proposal);
        let x = at.x - anchor.horizontal.offset(0.0, s.width, 0.0);
        let y = at.y - anchor.vertical.offset(0.0, s.height, 0.0);
        self.cx.place(self.ids[i], Rect::new(x, y, s.width, s.height));
    }

    /// Its `.layout_priority` (0 by default).
    pub fn priority(&self, i: usize) -> f32 {
        self.cx.tree.layout_priority_of(self.ids[i])
    }

    /// Every value it gives for the key of type id `key`, the outermost first (for bindings that name
    /// their keys at run time, as the C API).
    pub fn values_of(&self, i: usize, key: TypeId) -> Vec<Rc<dyn Any>> {
        let mut out = Vec::new();
        let mut id = self.ids[i];
        loop {
            let node = &self.cx.tree.nodes[id];
            if let Some(v) = node.prim.layout_value(key) {
                out.push(v);
            }
            let modifier = node.prim.name().starts_with(|c: char| c.is_ascii_lowercase());
            match (modifier, node.children.as_slice()) {
                (true, [only]) => id = *only,
                _ => return out,
            }
        }
    }

    /// The value it gives for `K` (`.layout_value::<K>(…)`), or `K`'s default.
    pub fn value<K: LayoutValueKey>(&self, i: usize) -> K::Value {
        let mut id = self.ids[i];
        loop {
            let node = &self.cx.tree.nodes[id];
            if let Some(v) = node.prim.layout_value(TypeId::of::<K>())
                && let Some(v) = v.downcast_ref::<K::Value>()
            {
                return v.clone();
            }
            let modifier = node.prim.name().starts_with(|c: char| c.is_ascii_lowercase());
            match (modifier, node.children.as_slice()) {
                (true, [only]) => id = *only,
                _ => return K::default_value(),
            }
        }
    }
}

/// A container that measures and places its subviews, as SwiftUI's `Layout`.
///
/// ```
/// # use veka_ui::prelude::*;
/// /// Labels side by side that go to the next line when the width runs out.
/// struct Flow;
///
/// impl Layout for Flow {
///     type Cache = ();
///     fn size_that_fits(&self, p: Proposal, s: &mut LayoutSubviews, _: &mut ()) -> Size {
///         let max = p.width.unwrap_or(f32::INFINITY);
///         let (mut x, mut y, mut line, mut width) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
///         for i in 0..s.len() {
///             let v = s.size_that_fits(i, Proposal::new(None, None));
///             if x > 0.0 && x + v.width > max {
///                 (x, y, line) = (0.0, y + line + 8.0, 0.0);
///             }
///             x += v.width + 8.0;
///             line = line.max(v.height);
///             width = width.max(x - 8.0);
///         }
///         Size::new(width, y + line)
///     }
///     fn place_subviews(&self, b: Rect, _: Proposal, s: &mut LayoutSubviews, _: &mut ()) {
///         let (mut x, mut y, mut line) = (b.x(), b.y(), 0.0f32);
///         for i in 0..s.len() {
///             let v = s.size_that_fits(i, Proposal::new(None, None));
///             if x > b.x() && x + v.width > b.max_x() {
///                 (x, y, line) = (b.x(), y + line + 8.0, 0.0);
///             }
///             s.place(i, Point::new(x, y), Alignment2D::TOP_LEADING, Proposal::new(None, None));
///             x += v.width + 8.0;
///             line = line.max(v.height);
///         }
///     }
/// }
///
/// let tags = Flow.view(vec![Text("Rust"), Text("SwiftUI"), Text("Veka")]);
/// ```
pub trait Layout: 'static {
    /// What the layout keeps between its calls (measures of the subviews…), kept with the view.
    type Cache: Default + 'static;

    /// Its size for `proposal`.
    fn size_that_fits(
        &self,
        proposal: Proposal,
        subviews: &mut LayoutSubviews,
        cache: &mut Self::Cache,
    ) -> Size;

    /// Places every subview in `bounds` (the layout's frame in the window).
    fn place_subviews(
        &self,
        bounds: Rect,
        proposal: Proposal,
        subviews: &mut LayoutSubviews,
        cache: &mut Self::Cache,
    );

    /// The name of its node (for tests and tools).
    fn name(&self) -> &'static str {
        "Layout"
    }

    /// The view: this layout around `subviews`.
    fn view(self, subviews: Vec<Element>) -> Element
    where
        Self: Sized,
    {
        AnyLayout::new(self).view(subviews)
    }
}

/// A [`Layout`] with its type erased.
trait ErasedLayout {
    fn size(&self, p: Proposal, s: &mut LayoutSubviews, cache: &mut Option<Box<dyn Any>>) -> Size;
    fn place(&self, bounds: Rect, p: Proposal, s: &mut LayoutSubviews, cache: &mut Option<Box<dyn Any>>);
    fn name(&self) -> &'static str;
}

impl<L: Layout> ErasedLayout for L {
    fn size(&self, p: Proposal, s: &mut LayoutSubviews, cache: &mut Option<Box<dyn Any>>) -> Size {
        Layout::size_that_fits(self, p, s, cache_of::<L>(cache))
    }

    fn place(&self, bounds: Rect, p: Proposal, s: &mut LayoutSubviews, cache: &mut Option<Box<dyn Any>>) {
        self.place_subviews(bounds, p, s, cache_of::<L>(cache))
    }

    fn name(&self) -> &'static str {
        Layout::name(self)
    }
}

/// The cache of `L`, made anew when the layout changed type.
fn cache_of<L: Layout>(cache: &mut Option<Box<dyn Any>>) -> &mut L::Cache {
    if !cache.as_ref().is_some_and(|c| c.is::<L::Cache>()) {
        *cache = Some(Box::new(L::Cache::default()));
    }
    cache
        .as_mut()
        .and_then(|c| c.downcast_mut::<L::Cache>())
        .expect("made just above")
}

#[derive(Clone)]
enum Kind {
    Stack(Stack),
    Custom(Rc<dyn ErasedLayout>),
}

/// A layout chosen at run time, as SwiftUI's `AnyLayout`: going from one to another (with
/// `with_animation`) keeps the subviews and moves them to their new place.
#[derive(Clone)]
pub struct AnyLayout(Kind);

impl AnyLayout {
    /// A custom [`Layout`].
    pub fn new(layout: impl Layout) -> Self {
        AnyLayout(Kind::Custom(Rc::new(layout)))
    }

    /// Side by side, as `HStack` (`HStackLayout` in SwiftUI).
    pub fn hstack(alignment: Alignment, spacing: Option<f32>) -> Self {
        Self::stack(Axis::Horizontal, alignment, spacing)
    }

    /// One above the other, as `VStack`.
    pub fn vstack(alignment: Alignment, spacing: Option<f32>) -> Self {
        Self::stack(Axis::Vertical, alignment, spacing)
    }

    /// One over the other, as `ZStack`.
    pub fn zstack(alignment: Alignment) -> Self {
        Self::stack(Axis::Depth, alignment, None)
    }

    fn stack(axis: Axis, alignment: Alignment, spacing: Option<f32>) -> Self {
        AnyLayout(Kind::Stack(Stack {
            axis,
            spacing: spacing.unwrap_or(DEFAULT_SPACING),
            alignment,
        }))
    }

    /// The view: this layout around `subviews`.
    pub fn view(self, subviews: Vec<Element>) -> Element {
        Element::new(LayoutPrim(self), subviews)
    }
}

/// The primitive of a [`Layout`] or an [`AnyLayout`].
#[derive(Clone)]
pub struct LayoutPrim(AnyLayout);

impl std::fmt::Debug for LayoutPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl PartialEq for LayoutPrim {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0.0, &other.0.0) {
            (Kind::Stack(a), Kind::Stack(b)) => a == b,
            (Kind::Custom(a), Kind::Custom(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// The cache of a custom layout, in its node.
#[derive(Default)]
struct LayoutState {
    cache: Option<Box<dyn Any>>,
}

impl LayoutPrim {
    fn with_subviews<R>(
        &self,
        cx: &mut LayoutCx<'_>,
        f: impl FnOnce(&dyn ErasedLayout, &mut LayoutSubviews, &mut Option<Box<dyn Any>>) -> R,
        layout: &Rc<dyn ErasedLayout>,
    ) -> R {
        let mut cache = cx.tree.nodes[cx.node]
            .state
            .downcast_mut::<LayoutState>()
            .and_then(|s| s.cache.take());
        let ids = cx.children();
        let r = f(
            layout.as_ref(),
            &mut LayoutSubviews {
                cx: &mut *cx,
                ids: ids.to_vec(),
            },
            &mut cache,
        );
        if let Some(s) = cx.tree.nodes[cx.node].state.downcast_mut::<LayoutState>() {
            s.cache = cache;
        }
        r
    }
}

impl Primitive for LayoutPrim {
    fn name(&self) -> &'static str {
        match &self.0.0 {
            Kind::Stack(s) => match s.axis {
                Axis::Horizontal => "HStackLayout",
                Axis::Vertical => "VStackLayout",
                Axis::Depth => "ZStackLayout",
            },
            Kind::Custom(l) => l.name(),
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<LayoutState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        match &self.0.0 {
            Kind::Stack(s) => s.size_that_fits(cx, p),
            Kind::Custom(l) => self.with_subviews(cx, |l, s, c| l.size(p, s, c), l),
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        match &self.0.0 {
            Kind::Stack(s) => s.place(cx, rect),
            Kind::Custom(l) => {
                let p = Proposal::exact(rect.size);
                self.with_subviews(cx, |l, s, c| l.place(rect, p, s, c), l)
            }
        }
    }
}

impl Element {
    /// Gives `value` for the key `K` to the [`Layout`] around this view.
    pub fn layout_value<K: LayoutValueKey>(self, value: K::Value) -> Element {
        self.wrap(LayoutValue {
            key: TypeId::of::<K>(),
            value: Rc::new(value),
        })
    }
}
