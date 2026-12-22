//! `GeometryReader`, as in SwiftUI: its content is built during the layout, knowing the size it is given
//! and its frame in the window or in a named coordinate space (`.coordinate_space`).

use std::rc::Rc;

use veka_foundation::{Rect, Size};

use crate::element::Element;
use crate::primitive::{LayoutCx, Primitive, Proposal};

/// A coordinate space for [`GeometryProxy::frame`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CoordinateSpace {
    /// The reader's own: its frame starts at (0, 0).
    Local,
    /// The window's.
    Global,
    /// The nearest view around the reader marked with `.coordinate_space(name)` (the window's when there
    /// is none).
    Named(String),
    /// The nearest `ScrollView` around the view, its visible part (the window's when there is none), as
    /// SwiftUI's `.scrollView`.
    ScrollView,
}

impl CoordinateSpace {
    pub fn named(name: impl Into<String>) -> Self {
        CoordinateSpace::Named(name.into())
    }
}

/// What a [`GeometryReader`] tells its content.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryProxy {
    size: Size,
    global: Rect,
    /// The named spaces around the reader, the nearest first, with their frame in the window.
    spaces: Vec<(String, Rect)>,
    /// The visible part of the nearest `ScrollView` around, in the window.
    scroll_view: Option<Rect>,
}

impl GeometryProxy {
    /// A proxy for a reader at `global` in the window (for tests and custom layouts).
    pub fn new(global: Rect, spaces: Vec<(String, Rect)>) -> Self {
        Self {
            size: global.size,
            global,
            spaces,
            scroll_view: None,
        }
    }

    /// The same proxy, inside a `ScrollView` whose visible part is `viewport` in the window.
    pub fn in_scroll_view(mut self, viewport: Rect) -> Self {
        self.scroll_view = Some(viewport);
        self
    }

    /// The visible part of the nearest `ScrollView` around, in its own coordinates (as SwiftUI's
    /// `proxy.bounds(of: .scrollView)`), `None` outside one.
    pub fn scroll_view_bounds(&self) -> Option<Rect> {
        self.scroll_view
            .map(|r| Rect::new(0.0, 0.0, r.width(), r.height()))
    }

    /// The names of the coordinate spaces around the reader, the nearest first.
    pub fn space_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (n, _) in &self.spaces {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    /// The size the reader is given.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The reader's frame in `space`.
    pub fn frame(&self, space: CoordinateSpace) -> Rect {
        match space {
            CoordinateSpace::Local => Rect::new(0.0, 0.0, self.size.width, self.size.height),
            CoordinateSpace::Global => self.global,
            CoordinateSpace::Named(name) => match self.spaces.iter().find(|(n, _)| *n == name) {
                Some((_, r)) => Rect::new(
                    self.global.x() - r.x(),
                    self.global.y() - r.y(),
                    self.size.width,
                    self.size.height,
                ),
                None => self.global,
            },
            CoordinateSpace::ScrollView => match self.scroll_view {
                Some(r) => Rect::new(
                    self.global.x() - r.x(),
                    self.global.y() - r.y(),
                    self.size.width,
                    self.size.height,
                ),
                None => self.global,
            },
        }
    }
}

/// The primitive of [`GeometryReader`].
#[derive(Clone)]
pub struct GeometryReaderPrim {
    pub content: Rc<dyn Fn(&GeometryProxy) -> Element>,
}

impl std::fmt::Debug for GeometryReaderPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GeometryReader")
    }
}

impl PartialEq for GeometryReaderPrim {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.content, &other.content)
    }
}

/// The ideal size of a reader when it is offered none (as SwiftUI).
const IDEAL: f32 = 10.0;

impl Primitive for GeometryReaderPrim {
    fn name(&self) -> &'static str {
        "GeometryReader"
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        // It takes all the space it is offered.
        Size::new(p.width.unwrap_or(IDEAL), p.height.unwrap_or(IDEAL))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let mut spaces = Vec::new();
        let mut n = cx.tree.nodes[cx.node].parent;
        while let Some(id) = n {
            let node = &cx.tree.nodes[id];
            if let Some(s) = (node.prim.as_ref() as &dyn std::any::Any).downcast_ref::<CoordinateSpaceName>()
            {
                spaces.push((s.0.clone(), node.layout_rect));
            }
            n = node.parent;
        }
        let mut proxy = GeometryProxy::new(rect, spaces);
        if let Some(st) = cx.scroll_ancestor() {
            proxy = proxy.in_scroll_view(st.viewport());
        }
        // Built now, at its size: right from the first frame.
        let element = super::data_flow::with_values_above(cx.tree, cx.node, || (self.content)(&proxy));
        let child = match cx.children().first() {
            Some(&c) => cx.update_child(c, element),
            None => cx.insert_child(element),
        };
        for extra in cx.children().into_iter().skip(1) {
            cx.remove_child(extra);
        }
        cx.set_children(vec![child]);
        // The content at the top leading corner, proposed the whole size.
        let s = cx.measure(child, Proposal::exact(rect.size));
        cx.place(child, Rect::new(rect.x(), rect.y(), s.width, s.height));
    }
}

/// The primitive of `.coordinate_space(name)`.
#[derive(Clone, Debug, PartialEq)]
pub struct CoordinateSpaceName(pub String);

impl Primitive for CoordinateSpaceName {
    fn name(&self) -> &'static str {
        "coordinateSpace"
    }
}

/// A view built during the layout from its size and its frame (`proxy.size()`, `proxy.frame(…)`). It takes
/// all the space it is offered and puts its content at its top leading corner.
pub fn GeometryReader(content: impl Fn(&GeometryProxy) -> Element + 'static) -> Element {
    Element::new(
        GeometryReaderPrim {
            content: Rc::new(content),
        },
        Vec::new(),
    )
}

impl Element {
    /// Names this view's coordinate space, for the `GeometryReader`s inside it
    /// (`proxy.frame(CoordinateSpace::named("…"))`).
    pub fn coordinate_space(self, name: impl Into<String>) -> Element {
        self.wrap(CoordinateSpaceName(name.into()))
    }
}
