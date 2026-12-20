//! `Link`: a title in the accent color that opens a web address, as `Link` of SwiftUI.

use veka_foundation::{Cursor, Point, Rect, Size};
use veka_graphics::Shape;

use crate::element::{Action, Element};
use crate::env::Environment;
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};

/// A link with a text title: `Link("Veka", "https://veka.dev")`. A click calls `.on_open_url` when a
/// view around sets it, otherwise the system opens the address ([`crate::open_url`]).
#[allow(non_snake_case)]
pub fn Link(title: impl Into<String>, url: impl Into<String>) -> Element {
    LinkWith(super::Text(title.into()), url)
}

/// A link whose title is any view: `LinkWith(Label("Docs", "book"), url)`.
#[allow(non_snake_case)]
pub fn LinkWith(label: Element, url: impl Into<String>) -> Element {
    Element::new(LinkPrim { url: url.into() }, vec![label])
}

/// The primitive of [`Link`].
#[derive(Clone, Debug, PartialEq)]
pub struct LinkPrim {
    pub url: String,
}

/// The state of a link.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinkState {
    pub hovered: bool,
    pub pressed: bool,
    tracking: bool,
}

impl LinkPrim {
    fn open(&self, handler: Option<super::OpenUrlHandler>) -> Action {
        let url = self.url.clone();
        Action::new(move || match &handler {
            Some(h) => (h.0)(&url),
            None => {
                crate::open_url(&url);
            }
        })
    }
}

impl Primitive for LinkPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::clickable(accesskit::Role::Link))
    }

    fn name(&self) -> &'static str {
        "Link"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<LinkState>::default()
    }

    fn update_env(&self, env: &mut Environment) -> bool {
        env.foreground = env.accent.clone();
        true
    }

    fn primary_action(&self) -> Option<Action> {
        Some(self.open(None))
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        cx.children().first().map_or(Size::ZERO, |&c| cx.measure(c, p))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = *cx.state::<LinkState>();
        cx.paint_children();
        // Underlined under the pointer, as in a browser.
        if st.hovered && !cx.env().disabled {
            let env = cx.env().clone();
            let mut paint = env.resolve(&env.accent);
            if st.pressed {
                paint = paint.map_colors(|c| c.with_alpha(c.a * 0.6));
            }
            let line = Rect::new(rect.x(), rect.max_y() - 1.0, rect.width(), 1.0);
            cx.list().fill(Shape::Rectangle, line, paint);
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn hit_children(&self) -> bool {
        false
    }

    fn cursor_at(&self, _state: &dyn std::any::Any, _rect: Rect, _p: Point) -> Option<Cursor> {
        Some(Cursor::PointingHand)
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let handler = cx.env().text.open_url.clone();
        let st = cx.state::<LinkState>();
        let before = *st;
        let mut action = None;
        match event {
            PointerEvent::Move { inside, .. } => {
                st.hovered = inside;
                st.pressed = st.tracking && inside;
            }
            PointerEvent::Down { .. } => {
                st.tracking = true;
                st.pressed = true;
                st.hovered = true;
            }
            PointerEvent::Up { inside, .. } => {
                if st.tracking && inside {
                    action = Some(self.open(handler));
                }
                st.tracking = false;
                st.pressed = false;
                st.hovered = inside;
            }
            PointerEvent::Leave => {
                st.hovered = false;
                st.pressed = false;
            }
        }
        EventResult {
            handled: true,
            repaint: before != *st,
            action,
            ..Default::default()
        }
    }
}
