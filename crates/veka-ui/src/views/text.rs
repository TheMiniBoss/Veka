use std::ops::Range;
use std::rc::Rc;

use veka_foundation::{Cursor, Point, Rect, Size};
use veka_graphics::Shape;
use veka_text::{OBJECT, Paragraph, SpanStyle, TextFit, TextLayout, TextStyle};

use crate::env::Environment;
use crate::primitive::{EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal};

use super::rich_text::TextAttributes;

/// Le primitive `Text`. Its children are the views in the text (one per U+FFFC character).
#[derive(Clone, Debug, PartialEq)]
pub struct TextPrim {
    pub content: String,
    /// Attributes per byte range (`Text + Text`, `AttributedString`, Markdown); a later range wins.
    pub spans: Vec<(Range<usize>, TextAttributes)>,
}

impl TextPrim {
    pub fn plain(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            spans: Vec::new(),
        }
    }

    fn has_links(&self) -> bool {
        self.spans.iter().any(|(_, a)| a.link.is_some())
    }

    /// The URL of the link `n` (its span's index).
    fn link_url(&self, n: u32) -> Option<&str> {
        self.spans.get(n as usize)?.1.link.as_deref()
    }

    /// What the text layout needs, from the environment and the sizes of the views in the text.
    fn request(&self, env: &Environment, inline: &[Size]) -> Request {
        let mut spans: Vec<(Range<usize>, SpanStyle)> = self
            .spans
            .iter()
            .enumerate()
            .map(|(i, (r, a))| (r.clone(), a.span(env, a.link.as_ref().map(|_| i as u32))))
            .collect();
        for ((at, _), size) in self.content.match_indices(OBJECT).zip(inline) {
            spans.push((
                at..at + OBJECT.len_utf8(),
                SpanStyle {
                    inline_box: Some(*size),
                    ..Default::default()
                },
            ));
        }
        Request {
            content: self.content.clone(),
            style: env.text_style(),
            spans,
            paragraph: env.text.paragraph(),
            fit: env.text.fit(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Request {
    content: String,
    style: TextStyle,
    spans: Vec<(Range<usize>, SpanStyle)>,
    paragraph: Paragraph,
    fit: TextFit,
}

/// Cache de mise en page d'un `Text` : quelques largeurs récentes + celle retenue au placement.
#[derive(Default)]
pub struct TextState {
    cache: Vec<(Request, Option<u32>, Rc<TextLayout>)>,
    placed: Option<Rc<TextLayout>>,
    /// The link pressed (until the button is released).
    pressed_link: Option<u32>,
}

impl TextState {
    /// The first and last baselines of the text as placed, from its top.
    pub(crate) fn baselines(&self) -> Option<(f32, f32)> {
        self.placed.as_ref().map(|l| (l.first_baseline, l.last_baseline))
    }

    /// Forgets the layouts (new fonts).
    pub(crate) fn clear(&mut self) {
        self.cache.clear();
        self.placed = None;
    }

    fn layout(
        &mut self,
        text: &mut veka_text::TextSystem,
        req: &Request,
        width: Option<f32>,
    ) -> Rc<TextLayout> {
        // Largeurs arrondies au 1/64 de point pour retrouver les mises en page déjà faites.
        let w = width
            .filter(|w| w.is_finite())
            .map(|w| (w.max(0.0) * 64.0) as u32);
        if let Some((.., l)) = self.cache.iter().find(|(r, cw, _)| r == req && *cw == w) {
            return l.clone();
        }
        let width = w.map(|w| w as f32 / 64.0);
        let l = Rc::new(text.layout_fit(
            &req.content,
            &req.style,
            &req.spans,
            &req.paragraph,
            width,
            &req.fit,
        ));
        if self.cache.len() >= 4 {
            self.cache.remove(0);
        }
        self.cache.push((req.clone(), w, l.clone()));
        l
    }

    /// The layout for a width: on one line when it fits.
    fn fitted(
        &mut self,
        text: &mut veka_text::TextSystem,
        req: &Request,
        width: Option<f32>,
    ) -> Rc<TextLayout> {
        let natural = self.layout(text, req, None);
        match width {
            // Tolérance : la largeur rendue par le parent peut différer d'un arrondi.
            Some(w) if w + FIT_TOLERANCE < natural.size.width => self.layout(text, req, Some(w)),
            _ => natural,
        }
    }
}

/// Écart de largeur (en points) en dessous duquel un texte reste sur une ligne.
const FIT_TOLERANCE: f32 = 0.01;

/// The ideal sizes of the views in the text.
fn inline_sizes(cx: &mut LayoutCx<'_>) -> Vec<Size> {
    cx.children()
        .into_iter()
        .map(|c| cx.measure(c, Proposal::new(None, None)))
        .collect()
}

impl Primitive for TextPrim {
    fn name(&self) -> &'static str {
        "Text"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<TextState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let sizes = inline_sizes(cx);
        cx.state_and_text(|st: &mut TextState, text, env| {
            let req = self.request(env, &sizes);
            st.fitted(text, &req, p.width).size
        })
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let sizes = inline_sizes(cx);
        let l = cx.state_and_text(|st: &mut TextState, text, env| {
            let req = self.request(env, &sizes);
            let l = st.fitted(text, &req, Some(rect.width()));
            st.placed = Some(l.clone());
            l
        });
        let children = cx.children();
        for (i, child) in children.into_iter().enumerate() {
            let r = match l.inline_boxes.get(i) {
                Some(b) => Rect::new(rect.x() + b.x(), rect.y() + b.y(), b.width(), b.height()),
                // Cut by "…": out of sight.
                None => Rect::new(rect.x(), rect.y(), 0.0, 0.0),
            };
            cx.place(child, r);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if let Some(l) = cx.state::<TextState>().placed.clone() {
            l.draw(cx.list(), rect.origin);
        }
        cx.paint_children();
    }

    fn hit_shape(&self) -> Option<Shape> {
        self.has_links().then_some(Shape::Rectangle)
    }

    fn cursor_at(&self, state: &dyn std::any::Any, rect: Rect, p: Point) -> Option<Cursor> {
        let l = state.downcast_ref::<TextState>()?.placed.as_ref()?;
        l.link_at(Point::new(p.x - rect.x(), p.y - rect.y()))
            .map(|_| Cursor::PointingHand)
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        let origin = cx.rect().origin;
        let open = cx.env().text.open_url.clone();
        let st = cx.state::<TextState>();
        let link_at = |st: &TextState, p: Point| {
            st.placed
                .as_ref()
                .and_then(|l| l.link_at(Point::new(p.x - origin.x, p.y - origin.y)))
        };
        let mut action = None;
        match event {
            PointerEvent::Down { position } => st.pressed_link = link_at(st, position),
            PointerEvent::Up { position, .. } => {
                let pressed = st.pressed_link.take();
                if let Some(n) = pressed
                    && link_at(st, position) == Some(n)
                    && let Some(url) = self.link_url(n)
                {
                    // `.on_open_url` decides, otherwise the system opens it.
                    let url = url.to_owned();
                    action = Some(crate::element::Action::new(move || match &open {
                        Some(open) => (open.0)(&url),
                        None => {
                            crate::open_url(&url);
                        }
                    }));
                }
            }
            PointerEvent::Leave => st.pressed_link = None,
            PointerEvent::Move { .. } => {}
        }
        EventResult {
            handled: true,
            action,
            ..Default::default()
        }
    }
}
