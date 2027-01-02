use std::ops::Range;
use std::rc::Rc;

use veka_foundation::{Cursor, Point, Rect, Size};
use veka_graphics::Shape;
use veka_text::{OBJECT, Paragraph, SpanStyle, TextAlignment, TextFit, TextLayout, TextStyle};

use crate::env::Environment;
use crate::primitive::{
    EventCx, EventResult, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, TickResult,
};

use super::rich_text::{NumericDirection, TextAttributes, TextTransition};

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
        // `.code_highlighting`: the colors of the code first, so that the text's own attributes win.
        let mut spans: Vec<(Range<usize>, SpanStyle)> = env
            .code_syntax
            .map(|s| super::highlight_colors(s, &self.content, env.color_scheme))
            .unwrap_or_default()
            .into_iter()
            .map(|(r, color)| {
                let style = SpanStyle {
                    color: Some(color),
                    ..Default::default()
                };
                (r, style)
            })
            .collect();
        spans.extend(
            self.spans
                .iter()
                .enumerate()
                .map(|(i, (r, a))| (r.clone(), a.span(env, a.link.as_ref().map(|_| i as u32)))),
        );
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
            paragraph: Paragraph {
                char_boxes: env.text.paragraph().char_boxes || super::is_redacted(env),
                // Leading is on the right in a right-to-left interface.
                alignment: match (env.layout_direction, env.text.alignment) {
                    (crate::LayoutDirection::RightToLeft, TextAlignment::Leading) => TextAlignment::Trailing,
                    (crate::LayoutDirection::RightToLeft, TextAlignment::Trailing) => TextAlignment::Leading,
                    (_, a) => a,
                },
                ..env.text.paragraph()
            },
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
    cache: Vec<(Rc<Request>, Option<u32>, Rc<TextLayout>)>,
    asked: Option<Asked>,
    placed: Option<Rc<TextLayout>>,
    /// The link pressed (until the button is released).
    pressed_link: Option<u32>,
    /// The characters of `placed`, to see them change (`content_transition`).
    placed_text: String,
    /// The last value of `.numericText(value:)`, to know which way the digits roll.
    numeric_value: Option<f64>,
    /// The transition playing from the old text to `placed`.
    change: Option<Change>,
}

/// What was asked last, and the text and environment it comes from: a view is measured several times with
/// the same ones.
struct Asked {
    prim: Rc<dyn Primitive>,
    env: Rc<Environment>,
    request: Rc<Request>,
}

/// A `content_transition` playing.
struct Change {
    old: Rc<TextLayout>,
    old_text: String,
    new_text: String,
    /// Rolling digits (`numericText`) rather than a cross-fade.
    numeric: bool,
    /// New characters come up from below.
    up: bool,
    start: Option<f64>,
    /// From 0 to 1.
    progress: f32,
}

/// How long a text transition plays, in seconds.
const CHANGE_DURATION: f32 = 0.4;

impl TextState {
    /// Starts the content transition of the environment if the characters changed; whether it did.
    fn begin_change(&mut self, content: &str, new: &Rc<TextLayout>, env: &Environment) -> bool {
        if self.placed_text == content {
            return false;
        }
        let old_text = std::mem::replace(&mut self.placed_text, content.to_owned());
        let transition = env.text.content_transition;
        let mut up = true;
        if let TextTransition::NumericText(d) = transition {
            up = match d {
                NumericDirection::Up => true,
                NumericDirection::Down => false,
                NumericDirection::Value(v) => {
                    let before = self.numeric_value.replace(v);
                    before.is_none_or(|b| v >= b)
                }
            };
        }
        let Some(old) = self.placed.clone() else {
            return false;
        };
        if transition == TextTransition::Identity {
            self.change = None;
            return false;
        }
        // Rolling needs the place of each character; with "reduce motion", a cross-fade.
        let numeric = matches!(transition, TextTransition::NumericText(_))
            && !env.reduces_motion()
            && !old.truncated
            && !new.truncated
            && !old.char_boxes.is_empty()
            && !new.char_boxes.is_empty();
        self.change = Some(Change {
            old,
            old_text,
            new_text: content.to_owned(),
            numeric,
            up,
            start: None,
            progress: 0.0,
        });
        true
    }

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
        req: &Rc<Request>,
        width: Option<f32>,
    ) -> Rc<TextLayout> {
        // Widths rounded to 1/64 of a point, to find the layouts already made. Upwards: a text given the
        // width of its longest line must wrap the same way, and a width rounded down would wrap one more word.
        let w = width
            .filter(|w| w.is_finite())
            .map(|w| ((w.max(0.0) + FIT_TOLERANCE) * 64.0).ceil() as u32);
        if let Some((.., l)) = self
            .cache
            .iter()
            .find(|(r, cw, _)| *cw == w && (Rc::ptr_eq(r, req) || r == req))
        {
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
        req: &Rc<Request>,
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

impl TextPrim {
    /// What to lay out for this view, with the ideal sizes of the views in the text.
    fn asked(&self, cx: &mut LayoutCx<'_>) -> Rc<Request> {
        let inline: Vec<Size> = cx
            .children()
            .into_iter()
            .map(|c| cx.measure(c, Proposal::new(None, None)))
            .collect();
        let node = &mut cx.tree.nodes[cx.node];
        let (prim, env) = (node.shown().clone(), node.env.clone());
        let st = node
            .state
            .downcast_mut::<TextState>()
            .expect("the state of a text");
        if inline.is_empty()
            && let Some(a) = &st.asked
            && Rc::ptr_eq(&a.prim, &prim)
            && Rc::ptr_eq(&a.env, &env)
        {
            return a.request.clone();
        }
        let req = Rc::new(self.request(&env, &inline));
        st.asked = Some(Asked {
            prim,
            env,
            request: req.clone(),
        });
        req
    }
}

impl Primitive for TextPrim {
    fn local_layout(&self) -> bool {
        true
    }

    fn same_layout(&self, new: &dyn Primitive) -> bool {
        crate::primitive::same(self, new)
    }

    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        (!self.content.trim().is_empty())
            .then(|| crate::access::AccessInfo::new(accesskit::Role::Label).value(self.content.clone()))
    }

    fn name(&self) -> &'static str {
        "Text"
    }

    fn create_state(&self) -> Box<dyn std::any::Any> {
        Box::<TextState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let req = self.asked(cx);
        cx.state_and_text(|st: &mut TextState, text, _| st.fitted(text, &req, p.width).size)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let req = self.asked(cx);
        let (l, changed) = cx.state_and_text(|st: &mut TextState, text, env| {
            let l = st.fitted(text, &req, Some(rect.width()));
            let changed = st.begin_change(&self.content, &l, env);
            st.placed = Some(l.clone());
            (l, changed)
        });
        if changed {
            cx.request_tick();
        }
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

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let st = cx.state::<TextState>();
        let mut active = false;
        if let Some(c) = &mut st.change {
            let start = *c.start.get_or_insert(now);
            c.progress = ((now - start) as f32 / CHANGE_DURATION).clamp(0.0, 1.0);
            active = c.progress < 1.0;
        }
        if !active {
            st.change = None;
        }
        TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if super::is_redacted(cx.env()) {
            let color = super::placeholder_color(cx.env());
            let bars = match &cx.state::<TextState>().placed {
                Some(l) => super::text_bars(&l.char_boxes, &self.content),
                None => Vec::new(),
            };
            for b in bars {
                let r = Rect::new(rect.x() + b.x(), rect.y() + b.y(), b.width(), b.height());
                let radius = (r.height() * 0.3).min(6.0);
                cx.list().fill(
                    veka_graphics::Shape::RoundedRectangle(veka_graphics::CornerRadii::all(radius)),
                    r,
                    color,
                );
            }
            cx.paint_children();
            return;
        }
        let st = cx.state::<TextState>();
        match (st.placed.clone(), &st.change) {
            (Some(l), Some(c)) => {
                for l in c.frames(&l) {
                    l.draw(cx.list(), rect.origin);
                }
            }
            (Some(l), None) => l.draw(cx.list(), rect.origin),
            _ => {}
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

impl Change {
    /// The layouts to draw now, on top of each other: the old text leaving, the new one arriving.
    fn frames(&self, new: &TextLayout) -> Vec<TextLayout> {
        // Ease out: quick at first, settling at the end.
        let e = 1.0 - (1.0 - self.progress).powi(3);
        if !self.numeric {
            return vec![faded(&self.old, 1.0 - e, false), faded(new, e, true)];
        }
        let old_chars: Vec<(usize, char)> = self.old_text.char_indices().collect();
        let new_chars: Vec<(usize, char)> = self.new_text.char_indices().collect();
        // Paired from the right (numbers grow on the left): a pair with the same character stays.
        let (no, nn) = (old_chars.len(), new_chars.len());
        let mut stays_old = vec![None; no];
        let mut stays_new = vec![None; nn];
        for k in 0..no.min(nn) {
            let (i, j) = (no - 1 - k, nn - 1 - k);
            if old_chars[i].1 == new_chars[j].1 {
                stays_old[i] = Some(j);
                stays_new[j] = Some(i);
            }
        }
        let box_of =
            |l: &TextLayout, byte: usize| l.char_boxes.iter().find(|(b, _)| *b == byte).map(|(_, r)| *r);
        let rise = |l: &TextLayout| {
            l.char_boxes
                .first()
                .map(|(_, r)| r.height() * 0.7)
                .unwrap_or(l.size.height * 0.7)
        };
        let dir = if self.up { 1.0 } else { -1.0 };
        // The old characters that change leave (up when counting up).
        let h_old = rise(&self.old);
        let old = per_glyph(&self.old, &old_chars, None, |i| {
            stays_old[i].is_none().then_some((0.0, -dir * h_old * e, 1.0 - e))
        });
        // The new ones arrive from the other side; those that stay slide from their old place.
        let h_new = rise(new);
        let new = per_glyph(new, &new_chars, Some((0.0, 0.0, 1.0)), |j| match stays_new[j] {
            Some(i) => Some(
                match (box_of(&self.old, old_chars[i].0), box_of(new, new_chars[j].0)) {
                    (Some(from), Some(to)) => (
                        (from.x() - to.x()) * (1.0 - e),
                        (from.y() - to.y()) * (1.0 - e),
                        1.0,
                    ),
                    _ => (0.0, 0.0, 1.0),
                },
            ),
            None => Some((0.0, dir * h_new * (1.0 - e), e)),
        });
        let mut new = new;
        new.decorations = faded_decorations(&new.decorations, 1.0);
        vec![old, new]
    }
}

/// `l` with its glyphs at `alpha` (and its decorations too when `decorations`).
fn faded(l: &TextLayout, alpha: f32, decorations: bool) -> TextLayout {
    let mut out = l.clone();
    for run in &mut out.runs {
        run.color.a *= alpha;
    }
    out.decorations = if decorations {
        faded_decorations(&l.decorations, alpha)
    } else {
        Vec::new()
    };
    out
}

fn faded_decorations(
    d: &[(Rect, veka_foundation::Color)],
    alpha: f32,
) -> Vec<(Rect, veka_foundation::Color)> {
    d.iter()
        .map(|(r, c)| {
            let mut c = *c;
            c.a *= alpha;
            (*r, c)
        })
        .collect()
}

/// `l` with each glyph moved and faded by `motion(character index)`: `(dx, dy, alpha)`, or `None` to leave
/// the glyph out. A glyph belongs to the character whose box holds its start; a glyph of no character gets
/// `other`.
fn per_glyph(
    l: &TextLayout,
    chars: &[(usize, char)],
    other: Option<(f32, f32, f32)>,
    motion: impl Fn(usize) -> Option<(f32, f32, f32)>,
) -> TextLayout {
    let index_of = |x: f32, y: f32| {
        l.char_boxes
            .iter()
            .position(|(_, r)| {
                x + 0.1 >= r.x()
                    && x + 0.1 < r.x() + r.width().max(0.2)
                    && y >= r.y()
                    && y <= r.y() + r.height()
            })
            .and_then(|k| chars.iter().position(|(b, _)| *b == l.char_boxes[k].0))
    };
    let mut out = l.clone();
    out.decorations = Vec::new();
    out.runs = Vec::new();
    for run in &l.runs {
        for g in &run.glyphs {
            let m = match index_of(g.x, g.y) {
                Some(k) => motion(k),
                None => other,
            };
            let Some(m) = m else {
                continue;
            };
            let (dx, dy, alpha) = m;
            let mut one = run.clone();
            one.color.a *= alpha;
            one.glyphs = vec![veka_graphics::Glyph {
                id: g.id,
                x: g.x + dx,
                y: g.y + dy,
            }];
            one.baseline += dy;
            out.runs.push(one);
        }
    }
    out
}
