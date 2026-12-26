//! `Form`, its sections and `LabeledContent`, as in SwiftUI. Two styles (`.form_style`):
//!
//! - `Columns` (the default), like the classic settings of macOS: the labels right-aligned in a column,
//!   the controls left-aligned after it.
//! - `Grouped`, like System Settings: rounded groups of rows, the label on the left and the control on
//!   the right of each row, a line between rows.
//!
//! In a form, `Toggle("Title")`, `Picker("Title")`, `Stepper("Title")`, `LabeledContent` and `DatePicker`
//! put their title in the label column. A row that has no label (a text, a button) goes in the column
//! of the controls.

use std::any::Any;

use veka_colora::{Paint, Token};
use veka_foundation::{Rect, Size};
use veka_graphics::{CornerRadii, Shape};

use crate::element::Element;
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};
use crate::tree::NodeId;

use super::control_styles::FormStyle;
use super::controls::{LABEL_GAP, labeled_place, labeled_size};

/// The space between two rows of a `Columns` form.
const ROW_SPACING: f32 = 10.0;
/// The space between two groups (sections).
const GROUP_SPACING: f32 = 20.0;
/// The space under a section's header.
const HEADER_GAP: f32 = 6.0;
/// `Grouped`: the margins inside a group, and the space above and under the content of a row.
// Insets follow the theme's spacing tokens (medium and small).
/// `Grouped`: the least height of a row's content (a row of text is as tall as a row with a switch).
const ROW_MIN: f32 = 22.0;

/// A form: rows of settings, as `Form` of SwiftUI. Its children are rows and [`FormSection`]s.
///
/// ```
/// use veka_ui::prelude::*;
/// component(|| {
///     let notifications = State::new(true);
///     Form(vec![
///         Toggle("Notifications", notifications),
///         LabeledContent("Version", Text("0.40")),
///     ])
/// });
/// ```
#[allow(non_snake_case)]
pub fn Form(rows: Vec<Element>) -> Element {
    Element::new(FormPrim, rows)
}

/// A section of a form, with a header (`""`: none): a group of `Grouped`, a block of `Columns`.
#[allow(non_snake_case)]
pub fn FormSection(header: impl Into<String>, rows: Vec<Element>) -> Element {
    let header = header.into();
    let has_header = !header.is_empty();
    let mut children = Vec::with_capacity(rows.len() + 1);
    if has_header {
        children.push(super::Text(header).bold());
    }
    children.extend(rows);
    Element::new(FormSectionPrim { has_header }, children)
}

/// A section of a form whose header is any view (`None`: no header).
#[allow(non_snake_case)]
pub fn FormSectionWith(header: Option<Element>, rows: Vec<Element>) -> Element {
    let has_header = header.is_some();
    let mut children = Vec::with_capacity(rows.len() + 1);
    children.extend(header.map(|h| h.bold()));
    children.extend(rows);
    Element::new(FormSectionPrim { has_header }, children)
}

/// The rows of a form from the children of `Form { … }` in `.vk` or C: a `Section` of a list becomes a
/// section of the form, and a `ForEach` gives all its rows.
pub fn form_rows_from_children(children: Vec<Element>) -> Vec<Element> {
    let all = |f: super::ForEach| (0..f.count).map(|i| (f.build)(i)).collect::<Vec<_>>();
    let mut out = Vec::new();
    for e in children {
        if let Some(s) = e.primitive::<super::SectionRows>() {
            let s = s.written_in(e.site_around());
            let mut rows: Vec<Element> = s.rows.into_iter().flat_map(all).collect();
            rows.extend(s.footer.map(|f| f.foreground(Token::Placeholder)));
            let mut section = FormSectionWith(s.header, rows);
            section.site = e.site;
            out.push(section);
        } else if e.primitive::<super::LazyRows>().is_some() {
            out.extend(form_rows_from_children(all(super::ForEach::from_child(e))));
        } else {
            out.push(e);
        }
    }
    out
}

/// A value with its label, as `LabeledContent` of SwiftUI: `LabeledContent("Version", Text("1.2"))`.
/// The label on the left and the content on the right; in a form, the label in the label column.
#[allow(non_snake_case)]
pub fn LabeledContent(label: impl Into<String>, content: Element) -> Element {
    LabeledContentWith(super::Text(Into::<String>::into(label)), content)
}

/// A `LabeledContent` whose label is any view.
#[allow(non_snake_case)]
pub fn LabeledContentWith(label: Element, content: Element) -> Element {
    Element::new(LabeledContentPrim, vec![label, content])
}

// --- LabeledContent ----------------------------------------------------------------------------------

/// The primitive of [`LabeledContent`]: its children are the label, then the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabeledContentPrim;

impl LabeledContentPrim {
    fn content(cx: &mut LayoutCx<'_>) -> (Option<NodeId>, Size) {
        match cx.children().get(1).copied() {
            Some(c) => (Some(c), cx.measure(c, Proposal::IDEAL)),
            None => (None, Size::ZERO),
        }
    }
}

impl Primitive for LabeledContentPrim {
    fn name(&self) -> &'static str {
        "LabeledContent"
    }

    fn form_label(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let (_, content) = Self::content(cx);
        labeled_size(cx, p, content)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let (c, content) = Self::content(cx);
        let at = labeled_place(cx, rect, content);
        if let Some(c) = c {
            cx.place(c, at);
        }
    }
}

// --- Section -----------------------------------------------------------------------------------------

/// The primitive of [`FormSection`]: its children are the header (when it has one), then the rows. Out of a
/// form, the rows are stacked under the header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormSectionPrim {
    pub has_header: bool,
}

impl Primitive for FormSectionPrim {
    fn name(&self) -> &'static str {
        "FormSection"
    }

    fn form_container(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let mut s = Size::ZERO;
        for (i, c) in cx.children().into_iter().enumerate() {
            let m = cx.measure(c, Proposal::new(p.width, None));
            let gap = if i == 0 { 0.0 } else { ROW_SPACING };
            s = Size::new(s.width.max(m.width), s.height + gap + m.height);
        }
        s
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let mut y = rect.y();
        for c in cx.children() {
            let m = cx.measure(c, Proposal::new(Some(rect.width()), None));
            cx.place(c, Rect::new(rect.x(), y, m.width, m.height));
            y += m.height + ROW_SPACING;
        }
    }
}

// --- Form --------------------------------------------------------------------------------------------

/// The primitive of [`Form`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormPrim;

/// What a form drew last: its groups (`Grouped`) and the lines between their rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormState {
    pub groups: Vec<Rect>,
    pub separators: Vec<Rect>,
}

/// The rows of a form, by group: the rows of a section, or rows in a row out of any section.
struct Group {
    section: Option<NodeId>,
    header: Option<NodeId>,
    rows: Vec<NodeId>,
}

fn groups(cx: &LayoutCx<'_>) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for c in cx.children() {
        let prim = cx.child_prim(c);
        if let Some(section) = (prim.as_ref() as &dyn Any).downcast_ref::<FormSectionPrim>() {
            let mut kids = cx.children_of(c).into_iter();
            let header = if section.has_header { kids.next() } else { None };
            out.push(Group {
                section: Some(c),
                header,
                rows: kids.collect(),
            });
        } else {
            match out.last_mut() {
                Some(g) if g.section.is_none() => g.rows.push(c),
                _ => out.push(Group {
                    section: None,
                    header: None,
                    rows: vec![c],
                }),
            }
        }
    }
    out
}

/// Where everything of a form goes, from its top left corner.
struct Plan {
    size: Size,
    /// (node, rectangle), in the order to place them: a section before its rows.
    places: Vec<(NodeId, Rect)>,
    groups: Vec<Rect>,
    separators: Vec<Rect>,
}

impl FormPrim {
    fn plan(cx: &mut LayoutCx<'_>, p: Proposal) -> Plan {
        match cx.env().styles.form {
            FormStyle::Columns => Self::columns(cx, p),
            FormStyle::Grouped => Self::grouped(cx, p),
        }
    }

    fn columns(cx: &mut LayoutCx<'_>, p: Proposal) -> Plan {
        let groups = groups(cx);
        // The label column: as wide as the widest label.
        let mut column = 0.0f32;
        for g in &groups {
            for &r in &g.rows {
                if let Some(l) = cx.form_label_of(r) {
                    column = column.max(cx.measure(l, Proposal::IDEAL).width);
                }
            }
        }
        let gap = if column > 0.0 { LABEL_GAP } else { 0.0 };
        let left = column + gap;
        let free = p.width.filter(|w| w.is_finite()).map(|w| (w - left).max(0.0));
        let mut places = Vec::new();
        let mut y = 0.0f32;
        let mut width = 0.0f32;
        for (i, g) in groups.iter().enumerate() {
            if i > 0 {
                y += GROUP_SPACING;
            }
            let top = y;
            let mut inner = Vec::new();
            if let Some(h) = g.header {
                let s = cx.measure(h, Proposal::new(free, None));
                inner.push((h, Rect::new(left, y, s.width, s.height)));
                width = width.max(left + s.width);
                y += s.height + HEADER_GAP;
            }
            for (j, &r) in g.rows.iter().enumerate() {
                if j > 0 {
                    y += ROW_SPACING;
                }
                let s = cx.measure(r, Proposal::new(free, None));
                inner.push((r, Rect::new(left, y, s.width, s.height)));
                width = width.max(left + s.width);
                y += s.height;
            }
            if let Some(sec) = g.section {
                places.push((sec, Rect::new(0.0, top, width, y - top)));
            }
            places.extend(inner);
        }
        let width = match p.width {
            Some(w) if w.is_finite() => w.max(width),
            _ => width,
        };
        Plan {
            size: Size::new(width, y),
            places,
            groups: Vec::new(),
            separators: Vec::new(),
        }
    }

    fn grouped(cx: &mut LayoutCx<'_>, p: Proposal) -> Plan {
        let groups = groups(cx);
        let theme = cx.env().palette().theme;
        let inset = crate::Spacing::Medium.resolve(theme);
        let row_padding = crate::Spacing::Small.resolve(theme);
        let ideal = p.width.filter(|w| w.is_finite()).is_none();
        // The rows' width: the proposal's, or the widest row's.
        let inner_w = match p.width.filter(|w| w.is_finite()) {
            Some(w) => (w - 2.0 * inset).max(0.0),
            None => {
                let mut w = 0.0f32;
                for g in &groups {
                    for &r in &g.rows {
                        w = w.max(cx.measure(r, Proposal::IDEAL).width);
                    }
                    if let Some(h) = g.header {
                        w = w.max(cx.measure(h, Proposal::IDEAL).width - inset);
                    }
                }
                w
            }
        };
        let width = inner_w + 2.0 * inset;
        let mut places = Vec::new();
        let mut boxes = Vec::new();
        let mut lines = Vec::new();
        let mut y = 0.0f32;
        for (i, g) in groups.iter().enumerate() {
            if i > 0 {
                y += GROUP_SPACING;
            }
            let top = y;
            let mut inner = Vec::new();
            if let Some(h) = g.header {
                let s = cx.measure(h, Proposal::new(Some(inner_w), None));
                inner.push((h, Rect::new(inset, y, s.width, s.height)));
                y += s.height + HEADER_GAP;
            }
            let box_top = y;
            for (j, &r) in g.rows.iter().enumerate() {
                if j > 0 {
                    lines.push(Rect::new(inset, y, inner_w + inset, 1.0));
                }
                let s = cx.measure(r, Proposal::new(Some(inner_w), None));
                let h = s.height.max(ROW_MIN);
                // A row of text keeps its width; a labeled row (flexible) takes the whole row.
                let w = if ideal { s.width } else { s.width.min(inner_w) };
                let row_y = y + row_padding + (h - s.height) * 0.5;
                inner.push((r, Rect::new(inset, row_y, w, s.height)));
                y += h + 2.0 * row_padding;
            }
            if !g.rows.is_empty() {
                boxes.push(Rect::new(0.0, box_top, width, y - box_top));
            }
            if let Some(sec) = g.section {
                places.push((sec, Rect::new(0.0, top, width, y - top)));
            }
            places.extend(inner);
        }
        Plan {
            size: Size::new(width, y),
            places,
            groups: boxes,
            separators: lines,
        }
    }
}

impl Primitive for FormPrim {
    fn name(&self) -> &'static str {
        "Form"
    }

    fn form_container(&self) -> bool {
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<FormState>::default()
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        let columns = env.styles.form == FormStyle::Columns;
        if env.form_label_column == columns {
            return false;
        }
        env.form_label_column = columns;
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        Self::plan(cx, p).size
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let plan = Self::plan(cx, Proposal::new(Some(rect.width()), Some(rect.height())));
        let at = |r: Rect| Rect::new(rect.x() + r.x(), rect.y() + r.y(), r.width(), r.height());
        for (node, r) in plan.places {
            cx.place(node, at(r));
        }
        let groups: Vec<Rect> = plan.groups.into_iter().map(at).collect();
        let separators: Vec<Rect> = plan.separators.into_iter().map(at).collect();
        cx.state_and_text::<FormState, _>(|st, _, _| {
            st.groups = groups;
            st.separators = separators;
        });
    }

    fn paints_from_layout(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let st = cx.state::<FormState>().clone();
        if !st.groups.is_empty() {
            let env = cx.env().clone();
            let fill = env.color(&Paint::from(Token::Fill));
            let fill = fill.with_alpha(fill.a * 0.6);
            let line = env.color(&Paint::from(Token::Separator));
            for g in &st.groups {
                cx.list().fill(
                    Shape::RoundedRectangle(CornerRadii::all(super::corners::card(&env))),
                    *g,
                    fill,
                );
            }
            for s in &st.separators {
                cx.list().fill(Shape::Rectangle, *s, line);
            }
        }
        cx.paint_children();
    }
}
